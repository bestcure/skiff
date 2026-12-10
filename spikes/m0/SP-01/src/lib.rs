use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeLockRecord {
    pub pid: u32,
    pub process_start_time_100ns: u64,
    pub runtime_instance_id: String,
    pub ipc_addr: String,
    pub auth_token: String,
    pub started_at_epoch_ms: u128,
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
pub struct HealthResponse {
    pub pid: u32,
    pub process_start_time_100ns: u64,
    pub runtime_instance_id: String,
    pub worker_ticks: u64,
    pub total_events: usize,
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
            // ERROR_INVALID_PARAMETER (87) means PID does not exist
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

#[cfg(not(windows))]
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
    let tmp_path = PathBuf::from(format!("{}.tmp.{}", lock_path.display(), std::process::id()));
    let json = serde_json::to_string_pretty(record)
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
    fs::write(&tmp_path, json)?;
    if lock_path.exists() {
        let _ = fs::remove_file(lock_path);
    }
    fs::rename(&tmp_path, lock_path)?;
    Ok(())
}

pub fn now_epoch_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}
