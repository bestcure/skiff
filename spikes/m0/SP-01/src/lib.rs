use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeLockRecord {
    pub pid: u32,
    pub process_start_time_100ns: u64,
    pub runtime_instance_id: String,
    pub ipc_addr: String,
    pub auth_token: String,
    pub started_at_epoch_ms: u128,
}

impl fmt::Debug for RuntimeLockRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RuntimeLockRecord")
            .field("pid", &self.pid)
            .field("process_start_time_100ns", &self.process_start_time_100ns)
            .field("runtime_instance_id", &self.runtime_instance_id)
            .field("ipc_addr", &self.ipc_addr)
            .field("auth_token", &"<REDACTED>")
            .field("started_at_epoch_ms", &self.started_at_epoch_ms)
            .finish()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeEvent {
    pub seq: u64,
    pub runtime_instance_id: String,
    pub kind: String,
    pub worker_tick: u64,
    pub message: String,
    pub timestamp_ms: u128,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventsPage {
    pub events: Vec<RuntimeEvent>,
    pub earliest_retained_seq: u64,
    pub latest_seq: u64,
    pub truncated: bool,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub pid: u32,
    pub process_start_time_100ns: u64,
    pub runtime_instance_id: String,
    pub worker_ticks: u64,
    pub total_retained_events: usize,
    pub earliest_retained_seq: u64,
    pub latest_seq: u64,
}

pub struct EventLog {
    next_seq: u64,
    earliest_retained_seq: u64,
    max_retained: usize,
    events: VecDeque<RuntimeEvent>,
}

impl EventLog {
    pub fn new(max_retained: usize) -> Self {
        Self {
            next_seq: 1,
            earliest_retained_seq: 1,
            max_retained: max_retained.max(1),
            events: VecDeque::new(),
        }
    }

    pub fn push(&mut self, runtime_instance_id: &str, kind: &str, worker_tick: u64, message: String) -> RuntimeEvent {
        let seq = self.next_seq;
        self.next_seq += 1;

        if self.events.len() >= self.max_retained {
            let drain_count = (self.max_retained / 10).max(1).min(self.events.len());
            for _ in 0..drain_count {
                self.events.pop_front();
            }
            self.earliest_retained_seq = self.events.front().map(|e| e.seq).unwrap_or(seq);
        }

        if self.events.is_empty() {
            self.earliest_retained_seq = seq;
        }

        let ev = RuntimeEvent {
            seq,
            runtime_instance_id: runtime_instance_id.to_string(),
            kind: kind.to_string(),
            worker_tick,
            message,
            timestamp_ms: now_epoch_ms(),
        };
        self.events.push_back(ev.clone());
        ev
    }

    pub fn query_after(&self, after_seq: u64, limit: usize) -> EventsPage {
        let latest_seq = self.next_seq.saturating_sub(1);
        let truncated = latest_seq > 0 && after_seq.saturating_add(1) < self.earliest_retained_seq;
        let max_items = limit.max(1);
        let mut collected: Vec<RuntimeEvent> = self
            .events
            .iter()
            .filter(|e| e.seq > after_seq)
            .take(max_items + 1)
            .cloned()
            .collect();
        let has_more = collected.len() > max_items;
        if has_more {
            collected.truncate(max_items);
        }
        EventsPage {
            events: collected,
            earliest_retained_seq: self.earliest_retained_seq,
            latest_seq,
            truncated,
            has_more,
        }
    }

    pub fn retained_len(&self) -> usize {
        self.events.len()
    }

    pub fn earliest_retained_seq(&self) -> u64 {
        self.earliest_retained_seq
    }

    pub fn latest_seq(&self) -> u64 {
        self.next_seq.saturating_sub(1)
    }
}

#[cfg(unix)]
static IN_PROCESS_RUNTIME_LOCKS: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashSet<PathBuf>>,
> = std::sync::OnceLock::new();

#[derive(Debug)]
pub enum ExclusiveLockError {
    AlreadyLocked,
    Io(io::Error),
}

pub struct ExclusiveRuntimeLock {
    _file: File,
    path: PathBuf,
}

fn canonical_exclusive_lock_path(lock_path: &Path) -> io::Result<PathBuf> {
    let parent = match lock_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    fs::create_dir_all(parent)?;
    let canon_parent = fs::canonicalize(parent)?;
    let file_name = lock_path.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "runtime lock path must include a file name",
        )
    })?;
    let mut lock_name = file_name.to_os_string();
    lock_name.push(".exclusivelock");
    Ok(canon_parent.join(lock_name))
}

