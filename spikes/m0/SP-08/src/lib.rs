use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EnforcementLevel {
    L0None = 0,
    L1ProcessTreeAndPathAcl = 1,
    L2OsSandbox = 2,
    L3ContainerVm = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionProfile {
    ReadOnly,
    Balanced,
    Autonomous,
    Custom,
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
        _ => UnattendedDecision::Allow,
    }
}

/// Validates that `candidate_path` resolves strictly inside `allowed_worktree`
/// (blocking `..`, NTFS junctions/symlinks pointing outside, and secret paths).
pub fn resolve_confined_worktree_path(
    allowed_worktree: &Path,
    secrets_dir: Option<&Path>,
    candidate_path: &Path,
) -> Result<PathBuf, String> {
    let canon_root = std::fs::canonicalize(allowed_worktree)
        .map_err(|e| format!("failed to canonicalize worktree root: {}", e))?;

    // Check existing parent if target leaf doesn't exist yet
    let canon_target = if candidate_path.exists() {
        std::fs::canonicalize(candidate_path)
            .map_err(|e| format!("failed to canonicalize target: {}", e))?
    } else {
        let joined = if candidate_path.is_absolute() {
            candidate_path.to_path_buf()
        } else {
            canon_root.join(candidate_path)
        };
        let parent = joined
            .parent()
            .ok_or_else(|| "target path lacks parent".to_string())?;
        let canon_parent = std::fs::canonicalize(parent)
            .map_err(|e| format!("failed to canonicalize parent: {}", e))?;
        let leaf = joined
            .file_name()
            .ok_or_else(|| "target path lacks file name".to_string())?;
        canon_parent.join(leaf)
    };

    if !canon_target.starts_with(&canon_root) {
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

    for comp in canon_target.components() {
        let s = comp.as_os_str().to_string_lossy().to_ascii_lowercase();
        if s == "secrets" || s.ends_with(".key") || s.ends_with(".pem") {
            return Err(format!(
                "secret_component_blocked: '{}' matches restricted secret path",
                canon_target.display()
            ));
        }
    }

    Ok(canon_target)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalToken {
    pub approval_id: String,
    pub command_sha256: String,
    pub target_canon_sha256: String,
    pub revision_sha: String,
    pub expires_at_ms: i64,
}

pub struct ApprovalRegistry {
    spent_ids: HashSet<String>,
}

impl ApprovalRegistry {
    pub fn new() -> Self {
        Self {
            spent_ids: HashSet::new(),
        }
    }

    pub fn consume_exact(
        &mut self,
        token: &ApprovalToken,
        actual_command: &str,
        actual_canon_target: &Path,
        actual_revision_sha: &str,
        now_ms: i64,
    ) -> Result<(), String> {
        if self.spent_ids.contains(&token.approval_id) {
            return Err(format!("approval_replay_rejected: {}", token.approval_id));
        }
        if now_ms > token.expires_at_ms {
            return Err(format!("approval_expired: {} > {}", now_ms, token.expires_at_ms));
        }
        let cmd_hash = sha256_str(actual_command);
        if cmd_hash != token.command_sha256 {
            return Err("approval_command_mismatch".to_string());
        }
        let tgt_hash = sha256_str(&actual_canon_target.display().to_string());
        if tgt_hash != token.target_canon_sha256 {
            return Err("approval_target_mismatch".to_string());
        }
        if actual_revision_sha != token.revision_sha {
            return Err("approval_revision_mismatch".to_string());
        }
        self.spent_ids.insert(token.approval_id.clone());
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
