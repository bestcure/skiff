use rusqlite::backup::{Backup, StepResult};
use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(unix)]
use std::os::unix::io::AsRawFd;

#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;
#[cfg(windows)]
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
#[cfg(windows)]
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ACCESS_DENIED, FILETIME};
#[cfg(windows)]
use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_WRITE_THROUGH};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeLockRecord {
    pub pid: u32,
    pub create_time_100ns: u64,
    pub host_id: String,
    pub boot_epoch: u64,
}

#[cfg(unix)]
static IN_PROCESS_SP13_LOCKS: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashSet<PathBuf>>,
> = std::sync::OnceLock::new();

#[derive(Debug)]
pub struct RuntimeLockGuard {
    _file: Option<File>,
    #[cfg(unix)]
    canonical_lock_path: PathBuf,
    pub record: RuntimeLockRecord,
}

impl Drop for RuntimeLockGuard {
    fn drop(&mut self) {
        // Clear lock record metadata while the exclusive kernel handle is still held.
        // Hard-killed processes skip Drop, preserving {pid, create_time_100ns, boot_epoch} for crash recovery.
        if let Some(ref mut f) = self._file {
            let _ = f.set_len(0);
            let _ = f.sync_all();
        }
        drop(self._file.take());
        #[cfg(unix)]
        if let Some(set) = IN_PROCESS_SP13_LOCKS.get() {
            if let Ok(mut guard) = set.lock() {
                guard.remove(&self.canonical_lock_path);
            }
        }
    }
}