impl ExclusiveRuntimeLock {
    pub fn try_acquire(lock_path: &Path) -> Result<Self, ExclusiveLockError> {
        let exclusive_path =
            canonical_exclusive_lock_path(lock_path).map_err(ExclusiveLockError::Io)?;
        #[allow(unused_mut)]
        let mut opts = OpenOptions::new();
        opts.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
            opts.custom_flags(libc::O_NOFOLLOW);
        }
        let file = opts.open(&exclusive_path).map_err(ExclusiveLockError::Io)?;

        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::Foundation::{ERROR_LOCK_VIOLATION, HANDLE};
            use windows_sys::Win32::Storage::FileSystem::{
                LockFileEx, LOCKFILE_EXCLUSIVE_LOCK, LOCKFILE_FAIL_IMMEDIATELY,
            };
            use windows_sys::Win32::System::IO::OVERLAPPED;

            let handle = file.as_raw_handle() as HANDLE;
            let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
            let ok = unsafe {
                LockFileEx(
                    handle,
                    LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
                    0,
                    1,
                    0,
                    &mut overlapped,
                )
            };
            if ok == 0 {
                let err = io::Error::last_os_error();
                if err.raw_os_error() == Some(ERROR_LOCK_VIOLATION as i32) {
                    return Err(ExclusiveLockError::AlreadyLocked);
                }
                return Err(ExclusiveLockError::Io(err));
            }
        }

        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;

            let set = IN_PROCESS_RUNTIME_LOCKS
                .get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()));
            {
                let mut guard = set.lock().map_err(|_| {
                    ExclusiveLockError::Io(io::Error::new(
                        io::ErrorKind::Other,
                        "in-process runtime lock registry poisoned",
                    ))
                })?;
                if guard.contains(&exclusive_path) {
                    return Err(ExclusiveLockError::AlreadyLocked);
                }
                guard.insert(exclusive_path.clone());
            }

            let fd = file.as_raw_fd();
            if unsafe { libc::fchmod(fd, 0o600) } != 0 {
                let err = io::Error::last_os_error();
                if let Ok(mut guard) = set.lock() {
                    guard.remove(&exclusive_path);
                }
                return Err(ExclusiveLockError::Io(err));
            }
            let rc = unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) };
            if rc != 0 {
                let err = io::Error::last_os_error();
                if let Ok(mut guard) = set.lock() {
                    guard.remove(&exclusive_path);
                }
                if err.kind() == io::ErrorKind::WouldBlock
                    || matches!(err.raw_os_error(), Some(c) if c == libc::EWOULDBLOCK || c == libc::EAGAIN)
                {
                    return Err(ExclusiveLockError::AlreadyLocked);
                }
                return Err(ExclusiveLockError::Io(err));
            }
        }

        Ok(Self {
            _file: file,
            path: exclusive_path,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(unix)]
impl Drop for ExclusiveRuntimeLock {
    fn drop(&mut self) {
        if let Some(set) = IN_PROCESS_RUNTIME_LOCKS.get() {
            if let Ok(mut guard) = set.lock() {
                guard.remove(&self.path);
            }
        }
    }
}

#[cfg(windows)]
fn current_user_only_sddl() -> io::Result<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HLOCAL};
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows_sys::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(io::Error::last_os_error());
        }

        let mut needed: u32 = 0;
        GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut needed);
        let mut buf = vec![0u8; needed as usize];
        let ok_info = GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr() as *mut _,
            needed,
            &mut needed,
        );
        CloseHandle(token);
        if ok_info == 0 {
            return Err(io::Error::last_os_error());
        }

        let token_user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut sid_wstr: *mut u16 = std::ptr::null_mut();
        if ConvertSidToStringSidW(token_user.User.Sid, &mut sid_wstr) == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut len = 0usize;
        while *sid_wstr.add(len) != 0 {
            len += 1;
        }
        let sid_str = String::from_utf16_lossy(std::slice::from_raw_parts(sid_wstr, len));
        LocalFree(sid_wstr as HLOCAL);

        Ok(format!("D:P(A;;FA;;;{})", sid_str))
    }
}

