use rusqlite::backup::Backup;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetExitCodeProcess, GetProcessTimes, OpenProcess,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeLockRecord {
    pub pid: u32,
    pub create_time_100ns: u64,
    pub host_id: String,
    pub boot_epoch: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LockAcquireOutcome {
    AcquiredNew,
    RecoveredStale(String),
    ActiveConflict(RuntimeLockRecord),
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
pub fn query_process_create_time_100ns(pid: u32) -> Option<u64> {
    const STILL_ACTIVE_CODE: u32 = 259;
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut exit_code: u32 = 0;
        let ok_exit = GetExitCodeProcess(handle, &mut exit_code);
        let mut c: FILETIME = std::mem::zeroed();
        let mut e: FILETIME = std::mem::zeroed();
        let mut k: FILETIME = std::mem::zeroed();
        let mut u: FILETIME = std::mem::zeroed();
        let ok_times = GetProcessTimes(handle, &mut c, &mut e, &mut k, &mut u);
        CloseHandle(handle);
        if ok_exit == 0 || exit_code != STILL_ACTIVE_CODE || ok_times == 0 {
            return None;
        }
        Some(((c.dwHighDateTime as u64) << 32) | (c.dwLowDateTime as u64))
    }
}

#[cfg(windows)]
pub fn current_process_identity(host_id: &str, boot_epoch: u64) -> RuntimeLockRecord {
    let pid = unsafe { GetCurrentProcessId() };
    let create_time_100ns = query_process_create_time_100ns(pid).unwrap_or(0);
    RuntimeLockRecord {
        pid,
        create_time_100ns,
        host_id: host_id.to_string(),
        boot_epoch,
    }
}

pub fn acquire_or_recover_lock(
    lock_path: &Path,
    new_holder: &RuntimeLockRecord,
) -> Result<LockAcquireOutcome, String> {
    if lock_path.exists() {
        let raw = std::fs::read_to_string(lock_path).map_err(|e| e.to_string())?;
        let existing: RuntimeLockRecord =
            serde_json::from_str(&raw).map_err(|e| format!("corrupt lock json: {e}"))?;

        if existing.boot_epoch != new_holder.boot_epoch {
            // Post-reboot epoch mismatch guarantees previous process cannot belong to live runtime
            let reason = format!(
                "boot_epoch changed {} -> {} (zero live process assumed across reboot)",
                existing.boot_epoch, new_holder.boot_epoch
            );
            std::fs::write(lock_path, serde_json::to_string_pretty(new_holder).unwrap())
                .map_err(|e| e.to_string())?;
            return Ok(LockAcquireOutcome::RecoveredStale(reason));
        }

        if let Some(live_create_time) = query_process_create_time_100ns(existing.pid) {
            if live_create_time == existing.create_time_100ns {
                return Ok(LockAcquireOutcome::ActiveConflict(existing));
            }
            let reason = format!(
                "PID {} was recycled by unrelated process (expected create_time={}, observed={})",
                existing.pid, existing.create_time_100ns, live_create_time
            );
            std::fs::write(lock_path, serde_json::to_string_pretty(new_holder).unwrap())
                .map_err(|e| e.to_string())?;
            return Ok(LockAcquireOutcome::RecoveredStale(reason));
        }

        let reason = format!("stale holder PID {} exited/killed", existing.pid);
        std::fs::write(lock_path, serde_json::to_string_pretty(new_holder).unwrap())
            .map_err(|e| e.to_string())?;
        return Ok(LockAcquireOutcome::RecoveredStale(reason));
    }

    if let Some(parent) = lock_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(lock_path, serde_json::to_string_pretty(new_holder).unwrap())
        .map_err(|e| e.to_string())?;
    Ok(LockAcquireOutcome::AcquiredNew)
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
        let p = artifact_root.join(&rel);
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

pub fn restore_from_backup(
    backup_db: &Path,
    expected_sha256: &str,
    target_db: &Path,
) -> Result<(), String> {
    let bytes = std::fs::read(backup_db).map_err(|e| e.to_string())?;
    let actual = sha256_hex(&bytes);
    if actual != expected_sha256 {
        return Err(format!(
            "Backup integrity mismatch before DB open: expected {}, got {}",
            expected_sha256, actual
        ));
    }
    if let Some(parent) = target_db.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::copy(backup_db, target_db).map_err(|e| e.to_string())?;
    let conn = open_wal_db(target_db).map_err(|e| e.to_string())?;
    // Restore safety contract: disable scheduled routines until explicit user re-confirmation
    conn.execute(
        "UPDATE routines SET enabled = 0, requires_user_confirmation = 1",
        [],
    )
    .map_err(|e| e.to_string())?;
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