#[derive(Debug)]
pub enum LockAcquireOutcome {
    AcquiredNew(RuntimeLockGuard),
    RecoveredStale(String, RuntimeLockGuard),
    ActiveConflict(Option<RuntimeLockRecord>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProcessCheck {
    Dead,
    Alive(u64),
    Indeterminate(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecoveryAction {
    CliResume { bot_id: String },
    ContextReconstruction { bot_id: String, reason: String },
    UiStateRestore { layout_id: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CursorFetchOutcome {
    Events(Vec<(u64, String)>),
    SnapshotRequired {
        requested_cursor: u64,
        retained_floor_seq: u64,
        watermark_seq: u64,
        message_count: usize,
    },
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

#[cfg(windows)]
pub fn query_process_state(pid: u32) -> ProcessCheck {
    const STILL_ACTIVE_CODE: u32 = 259;
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            let err = GetLastError();
            if err == ERROR_ACCESS_DENIED {
                return ProcessCheck::Indeterminate(format!(
                    "OpenProcess({pid}) failed with ERROR_ACCESS_DENIED; failing closed"
                ));
            }
            return ProcessCheck::Dead;
        }
        let mut exit_code: u32 = 0;
        let ok_exit = GetExitCodeProcess(handle, &mut exit_code);
        let mut c: FILETIME = std::mem::zeroed();
        let mut e: FILETIME = std::mem::zeroed();
        let mut k: FILETIME = std::mem::zeroed();
        let mut u: FILETIME = std::mem::zeroed();
        let ok_times = GetProcessTimes(handle, &mut c, &mut e, &mut k, &mut u);
        CloseHandle(handle);
        if ok_exit == 0 || ok_times == 0 {
            return ProcessCheck::Indeterminate("GetExitCodeProcess/GetProcessTimes failed".into());
        }
        if exit_code != STILL_ACTIVE_CODE {
            return ProcessCheck::Dead;
        }
        ProcessCheck::Alive(((c.dwHighDateTime as u64) << 32) | (c.dwLowDateTime as u64))
    }
}

#[cfg(target_os = "macos")]
pub fn query_process_state(pid: u32) -> ProcessCheck {
    if pid == 0 || pid > i32::MAX as u32 {
        return ProcessCheck::Dead;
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
            let err = std::io::Error::last_os_error();
            return match err.raw_os_error() {
                Some(c) if c == libc::ESRCH || c == libc::EINVAL => ProcessCheck::Dead,
                Some(code) => ProcessCheck::Indeterminate(format!(
                    "macOS proc_pidinfo({pid}, PROC_PIDTBSDINFO) errno={code}; failing closed"
                )),
                None => ProcessCheck::Indeterminate(format!(
                    "macOS proc_pidinfo({pid}, PROC_PIDTBSDINFO) failed with unknown errno; failing closed"
                )),
            };
        }
        if ret < expected_size || info.pbi_status == SZOMB {
            return ProcessCheck::Dead;
        }
        let start_100ns = (info.pbi_start_tvsec as u64)
            .saturating_mul(10_000_000)
            .saturating_add((info.pbi_start_tvusec as u64).saturating_mul(10));
        ProcessCheck::Alive(start_100ns)
    }
}

#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn query_process_state(pid: u32) -> ProcessCheck {
    #[cfg(unix)]
    unsafe {
        let rc = libc::kill(pid as libc::pid_t, 0);
        if rc == 0 {
            return ProcessCheck::Indeterminate(format!(
                "POSIX pid {pid} alive without verified start-time check; failing closed"
            ));
        }
        match std::io::Error::last_os_error().raw_os_error() {
            Some(code) if code == libc::ESRCH => ProcessCheck::Dead,
            Some(code) => ProcessCheck::Indeterminate(format!(
                "POSIX kill({pid}, 0) errno={code}; failing closed"
            )),
            None => ProcessCheck::Indeterminate(format!(
                "POSIX kill({pid}, 0) failed with unknown errno; failing closed"
            )),
        }
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        ProcessCheck::Indeterminate("non-Windows process check unsupported".into())
    }
}

pub fn current_process_identity(host_id: &str, boot_epoch: u64) -> RuntimeLockRecord {
    let pid = std::process::id();
    #[cfg(any(windows, target_os = "macos"))]
    let create_time_100ns = match query_process_state(pid) {
        ProcessCheck::Alive(t) => t,
        _ => 0,
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let create_time_100ns = 0u64;
    RuntimeLockRecord {
        pid,
        create_time_100ns,
        host_id: host_id.to_string(),
        boot_epoch,
    }
}

fn canonical_sp13_lock_path(lock_path: &Path) -> Result<PathBuf, String> {
    let parent = match lock_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let canon_parent = std::fs::canonicalize(parent).map_err(|e| e.to_string())?;
    let file_name = lock_path
        .file_name()
        .ok_or_else(|| "lock_path must include a file name".to_string())?;
    Ok(canon_parent.join(file_name))
}

/// Kernel-enforced exclusive lock (Windows `share_mode(0)` / Unix `flock(LOCK_EX | LOCK_NB)`).
/// Holding the returned RuntimeLockGuard keeps mutual exclusion across concurrent processes.
pub fn acquire_or_recover_lock(
    lock_path: &Path,
    new_holder: &RuntimeLockRecord,
) -> Result<LockAcquireOutcome, String> {
    let lock_path = canonical_sp13_lock_path(lock_path)?;

    #[cfg(unix)]
    let in_process_registered = {
        let set = IN_PROCESS_SP13_LOCKS
            .get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()));
        let mut guard = set.lock().map_err(|_| "in-process lock mutex poisoned".to_string())?;
        if guard.contains(&lock_path) {
            let best_effort = std::fs::read_to_string(&lock_path)
                .ok()
                .and_then(|s| serde_json::from_str::<RuntimeLockRecord>(&s).ok());
            return Ok(LockAcquireOutcome::ActiveConflict(best_effort));
        }
        guard.insert(lock_path.clone());
        true
    };
    #[cfg(unix)]
    let release_in_process = |registered: bool, path: &PathBuf| {
        if registered {
            if let Some(set) = IN_PROCESS_SP13_LOCKS.get() {
                if let Ok(mut guard) = set.lock() {
                    guard.remove(path);
                }
            }
        }
    };

    let mut opts = OpenOptions::new();
    opts.read(true).write(true).create(true);
    #[cfg(windows)]
    opts.share_mode(0); // Exclusive kernel ownership; concurrent openers immediately hit sharing violation
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
        opts.custom_flags(libc::O_NOFOLLOW);
    }

    let mut file = match opts.open(&lock_path) {
        Ok(f) => f,
        Err(e) => {
            #[cfg(unix)]
            release_in_process(in_process_registered, &lock_path);
            #[cfg(windows)]
            let is_conflict = e.raw_os_error() == Some(32) || e.kind() == std::io::ErrorKind::PermissionDenied;
            #[cfg(not(windows))]
            let is_conflict = e.kind() == std::io::ErrorKind::PermissionDenied;
            if is_conflict {
                let best_effort = std::fs::read_to_string(&lock_path)
                    .ok()
                    .and_then(|s| serde_json::from_str::<RuntimeLockRecord>(&s).ok());
                return Ok(LockAcquireOutcome::ActiveConflict(best_effort));
            }
            return Err(format!("open lock failed: {e}"));
        }
    };

    #[cfg(unix)]
    unsafe {
        if libc::fchmod(file.as_raw_fd(), 0o600) != 0 {
            let err = std::io::Error::last_os_error();
            release_in_process(in_process_registered, &lock_path);
            return Err(format!("fchmod(0600) lock failed: {err}"));
        }
        if libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) != 0 {
            release_in_process(in_process_registered, &lock_path);
            let best_effort = std::fs::read_to_string(&lock_path)
                .ok()
                .and_then(|s| serde_json::from_str::<RuntimeLockRecord>(&s).ok());
            return Ok(LockAcquireOutcome::ActiveConflict(best_effort));
        }
    }