/// Creates a new file with a protected user-only DACL at creation time BEFORE writing
/// any secret bytes so token contents never exist under inherited parent ACLs.
#[cfg(windows)]
pub fn write_file_with_user_only_dacl(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::ffi::OsStr;
    use std::io::Write;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::{FromRawHandle, RawHandle};
    use windows_sys::Win32::Foundation::{LocalFree, HLOCAL, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_WRITE,
    };

    let sddl = current_user_only_sddl()?;
    let sddl_w: Vec<u16> = OsStr::new(&sddl).encode_wide().chain(Some(0)).collect();
    let path_w: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();

    let mut file = unsafe {
        let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl_w.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            std::ptr::null_mut(),
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }

        let mut sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd,
            bInheritHandle: 0,
        };
        let handle = CreateFileW(
            path_w.as_ptr(),
            FILE_GENERIC_WRITE,
            0,
            &mut sa,
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        );
        let os_err = if handle == INVALID_HANDLE_VALUE {
            Some(io::Error::last_os_error())
        } else {
            None
        };
        LocalFree(sd as HLOCAL);

        if let Some(err) = os_err {
            return Err(err);
        }
        File::from_raw_handle(handle as RawHandle)
    };

    if let Err(e) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(e);
    }
    Ok(())
}

#[cfg(windows)]
pub fn apply_user_only_acl(path: &Path) -> io::Result<()> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{LocalFree, ERROR_SUCCESS, HLOCAL};
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, SetNamedSecurityInfoW, SDDL_REVISION_1,
        SE_FILE_OBJECT,
    };
    use windows_sys::Win32::Security::{
        GetSecurityDescriptorDacl, ACL, DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR,
        PROTECTED_DACL_SECURITY_INFORMATION,
    };

    let sddl = current_user_only_sddl()?;
    unsafe {
        let sddl_w: Vec<u16> = OsStr::new(&sddl).encode_wide().chain(Some(0)).collect();
        let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl_w.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            std::ptr::null_mut(),
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }

        let mut dacl_present = 0i32;
        let mut dacl: *mut ACL = std::ptr::null_mut();
        let mut dacl_defaulted = 0i32;
        let ok_dacl = GetSecurityDescriptorDacl(sd, &mut dacl_present, &mut dacl, &mut dacl_defaulted);
        if ok_dacl == 0 || dacl_present == 0 || dacl.is_null() {
            LocalFree(sd as HLOCAL);
            return Err(io::Error::new(io::ErrorKind::Other, "failed to extract DACL"));
        }

        let path_w: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let status = SetNamedSecurityInfoW(
            path_w.as_ptr() as *mut u16,
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            dacl,
            std::ptr::null_mut(),
        );
        LocalFree(sd as HLOCAL);

        if status != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(status as i32));
        }
    }
    Ok(())
}

#[cfg(windows)]
pub fn read_file_sddl(path: &Path) -> io::Result<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{LocalFree, ERROR_SUCCESS, HLOCAL};
    use windows_sys::Win32::Security::Authorization::{
        ConvertSecurityDescriptorToStringSecurityDescriptorW, GetNamedSecurityInfoW, SDDL_REVISION_1,
        SE_FILE_OBJECT,
    };
    use windows_sys::Win32::Security::{DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR};

    unsafe {
        let path_w: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        let status = GetNamedSecurityInfoW(
            path_w.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut sd,
        );
        if status != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(status as i32));
        }
        let mut str_sd: *mut u16 = std::ptr::null_mut();
        let ok = ConvertSecurityDescriptorToStringSecurityDescriptorW(
            sd,
            SDDL_REVISION_1,
            DACL_SECURITY_INFORMATION,
            &mut str_sd,
            std::ptr::null_mut(),
        );
        LocalFree(sd as HLOCAL);
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut len = 0usize;
        while *str_sd.add(len) != 0 {
            len += 1;
        }
        let out = String::from_utf16_lossy(std::slice::from_raw_parts(str_sd, len));
        LocalFree(str_sd as HLOCAL);
        Ok(out)
    }
}

#[cfg(unix)]
pub fn write_file_with_user_only_dacl(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    if let Err(e) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(e);
    }
    apply_user_only_acl(path)?;
    Ok(())
}

