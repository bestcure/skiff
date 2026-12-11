use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EnforcementLevel {
    L0None = 0,
    L1ProcessTreeAndPathAcl = 1,
    L2OsSandbox = 2,
    L3ContainerVm = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PermissionProfile {
    ReadOnly = 0,
    Balanced = 1,
    Custom = 2,
    Autonomous = 3,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnattendedDecision {
    Allow,
    DenyUnattended(String),
}

pub fn evaluate_unattended_execution(
    profile: PermissionProfile,
    verified_level: EnforcementLevel,
) -> UnattendedDecision {
    match profile {
        PermissionProfile::Autonomous if verified_level < EnforcementLevel::L2OsSandbox => {
            UnattendedDecision::DenyUnattended(format!(
                "unattended Autonomous profile denied: verified enforcement {:?} < required L2OsSandbox",
                verified_level
            ))
        }
        // Fail closed on unattended Custom profiles unless OS L2+ sandboxing is verified.
        PermissionProfile::Custom if verified_level < EnforcementLevel::L2OsSandbox => {
            UnattendedDecision::DenyUnattended(format!(
                "unattended Custom profile denied: verified enforcement {:?} < required L2OsSandbox",
                verified_level
            ))
        }
        _ => UnattendedDecision::Allow,
    }
}

/// Ensures delegated subagents/workers cannot escalate beyond parent permission ceiling
/// and still honor unattended OS isolation constraints.
pub fn evaluate_delegated_execution(
    parent_profile: PermissionProfile,
    requested_profile: PermissionProfile,
    verified_level: EnforcementLevel,
    unattended: bool,
) -> UnattendedDecision {
    if requested_profile > parent_profile {
        return UnattendedDecision::DenyUnattended(format!(
            "delegation_escalation_denied: requested {:?} exceeds parent ceiling {:?}",
            requested_profile, parent_profile
        ));
    }
    if unattended {
        evaluate_unattended_execution(requested_profile, verified_level)
    } else {
        UnattendedDecision::Allow
    }
}

fn is_restricted_secret_path(path: &Path) -> Option<String> {
    for comp in path.components() {
        let s = comp.as_os_str().to_string_lossy().to_ascii_lowercase();
        if s == "secrets"
            || s == ".env"
            || s.starts_with(".env.")
            || s == "id_rsa"
            || s == "id_ed25519"
            || s == "id_ecdsa"
            || s == "credentials.json"
            || s == "credentials"
            || s == ".npmrc"
            || s == ".git-credentials"
            || s.ends_with(".key")
            || s.ends_with(".pem")
            || s.ends_with(".pfx")
            || s.ends_with(".p12")
            || s.ends_with(".secret")
        {
            return Some(format!(
                "secret_component_blocked: '{}' matches restricted secret pattern '{}'",
                path.display(),
                s
            ));
        }
    }
    None
}

fn verify_boundaries(
    canon_root: &Path,
    secrets_dir: Option<&Path>,
    canon_target: &Path,
) -> Result<(), String> {
    if !canon_target.starts_with(canon_root) {
        return Err(format!(
            "path_escape_blocked: '{}' resolves outside '{}'",
            canon_target.display(),
            canon_root.display()
        ));
    }
    if let Some(sec) = secrets_dir {
        if let Ok(canon_sec) = std::fs::canonicalize(sec) {
            if canon_target.starts_with(&canon_sec) {
                return Err(format!(
                    "secret_access_blocked: '{}' targets secrets boundary",
                    canon_target.display()
                ));
            }
        }
    }
    if let Some(err) = is_restricted_secret_path(canon_target) {
        return Err(err);
    }
    Ok(())
}

/// Static path-string pre-check ONLY: anchors relative paths to `allowed_worktree`
/// and checks existing ancestor canonical paths and secret filename patterns.
///
/// SECURITY WARNING: Do NOT pass the returned `PathBuf` directly to raw `std::fs::read`
/// or `std::fs::write`! Raw path opens remain vulnerable to hardlinks, dangling symlinks,
/// and parent-junction TOCTOU swaps. Host file operations MUST open via
/// `open_confined_readonly_file` or `open_confined_write_file`.
pub fn resolve_confined_worktree_path(
    allowed_worktree: &Path,
    secrets_dir: Option<&Path>,
    candidate_path: &Path,
) -> Result<PathBuf, String> {
    let canon_root = std::fs::canonicalize(allowed_worktree)
        .map_err(|e| format!("failed to canonicalize worktree root: {}", e))?;

    // CRITICAL: Never test `.exists()` on an unanchored relative path against process cwd!
    let anchored = if candidate_path.is_absolute() {
        candidate_path.to_path_buf()
    } else {
        canon_root.join(candidate_path)
    };

    let canon_target = if anchored.exists() {
        std::fs::canonicalize(&anchored)
            .map_err(|e| format!("failed to canonicalize target: {}", e))?
    } else {
        let parent = anchored
            .parent()
            .ok_or_else(|| "target path lacks parent".to_string())?;
        let canon_parent = std::fs::canonicalize(parent)
            .map_err(|e| format!("failed to canonicalize parent: {}", e))?;
        let leaf = anchored
            .file_name()
            .ok_or_else(|| "target path lacks file name".to_string())?;
        canon_parent.join(leaf)
    };

    verify_boundaries(&canon_root, secrets_dir, &canon_target)?;
    Ok(canon_target)
}

/// Host-broker safe read open: resolves anchored path, opens with `FILE_FLAG_OPEN_REPARSE_POINT`
/// on Windows, rejects symlinks/reparse points and hardlinks (`nNumberOfLinks > 1`), then
/// re-verifies the opened handle's canonical path against `canon_root` + secret rules.
///
/// NOTE: This shrinks TOCTOU for host-mediated file reads only; unisolated external child CLIs
/// executing direct syscalls still require L2/L3 OS confinement.
#[cfg(windows)]
pub fn open_confined_readonly_file(
    allowed_worktree: &Path,
    secrets_dir: Option<&Path>,
    candidate_path: &Path,
) -> Result<(std::fs::File, PathBuf), String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, GetFinalPathNameByHandleW, BY_HANDLE_FILE_INFORMATION,
    };

    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;

    let pre_canon = resolve_confined_worktree_path(allowed_worktree, secrets_dir, candidate_path)?;
    let canon_root = std::fs::canonicalize(allowed_worktree)
        .map_err(|e| format!("failed to canonicalize worktree root: {}", e))?;

    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(&pre_canon)
        .map_err(|e| format!("open_confined_failed: {}", e))?;

    let raw_h = file.as_raw_handle();
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetFileInformationByHandle(raw_h, &mut info) };
    if ok == 0 {
        return Err(format!(
            "GetFileInformationByHandle failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    if (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
        return Err(format!(
            "reparse_point_blocked: '{}' is a symlink/reparse point",
            pre_canon.display()
        ));
    }
    if info.nNumberOfLinks > 1 {
        return Err(format!(
            "hardlink_escape_blocked: '{}' has {} links (max 1 permitted)",
            pre_canon.display(),
            info.nNumberOfLinks
        ));
    }

    let mut buf = vec![0u16; 32768];
    let len = unsafe { GetFinalPathNameByHandleW(raw_h, buf.as_mut_ptr(), buf.len() as u32, 0) };
    if len == 0 || (len as usize) >= buf.len() {
        return Err(format!(
            "GetFinalPathNameByHandleW failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    let post_canon = PathBuf::from(OsString::from_wide(&buf[..len as usize]));
    verify_boundaries(&canon_root, secrets_dir, &post_canon)?;
    Ok((file, post_canon))
}

/// Host-broker safe write open: pins the verified non-reparse parent directory handle
/// (without `FILE_SHARE_DELETE`), rejects intermediate reparse/dangling-symlink components,
/// opens target with `FILE_FLAG_OPEN_REPARSE_POINT` (without premature `.truncate(true)`),
/// rejects hardlinks (`nNumberOfLinks > 1`) & reparse points on the opened handle, verifies
/// `GetFinalPathNameByHandleW` strictly inside `canon_root`, and only then truncates (`set_len(0)`).
///
/// NOTE: Protects host-mediated file writes only; unisolated external child CLIs calling OS APIs
/// directly still require OS `L2`/`L3` containment.
#[cfg(windows)]
pub fn open_confined_write_file(
    allowed_worktree: &Path,
    secrets_dir: Option<&Path>,
    candidate_path: &Path,
    create_new: bool,
) -> Result<(std::fs::File, PathBuf), String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::os::windows::io::AsRawHandle;
    use std::path::Component;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, GetFinalPathNameByHandleW, BY_HANDLE_FILE_INFORMATION,
    };

    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
    const FILE_SHARE_READ: u32 = 0x0000_0001;
    const FILE_SHARE_WRITE: u32 = 0x0000_0002;

    let pre_canon = resolve_confined_worktree_path(allowed_worktree, secrets_dir, candidate_path)?;
    let canon_root = std::fs::canonicalize(allowed_worktree)
        .map_err(|e| format!("failed to canonicalize worktree root: {}", e))?;

    let rel = pre_canon
        .strip_prefix(&canon_root)
        .map_err(|_| "path_escape_blocked: target outside worktree root".to_string())?;
    let mut walk_cur = canon_root.clone();
    for comp in rel.components() {
        match comp {
            Component::Normal(seg) => walk_cur.push(seg),
            _ => return Err("path_escape_blocked: non-normal relative component".to_string()),
        }
        if let Ok(meta) = std::fs::symlink_metadata(&walk_cur) {
            if meta.file_type().is_symlink()
                || (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
            {
                return Err(format!(
                    "reparse_point_blocked: '{}' is a symlink/junction or dangling link",
                    walk_cur.display()
                ));
            }
        }
    }

    let parent = pre_canon
        .parent()
        .ok_or_else(|| "target path lacks parent".to_string())?;
    let leaf = pre_canon
        .file_name()
        .ok_or_else(|| "target path lacks file name".to_string())?;

    // Hold non-delete-shared parent directory handle to block parent junction swaps while opening leaf.
    let parent_dir_file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(parent)
        .map_err(|e| format!("open_parent_dir_failed: {}", e))?;

    let parent_h = parent_dir_file.as_raw_handle();
    let mut parent_info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(parent_h, &mut parent_info) } == 0 {
        return Err(format!(
            "GetFileInformationByHandle(parent) failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    if (parent_info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
        return Err(format!(
            "reparse_point_blocked: parent '{}' is a junction/symlink",
            parent.display()
        ));
    }

    let mut pbuf = vec![0u16; 32768];
    let plen =
        unsafe { GetFinalPathNameByHandleW(parent_h, pbuf.as_mut_ptr(), pbuf.len() as u32, 0) };
    if plen == 0 || (plen as usize) >= pbuf.len() {
        return Err(format!(
            "GetFinalPathNameByHandleW(parent) failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    let post_parent = PathBuf::from(OsString::from_wide(&pbuf[..plen as usize]));
    if !post_parent.starts_with(&canon_root) {
        return Err(format!(
            "path_escape_blocked: parent '{}' resolves outside '{}'",
            post_parent.display(),
            canon_root.display()
        ));
    }

    let pinned_target = post_parent.join(leaf);
    verify_boundaries(&canon_root, secrets_dir, &pinned_target)?;

    // Never pass `.truncate(true)` before handle checks complete!
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    if create_new {
        opts.create_new(true);
    } else {
        opts.create(true);
    }
    let file = opts
        .open(&pinned_target)
        .map_err(|e| format!("open_confined_write_failed: {}", e))?;

    let raw_h = file.as_raw_handle();
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(raw_h, &mut info) } == 0 {
        return Err(format!(
            "GetFileInformationByHandle(target) failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    if (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
        return Err(format!(
            "reparse_point_blocked: '{}' is a symlink/reparse point",
            pinned_target.display()
        ));
    }
    if info.nNumberOfLinks > 1 {
        return Err(format!(
            "hardlink_escape_blocked: '{}' has {} links (max 1 permitted)",
            pinned_target.display(),
            info.nNumberOfLinks
        ));
    }

    let mut tbuf = vec![0u16; 32768];
    let tlen = unsafe { GetFinalPathNameByHandleW(raw_h, tbuf.as_mut_ptr(), tbuf.len() as u32, 0) };
    if tlen == 0 || (tlen as usize) >= tbuf.len() {
        return Err(format!(
            "GetFinalPathNameByHandleW(target) failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    let post_canon = PathBuf::from(OsString::from_wide(&tbuf[..tlen as usize]));
    verify_boundaries(&canon_root, secrets_dir, &post_canon)?;

    if !create_new {
        file.set_len(0)
            .map_err(|e| format!("truncate_confined_failed: {}", e))?;
    }
    drop(parent_dir_file);
    Ok((file, post_canon))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct IssuedApproval {
    actor_id: String,
    command_sha256: String,
    target_canon_sha256: String,
    revision_sha: String,
    expires_at_ms: i64,
    spent: bool,
}

/// Host-authoritative single-use approval registry: clients only receive opaque `approval_id`
/// strings and cannot forge hash/expiry fields.
pub struct ApprovalRegistry {
    next_seq: u64,
    issued: HashMap<String, IssuedApproval>,
}

impl Default for ApprovalRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ApprovalRegistry {
    pub fn new() -> Self {
        Self {
            next_seq: 1,
            issued: HashMap::new(),
        }
    }

    pub fn issue_approval(
        &mut self,
        actor_id: &str,
        command: &str,
        canon_target: &Path,
        revision_sha: &str,
        expires_at_ms: i64,
    ) -> String {
        let approval_id = format!("apr-{:06}", self.next_seq);
        self.next_seq += 1;
        self.issued.insert(
            approval_id.clone(),
            IssuedApproval {
                actor_id: actor_id.to_string(),
                command_sha256: sha256_str(command),
                target_canon_sha256: sha256_str(&canon_target.display().to_string()),
                revision_sha: revision_sha.to_string(),
                expires_at_ms,
                spent: false,
            },
        );
        approval_id
    }

    pub fn consume_exact(
        &mut self,
        approval_id: &str,
        actor_id: &str,
        actual_command: &str,
        actual_canon_target: &Path,
        actual_revision_sha: &str,
        now_ms: i64,
    ) -> Result<(), String> {
        let rec = self
            .issued
            .get_mut(approval_id)
            .ok_or_else(|| format!("approval_unknown_or_forged: {}", approval_id))?;

        if rec.spent {
            return Err(format!("approval_replay_rejected: {}", approval_id));
        }
        if rec.actor_id != actor_id {
            return Err(format!(
                "approval_actor_mismatch: expected '{}' got '{}'",
                rec.actor_id, actor_id
            ));
        }
        if now_ms > rec.expires_at_ms {
            return Err(format!("approval_expired: {} > {}", now_ms, rec.expires_at_ms));
        }
        if sha256_str(actual_command) != rec.command_sha256 {
            return Err("approval_command_mismatch".to_string());
        }
        if sha256_str(&actual_canon_target.display().to_string()) != rec.target_canon_sha256 {
            return Err("approval_target_mismatch".to_string());
        }
        if actual_revision_sha != rec.revision_sha {
            return Err("approval_revision_mismatch".to_string());
        }
        rec.spent = true;
        Ok(())
    }
}

pub fn sha256_str(s: &str) -> String {
    let mut h = Sha256::new();
    h.update(s.as_bytes());
    h.finalize().iter().map(|b| format!("{:02x}", b)).collect()
}

#[cfg(windows)]
pub struct KillOnCloseJob {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
impl KillOnCloseJob {
    pub fn create_kill_on_close() -> Result<Self, String> {
        use std::mem::{size_of, zeroed};
        use windows_sys::Win32::System::JobObjects::{
            CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };
        unsafe {
            let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if h.is_null() {
                return Err(format!(
                    "CreateJobObjectW failed: {}",
                    std::io::Error::last_os_error()
                ));
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(
                h,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            if ok == 0 {
                windows_sys::Win32::Foundation::CloseHandle(h);
                return Err(format!(
                    "SetInformationJobObject failed: {}",
                    std::io::Error::last_os_error()
                ));
            }
            Ok(Self { handle: h })
        }
    }

    pub fn assign_pid(&self, pid: u32) -> Result<(), String> {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
        };
        unsafe {
            let proc_h = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid);
            if proc_h.is_null() {
                return Err(format!(
                    "OpenProcess({}) failed: {}",
                    pid,
                    std::io::Error::last_os_error()
                ));
            }
            let ok = AssignProcessToJobObject(self.handle, proc_h);
            CloseHandle(proc_h);
            if ok == 0 {
                return Err(format!(
                    "AssignProcessToJobObject({}) failed: {}",
                    pid,
                    std::io::Error::last_os_error()
                ));
            }
            Ok(())
        }
    }

    /// Eliminates the post-spawn race window: spawns the child process with `CREATE_SUSPENDED`,
    /// binds it to the `KillOnCloseJob` BEFORE any user code or grandchild spawn can execute,
    /// then resumes the initial suspended thread(s).
    pub fn spawn_suspended_in_job(
        &self,
        cmd: &mut std::process::Command,
    ) -> Result<std::process::Child, String> {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
        };
        use windows_sys::Win32::System::Threading::{
            OpenThread, ResumeThread, THREAD_SUSPEND_RESUME,
        };

        const CREATE_SUSPENDED: u32 = 0x0000_0004;
        cmd.creation_flags(CREATE_SUSPENDED);
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("spawn_suspended failed: {}", e))?;
        let pid = child.id();

        if let Err(err) = self.assign_pid(pid) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(err);
        }

        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
            if snap == INVALID_HANDLE_VALUE {
                let _ = child.kill();
                let _ = child.wait();
                return Err("CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD) failed".to_string());
            }
            let mut te: THREADENTRY32 = std::mem::zeroed();
            te.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
            let mut resumed = 0u32;
            if Thread32First(snap, &mut te) != 0 {
                loop {
                    if te.th32OwnerProcessID == pid {
                        let th = OpenThread(THREAD_SUSPEND_RESUME, 0, te.th32ThreadID);
                        if !th.is_null() {
                            if ResumeThread(th) != u32::MAX {
                                resumed += 1;
                            }
                            CloseHandle(th);
                        }
                    }
                    if Thread32Next(snap, &mut te) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
            if resumed == 0 {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("failed to resume suspended child thread for pid {}", pid));
            }
        }
        Ok(child)
    }
}

#[cfg(windows)]
impl Drop for KillOnCloseJob {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.handle);
            }
        }
    }
}