    let mut prev_raw = String::new();
    if let Err(e) = file.read_to_string(&mut prev_raw) {
        #[cfg(unix)]
        release_in_process(in_process_registered, &lock_path);
        return Err(e.to_string());
    }
    let stale_reason = if prev_raw.trim().is_empty() {
        None
    } else {
        let existing: RuntimeLockRecord = match serde_json::from_str(&prev_raw) {
            Ok(v) => v,
            Err(e) => {
                #[cfg(unix)]
                release_in_process(in_process_registered, &lock_path);
                return Err(format!("corrupt lock json: {e}"));
            }
        };
        if existing.boot_epoch != new_holder.boot_epoch {
            Some(format!(
                "boot_epoch changed {} -> {} (zero live process assumed across reboot)",
                existing.boot_epoch, new_holder.boot_epoch
            ))
        } else {
            match query_process_state(existing.pid) {
                ProcessCheck::Alive(live_create_time) => {
                    if live_create_time == existing.create_time_100ns {
                        #[cfg(unix)]
                        release_in_process(in_process_registered, &lock_path);
                        return Ok(LockAcquireOutcome::ActiveConflict(Some(existing)));
                    }
                    Some(format!(
                        "PID {} was recycled by unrelated process (expected create_time={}, observed={})",
                        existing.pid, existing.create_time_100ns, live_create_time
                    ))
                }
                ProcessCheck::Indeterminate(msg) => {
                    #[cfg(unix)]
                    release_in_process(in_process_registered, &lock_path);
                    return Err(format!("Fail-closed: indeterminate lock holder PID {}: {msg}", existing.pid));
                }
                ProcessCheck::Dead => {
                    Some(format!("stale holder PID {} exited/killed", existing.pid))
                }
            }
        }
    };