#[cfg(not(any(windows, unix)))]
pub fn write_file_with_user_only_dacl(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    if let Err(e) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(e);
    }
    Ok(())
}

#[cfg(unix)]
pub fn apply_user_only_acl(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
}

#[cfg(not(any(windows, unix)))]
pub fn apply_user_only_acl(_path: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(windows)]
pub fn query_process_start_time_100ns(pid: u32) -> io::Result<Option<u64>> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            let err = io::Error::last_os_error();
            if err.raw_os_error() == Some(87) {
                return Ok(None);
            }
            return Err(err);
        }

        let mut exit_code: u32 = 0;
        let ok_exit = GetExitCodeProcess(handle, &mut exit_code);
        if ok_exit != 0 && exit_code != STILL_ACTIVE as u32 {
            CloseHandle(handle);
            return Ok(None);
        }

        let mut creation = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut exit = creation;
        let mut kernel = creation;
        let mut user = creation;

        let ok = GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user);
        CloseHandle(handle);

        if ok == 0 {
            return Err(io::Error::last_os_error());
        }

        let start = ((creation.dwHighDateTime as u64) << 32) | (creation.dwLowDateTime as u64);
        Ok(Some(start))
    }
}

#[cfg(target_os = "macos")]
pub fn query_process_start_time_100ns(pid: u32) -> io::Result<Option<u64>> {
    if pid == 0 || pid > i32::MAX as u32 {
        return Ok(None);
    }
    const SZOMB: u32 = 5;
    unsafe {
        let mut info: libc::proc_bsdinfo = std::mem::zeroed();
        let expected_size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
        let ret = libc::proc_pidinfo(
            pid as libc::c_int,
            libc::PROC_PIDTBSDINFO,
            0,
            (&mut info as *mut libc::proc_bsdinfo).cast(),
            expected_size,
        );
        if ret <= 0 {
            let err = io::Error::last_os_error();
            if matches!(err.raw_os_error(), Some(libc::ESRCH) | Some(libc::EINVAL)) {
                return Ok(None);
            }
            return Err(err);
        }
        if ret < expected_size || info.pbi_status == SZOMB {
            return Ok(None);
        }
        let start_100ns = (info.pbi_start_tvsec as u64)
            .saturating_mul(10_000_000)
            .saturating_add((info.pbi_start_tvusec as u64).saturating_mul(10));
        Ok(Some(start_100ns))
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn query_process_start_time_100ns(_pid: u32) -> io::Result<Option<u64>> {
    Ok(None)
}

#[derive(Debug, PartialEq, Eq)]
pub enum LockStatus {
    NoLock,
    LiveMatch(RuntimeLockRecord),
    StaleDeadPid(RuntimeLockRecord),
    StalePidReused {
        record: RuntimeLockRecord,
        observed_start_time: u64,
    },
}

pub fn inspect_lock(lock_path: &Path) -> io::Result<LockStatus> {
    if !lock_path.exists() {
        return Ok(LockStatus::NoLock);
    }
    let content = fs::read_to_string(lock_path)?;
    let record: RuntimeLockRecord = serde_json::from_str(content.trim_start_matches('\u{feff}'))
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    match query_process_start_time_100ns(record.pid)? {
        None => Ok(LockStatus::StaleDeadPid(record)),
        Some(observed) => {
            if observed == record.process_start_time_100ns {
                Ok(LockStatus::LiveMatch(record))
            } else {
                Ok(LockStatus::StalePidReused {
                    record,
                    observed_start_time: observed,
                })
            }
        }
    }
}

pub fn write_lock_atomic(lock_path: &Path, record: &RuntimeLockRecord) -> io::Result<()> {
    if let Some(parent) = lock_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp_path = PathBuf::from(format!(
        "{}.tmp.{}.{}",
        lock_path.display(),
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    let json = serde_json::to_string_pretty(record)
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
    write_file_with_user_only_dacl(&tmp_path, json.as_bytes())?;
    let publish_res = (|| -> io::Result<()> {
        if lock_path.exists() {
            fs::remove_file(lock_path)?;
        }
        fs::rename(&tmp_path, lock_path)?;
        apply_user_only_acl(lock_path)?;
        Ok(())
    })();
    if let Err(e) = publish_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    Ok(())
}

pub fn now_epoch_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}