    let write_res = (|| -> Result<(), String> {
        file.set_len(0).map_err(|e| e.to_string())?;
        file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        file.write_all(serde_json::to_string_pretty(new_holder).unwrap().as_bytes())
            .map_err(|e| e.to_string())?;
        file.flush().map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(e) = write_res {
        #[cfg(unix)]
        release_in_process(in_process_registered, &lock_path);
        return Err(e);
    }

    let guard = RuntimeLockGuard {
        _file: Some(file),
        #[cfg(unix)]
        canonical_lock_path: lock_path,
        record: new_holder.clone(),
    };
    match stale_reason {
        Some(r) => Ok(LockAcquireOutcome::RecoveredStale(r, guard)),
        None => Ok(LockAcquireOutcome::AcquiredNew(guard)),
    }
}

pub fn open_wal_db(db_path: &Path) -> Result<Connection, rusqlite::Error> {
    if let Some(parent) = db_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let conn = Connection::open(db_path)?;
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = FULL;
        PRAGMA foreign_keys = ON;
        PRAGMA busy_timeout = 5000;
        CREATE TABLE IF NOT EXISTS meta (k TEXT PRIMARY KEY, v TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS runs (
            run_id TEXT PRIMARY KEY,
            bot_id TEXT NOT NULL,
            status TEXT NOT NULL,
            cli_resume_capability TEXT NOT NULL,
            updated_at_ms INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS message_parts (
            part_id TEXT PRIMARY KEY,
            run_id TEXT NOT NULL,
            seq INTEGER NOT NULL,
            text TEXT NOT NULL,
            partial INTEGER NOT NULL DEFAULT 0,
            interrupted INTEGER NOT NULL DEFAULT 0,
            FOREIGN KEY(run_id) REFERENCES runs(run_id)
        );
        CREATE TABLE IF NOT EXISTS command_receipts (
            command_id TEXT PRIMARY KEY,
            external_side_effect INTEGER NOT NULL,
            status TEXT NOT NULL,
            auto_retry_eligible INTEGER NOT NULL DEFAULT 0,
            side_effect_count INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS artifacts (
            artifact_id TEXT PRIMARY KEY,
            sha256 TEXT NOT NULL,
            rel_path TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS events (
            seq INTEGER PRIMARY KEY,
            payload TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS worktrees (
            worktree_id TEXT PRIMARY KEY,
            path TEXT NOT NULL,
            session_id TEXT NOT NULL,
            status TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS routines (
            routine_id TEXT PRIMARY KEY,
            next_run_at_ms INTEGER NOT NULL,
            enabled INTEGER NOT NULL,
            requires_user_confirmation INTEGER NOT NULL DEFAULT 0,
            status TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS ui_layouts (
            layout_id TEXT PRIMARY KEY,
            layout_json TEXT NOT NULL
        );
        ",
    )?;
    Ok(conn)
}

pub fn reconcile_after_crash_or_reboot(
    conn: &mut Connection,
    current_boot_epoch: u64,
    now_epoch_ms: u64,
) -> Result<(Vec<RecoveryAction>, usize), String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let mut actions = Vec::new();
    let mut interrupted_runs = Vec::new();

    {
        let mut stmt = tx
            .prepare("SELECT run_id, bot_id, cli_resume_capability FROM runs WHERE status = 'running'")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            interrupted_runs.push(row.map_err(|e| e.to_string())?);
        }
    }

    for (run_id, bot_id, resume_cap) in &interrupted_runs {
        // Interrupted runs NEVER silently promote to 'completed'
        tx.execute(
            "UPDATE runs SET status = 'interrupted', updated_at_ms = ?1 WHERE run_id = ?2",
            params![now_epoch_ms as i64, run_id],
        )
        .map_err(|e| e.to_string())?;
        tx.execute(
            "UPDATE message_parts SET interrupted = 1 WHERE run_id = ?1 AND partial = 1",
            params![run_id],
        )
        .map_err(|e| e.to_string())?;

        if resume_cap == "Supported" {
            actions.push(RecoveryAction::CliResume {
                bot_id: bot_id.clone(),
            });
        } else {
            actions.push(RecoveryAction::ContextReconstruction {
                bot_id: bot_id.clone(),
                reason: format!("cli_resume_capability={}", resume_cap),
            });
        }
    }

    // In-flight external side effects MUST become UnknownOutcome with auto_retry_eligible = 0
    tx.execute(
        "UPDATE command_receipts
         SET status = 'UnknownOutcome', auto_retry_eligible = 0
         WHERE status = 'in_flight' AND external_side_effect = 1",
        [],
    )
    .map_err(|e| e.to_string())?;

    // Missed scheduled routines marked 'Missed' without blind catch-up execution
    let missed_count = tx
        .execute(
            "UPDATE routines
             SET status = 'Missed'
             WHERE enabled = 1 AND next_run_at_ms < ?1 AND status = 'scheduled'",
            params![now_epoch_ms as i64],
        )
        .map_err(|e| e.to_string())?;

    // UI state restore distinct from CLI resume / context reconstruction
    {
        let mut lstmt = tx
            .prepare("SELECT layout_id FROM ui_layouts")
            .map_err(|e| e.to_string())?;
        let lrows = lstmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        for lid in lrows {
            actions.push(RecoveryAction::UiStateRestore {
                layout_id: lid.map_err(|e| e.to_string())?,
            });
        }
    }

    tx.execute(
        "INSERT OR REPLACE INTO meta (k, v) VALUES ('boot_epoch', ?1)",
        params![current_boot_epoch.to_string()],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok((actions, missed_count))
}

#[cfg(windows)]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

pub fn validate_artifact_rel_path(rel: &str) -> Result<PathBuf, &'static str> {
    if rel.is_empty()
        || rel.contains('\0')
        || rel.contains(':')
        || rel.starts_with('/')
        || rel.starts_with('\\')
    {
        return Err("InvalidArtifactPath");
    }
    let rel_path = Path::new(rel);
    if !rel_path.is_relative() || rel_path.is_absolute() || rel_path.has_root() {
        return Err("InvalidArtifactPath");
    }
    let mut cleaned = PathBuf::new();
    for comp in rel_path.components() {
        match comp {
            Component::Normal(seg) => cleaned.push(seg),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err("InvalidArtifactPath");
            }
        }
    }
    if cleaned.as_os_str().is_empty() {
        return Err("InvalidArtifactPath");
    }
    Ok(cleaned)
}

fn path_has_reparse_or_symlink(root: &Path, rel_cleaned: &Path) -> Result<bool, std::io::Error> {
    let mut cur = root.to_path_buf();
    for comp in rel_cleaned.components() {
        cur.push(comp);
        match std::fs::symlink_metadata(&cur) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Ok(true);
                }
                #[cfg(windows)]
                if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
                    return Ok(true);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e),
        }
    }
    Ok(false)
}

pub fn verify_artifacts(
    conn: &Connection,
    artifact_root: &Path,
) -> Result<Vec<(String, String)>, String> {
    let mut stmt = conn
        .prepare("SELECT artifact_id, sha256, rel_path FROM artifacts")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut results = Vec::new();
    for row in rows {
        let (id, expected_sha, rel) = row.map_err(|e| e.to_string())?;
        let cleaned = match validate_artifact_rel_path(&rel) {
            Ok(c) => c,
            Err(_) => {
                results.push((id, "InvalidArtifactPath".to_string()));
                continue;
            }
        };
        match path_has_reparse_or_symlink(artifact_root, &cleaned) {
            Ok(true) | Err(_) => {
                results.push((id, "InvalidArtifactPath".to_string()));
                continue;
            }
            Ok(false) => {}
        }
        let p = artifact_root.join(&cleaned);
        let status = match std::fs::read(&p) {
            Ok(bytes) => {
                if sha256_hex(&bytes) == expected_sha {
                    "Valid".to_string()
                } else {
                    "CorruptArtifact".to_string()
                }
            }
            Err(_) => "MissingArtifact".to_string(),
        };
        results.push((id, status));
    }
    Ok(results)
}

pub fn create_consistent_backup(src_db: &Path, backup_db: &Path) -> Result<String, String> {
    if let Some(parent) = backup_db.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    {
        let src = Connection::open(src_db).map_err(|e| e.to_string())?;
        let mut dst = Connection::open(backup_db).map_err(|e| e.to_string())?;
        let backup = Backup::new(&src, &mut dst).map_err(|e| e.to_string())?;
        backup
            .run_to_completion(50, Duration::from_millis(5), None)
            .map_err(|e| e.to_string())?;
    }
    let bytes = std::fs::read(backup_db).map_err(|e| e.to_string())?;
    Ok(sha256_hex(&bytes))
}

pub const SQLITE_HOT_JOURNAL_MAGIC: [u8; 8] = [0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7];

pub fn has_valid_hot_journal_header(journal_path: &Path) -> bool {
    let Ok(mut f) = File::open(journal_path) else {
        return false;
    };
    let Ok(meta) = f.metadata() else {
        return false;
    };
    if meta.len() < 512 {
        return false;
    }
    let mut header = [0u8; 8];
    if f.read_exact(&mut header).is_err() {
        return false;
    }
    header == SQLITE_HOT_JOURNAL_MAGIC
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreHook {
    None,
    FailAfterFirstStep,
    PauseAfterFirstStepForKill,
}

#[derive(Clone, Copy, Debug)]
pub struct RestoreOptions {
    pub pages_per_step: i32,
    pub hook: RestoreHook,
}

impl Default for RestoreOptions {
    fn default() -> Self {
        Self {
            pages_per_step: 16,
            hook: RestoreHook::None,
        }
    }
}

fn check_sqlite_integrity(conn: &Connection) -> Result<(), String> {
    let mut stmt = conn
        .prepare("PRAGMA integrity_check;")
        .map_err(|e| format!("Integrity check prepare failed: {e}"))?;
    let rows: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| format!("Integrity check query failed: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Integrity check row error: {e}"))?;
    if rows.len() == 1 && rows[0].eq_ignore_ascii_case("ok") {
        Ok(())
    } else {
        Err(format!("Database integrity_check failed: {:?}", rows))
    }
}

fn sweep_orphaned_staging_files(target_db: &Path) {
    let Some(parent) = target_db.parent() else {
        return;
    };
    let Some(file_name) = target_db.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    let prefix = format!("{file_name}.restore-staging.");
    if let Ok(entries) = std::fs::read_dir(parent) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                if name.starts_with(&prefix) {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
    }
}

/// Exclusive, crash-safe SQLite Online Backup restore (`CDX-W3R3-001`):
/// 1. Acquires unified `runtime_lock_path` via `acquire_or_recover_lock` (mutual exclusion vs Runtime & DB Writers).
/// 2. Reads & SHA-256 verifies `backup_db` once in memory before SQLite opens it.
/// 3. Stages bytes into `<target>.restore-staging.<pid>.<ms>`, verifies `integrity_check` and optional `artifact_root`,
///    disables routines (`enabled=0, requires_user_confirmation=1`), checkpoints WAL & converts staging to `DELETE` mode.
/// 4. When `target_db` exists: NEVER pre-deletes `<target>-wal`/`-shm`; runs verified `PRAGMA wal_checkpoint(TRUNCATE)`
///    (aborting cleanly on `BUSY` or uncheckpointed frames), acquires `locking_mode = EXCLUSIVE` + `journal_mode = DELETE`,
///    and restores via SQLite Online Backup API (`Backup::step`) under hot rollback-journal protection.
/// 5. Cleans `<staging>` and orphaned staging artifacts ONLY after restore commit & `integrity_check` succeed.
pub fn restore_from_backup(
    backup_db: &Path,
    expected_sha256: &str,
    target_db: &Path,
    runtime_lock_path: &Path,
) -> Result<(), String> {
    restore_from_backup_with_options(
        backup_db,
        expected_sha256,
        target_db,
        runtime_lock_path,
        None,
        &RestoreOptions::default(),
    )
}

pub fn restore_from_backup_with_options(
    backup_db: &Path,
    expected_sha256: &str,
    target_db: &Path,
    runtime_lock_path: &Path,
    artifact_root: Option<&Path>,
    options: &RestoreOptions,
) -> Result<(), String> {
    if let Some(parent) = target_db.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    // 1. Acquire unified exclusive runtime lock (rejects active Runtime / DB Writers fail-closed)
    let holder = current_process_identity("sp13-restore", 0);
    let _runtime_guard = match acquire_or_recover_lock(runtime_lock_path, &holder)? {
        LockAcquireOutcome::ActiveConflict(conflict) => {
            return Err(format!(
                "ActiveRuntimeLockConflict: cannot restore while writer holds lock (holder_pid={:?})",
                conflict.map(|r| r.pid)
            ));
        }
        LockAcquireOutcome::AcquiredNew(g) | LockAcquireOutcome::RecoveredStale(_, g) => g,
    };

    // 2. Single-read SHA-256 verification before SQLite touches backup bytes
    let verified_bytes = std::fs::read(backup_db).map_err(|e| e.to_string())?;
    let actual = sha256_hex(&verified_bytes);
    if actual != expected_sha256 {
        return Err(format!(
            "Backup integrity mismatch before DB open: expected {}, got {}",
            expected_sha256, actual
        ));
    }

    // 3. Prepare verified, sanitized staging DB in exclusive unique path
    let pid = std::process::id();
    let staging = std::path::PathBuf::from(format!(
        "{}.restore-staging.{}.{}",
        target_db.display(),
        pid,
        now_ms()
    ));
    let _ = std::fs::remove_file(&staging);
    {
        let mut st_opts = OpenOptions::new();
        st_opts.write(true).create_new(true);
        #[cfg(windows)]
        st_opts.share_mode(0);
        let mut st_file = st_opts.open(&staging).map_err(|e| e.to_string())?;
        st_file.write_all(&verified_bytes).map_err(|e| e.to_string())?;
        st_file.sync_all().map_err(|e| e.to_string())?;
    }

    let prep_result: Result<(), String> = (|| {
        let staged_conn = open_wal_db(&staging).map_err(|e| e.to_string())?;
        check_sqlite_integrity(&staged_conn)?;
        if let Some(root) = artifact_root {
            let art_outcomes = verify_artifacts(&staged_conn, root)?;
            for (art_id, status) in art_outcomes {
                if status != "Valid" {
                    return Err(format!(
                        "ArtifactIntegrityFailure before restore: artifact={} status={}",
                        art_id, status
                    ));
                }
            }
        }
        staged_conn
            .execute(
                "UPDATE routines SET enabled = 0, requires_user_confirmation = 1",
                [],
            )
            .map_err(|e| e.to_string())?;
        let (busy, log_frames, ckpt_frames): (i64, i64, i64) = staged_conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE);", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .map_err(|e| format!("Staging checkpoint failed: {e}"))?;
        if busy != 0 || (log_frames > 0 && ckpt_frames < log_frames) {
            return Err(format!(
                "Staging checkpoint incomplete: busy={busy}, log={log_frames}, ckpt={ckpt_frames}"
            ));
        }
        let jmode: String = staged_conn
            .query_row("PRAGMA journal_mode = DELETE;", [], |r| r.get(0))
            .map_err(|e| format!("Staging journal_mode switch failed: {e}"))?;
        if !jmode.eq_ignore_ascii_case("delete") {
            return Err(format!("Staging failed to leave WAL mode: {jmode}"));
        }
        Ok(())
    })();
    if let Err(e) = prep_result {
        let _ = std::fs::remove_file(&staging);
        return Err(e);
    }

    // 4. Restore into existing target via SQLite Online Backup API (rollback-journal crash safe)
    //    OR publish into absent target via atomic file creation. Target -wal/-shm are NEVER manually pre-deleted.
    if target_db.exists() {
        let tx_result: Result<(), String> = (|| {
            let mut target_conn =
                Connection::open_with_flags(target_db, OpenFlags::SQLITE_OPEN_READ_WRITE)
                    .map_err(|e| format!("Target open read-write failed: {e}"))?;
            target_conn
                .execute_batch("PRAGMA busy_timeout = 100;")
                .map_err(|e| e.to_string())?;

            // Ensure every committed frame in target WAL is flushed cleanly; abort on BUSY or incomplete checkpoint
            let (busy, log_frames, ckpt_frames): (i64, i64, i64) = target_conn
                .query_row("PRAGMA wal_checkpoint(TRUNCATE);", [], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })
                .map_err(|e| format!("CheckpointBusy: {e}"))?;
            if busy != 0 || (log_frames > 0 && ckpt_frames < log_frames) {
                return Err(format!(
                    "CheckpointBusy: active SQLite connection prevented full WAL checkpoint (busy={busy}, log={log_frames}, ckpt={ckpt_frames})"
                ));
            }

            target_conn
                .execute_batch("PRAGMA locking_mode = EXCLUSIVE; PRAGMA synchronous = FULL;")
                .map_err(|e| format!("Target exclusive locking failed: {e}"))?;
            let target_jmode: String = target_conn
                .query_row("PRAGMA journal_mode = DELETE;", [], |r| r.get(0))
                .map_err(|e| format!("CheckpointBusy: cannot transition target out of WAL: {e}"))?;
            if !target_jmode.eq_ignore_ascii_case("delete") {
                return Err(format!(
                    "CheckpointBusy: target remained in journal_mode={target_jmode}"
                ));
            }

            let pre_backup_target_sha = sha256_hex(
                &std::fs::read(target_db).map_err(|e| format!("Read pre-backup target failed: {e}"))?,
            );
            let journal_path = std::path::PathBuf::from(format!("{}-journal", target_db.display()));

            let src_conn =
                Connection::open_with_flags(&staging, OpenFlags::SQLITE_OPEN_READ_ONLY)
                    .map_err(|e| format!("Open staging read-only failed: {e}"))?;
            {
                let backup = Backup::new(&src_conn, &mut target_conn)
                    .map_err(|e| format!("Backup init failed: {e}"))?;
                let pages = options.pages_per_step.max(1);
                let mut hook_triggered = false;
                loop {
                    let step_res = backup
                        .step(pages)
                        .map_err(|e| format!("Online backup step failed: {e}"))?;
                    match step_res {
                        StepResult::Done => {
                            if options.hook != RestoreHook::None && !hook_triggered {
                                return Err(
                                    "HookInvariantViolated: backup completed before hot journal spilled and target file mutated".into(),
                                );
                            }
                            break;
                        }
                        StepResult::Busy | StepResult::Locked => {
                            return Err("CheckpointBusy: target locked during backup step".into());
                        }
                        StepResult::More => {
                            let prog = backup.progress();
                            if !hook_triggered && options.hook != RestoreHook::None && prog.remaining > 0 {
                                let valid_magic = has_valid_hot_journal_header(&journal_path);
                                let target_mutated = std::fs::read(target_db)
                                    .map(|b| sha256_hex(&b) != pre_backup_target_sha)
                                    .unwrap_or(false);
                                if valid_magic && target_mutated {
                                    hook_triggered = true;
                                    match options.hook {
                                        RestoreHook::None => {}
                                        RestoreHook::FailAfterFirstStep => {
                                            return Err(format!(
                                                "InjectedRestoreReplacementFailure: hot_journal_magic=d9d505f920a163d7 target_mutated=true remaining_pages={}",
                                                prog.remaining
                                            ));
                                        }
                                        RestoreHook::PauseAfterFirstStepForKill => {
                                            let jbytes = std::fs::metadata(&journal_path)
                                                .map(|m| m.len())
                                                .unwrap_or(0);
                                            println!(
                                                "RESTORE_MID_FLIGHT remaining={} journal_magic=d9d505f920a163d7 journal_bytes={} target_mutated=true pre_backup_sha={}",
                                                prog.remaining, jbytes, pre_backup_target_sha
                                            );
                                            let _ = std::io::stdout().flush();
                                            std::thread::sleep(Duration::from_secs(30));
                                        }
                                    }
                                }
                            }
                        }
                        other => {
                            return Err(format!(
                                "Unexpected backup step result: {:?}",
                                other
                            ));
                        }
                    }
                }
            }

            let final_mode: String = target_conn
                .query_row("PRAGMA journal_mode = WAL;", [], |r| r.get(0))
                .map_err(|e| format!("Failed restoring WAL mode: {e}"))?;
            if !final_mode.eq_ignore_ascii_case("wal") {
                return Err(format!("Unexpected post-restore journal_mode={final_mode}"));
            }
            target_conn
                .execute_batch("PRAGMA synchronous = FULL;")
                .map_err(|e| e.to_string())?;
            check_sqlite_integrity(&target_conn)?;
            Ok(())
        })();

        if let Err(e) = tx_result {
            let _ = std::fs::remove_file(&staging);
            return Err(e);
        }
    } else {
        let orphan_wal = std::path::PathBuf::from(format!("{}-wal", target_db.display()));
        if orphan_wal.exists() {
            let _ = std::fs::remove_file(&staging);
            return Err(format!(
                "OrphanTargetWalDetected: refusing to publish over absent DB while {} exists",
                orphan_wal.display()
            ));
        }
        #[cfg(windows)]
        {
            let src_w: Vec<u16> = staging.as_os_str().encode_wide().chain(Some(0)).collect();
            let dst_w: Vec<u16> = target_db.as_os_str().encode_wide().chain(Some(0)).collect();
            let ok = unsafe { MoveFileExW(src_w.as_ptr(), dst_w.as_ptr(), MOVEFILE_WRITE_THROUGH) };
            if ok == 0 {
                let err = std::io::Error::last_os_error();
                let _ = std::fs::remove_file(&staging);
                return Err(format!("Atomic MoveFileExW publish to new target failed: {err}"));
            }
        }
        #[cfg(not(windows))]
        {
            std::fs::rename(&staging, target_db).map_err(|e| {
                let _ = std::fs::remove_file(&staging);
                e.to_string()
            })?;
        }
        let target_conn = open_wal_db(target_db).map_err(|e| e.to_string())?;
        check_sqlite_integrity(&target_conn)?;
    }

    // 5. Cleanup current staging & any orphaned staging files ONLY AFTER committed restore passes integrity_check
    let _ = std::fs::remove_file(&staging);
    sweep_orphaned_staging_files(target_db);
    Ok(())
}

pub fn fetch_events_since(conn: &Connection, requested_cursor: u64) -> Result<CursorFetchOutcome, String> {
    let floor: u64 = conn
        .query_row(
            "SELECT COALESCE(CAST(v AS INTEGER), 1) FROM meta WHERE k = 'retained_floor_seq'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(1);
    let max_seq: u64 = conn
        .query_row("SELECT COALESCE(MAX(seq), 0) FROM events", [], |r| r.get(0))
        .unwrap_or(0);

    if requested_cursor > 0 && requested_cursor.saturating_add(1) < floor {
        let msg_count: usize = conn
            .query_row("SELECT COUNT(*) FROM message_parts", [], |r| r.get(0))
            .unwrap_or(0);
        return Ok(CursorFetchOutcome::SnapshotRequired {
            requested_cursor,
            retained_floor_seq: floor,
            watermark_seq: max_seq,
            message_count: msg_count,
        });
    }

    let mut stmt = conn
        .prepare("SELECT seq, payload FROM events WHERE seq > ?1 ORDER BY seq ASC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![requested_cursor as i64], |r| {
            Ok((r.get::<_, u64>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(|e| e.to_string())?;
    let mut evs = Vec::new();
    for r in rows {
        evs.push(r.map_err(|e| e.to_string())?);
    }
    Ok(CursorFetchOutcome::Events(evs))
}
