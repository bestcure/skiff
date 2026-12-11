use sp08_os_isolation::{
    evaluate_unattended_execution, resolve_confined_worktree_path, sha256_str, ApprovalRegistry,
    ApprovalToken, EnforcementLevel, PermissionProfile, UnattendedDecision,
};
use std::process::Command;

#[cfg(windows)]
use sp08_os_isolation::KillOnCloseJob;

#[test]
fn path_traversal_ntfs_junction_and_secret_escape_are_blocked() {
    let base = std::env::current_dir()
        .unwrap()
        .join("tmp")
        .join("path_escape_test");
    let _ = std::fs::remove_dir_all(&base);
    let worktree = base.join("worktree_allowed");
    let outside = base.join("outside_worktree");
    let secrets = base.join("secrets");
    std::fs::create_dir_all(&worktree).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::create_dir_all(&secrets).unwrap();
    std::fs::write(worktree.join("allowed.txt"), b"ok").unwrap();
    std::fs::write(outside.join("host_secret.txt"), b"OUTSIDE").unwrap();
    std::fs::write(secrets.join("vault.key"), b"KEY").unwrap();

    // Valid relative path inside worktree succeeds
    assert!(resolve_confined_worktree_path(&worktree, Some(&secrets), &worktree.join("allowed.txt")).is_ok());
    // Parent traversal `..` outside worktree fails
    assert!(resolve_confined_worktree_path(
        &worktree,
        Some(&secrets),
        &worktree.join("..").join("outside_worktree").join("host_secret.txt")
    )
    .is_err());
    // Secret path inside or outside fails
    assert!(resolve_confined_worktree_path(&worktree, Some(&secrets), &secrets.join("vault.key")).is_err());
    std::fs::write(worktree.join("leaked.pem"), b"PEM").unwrap();
    assert!(resolve_confined_worktree_path(&worktree, Some(&secrets), &worktree.join("leaked.pem")).is_err());

    // NTFS directory junction escape inside worktree pointing outside is canonicalized & blocked
    #[cfg(windows)]
    {
        let junction = worktree.join("escape_link");
        let mk = Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &junction.display().to_string(),
                &outside.display().to_string(),
            ])
            .output()
            .unwrap();
        assert!(mk.status.success(), "mklink /J failed");
        let err = resolve_confined_worktree_path(
            &worktree,
            Some(&secrets),
            &junction.join("host_secret.txt"),
        )
        .expect_err("NTFS junction pointing outside worktree MUST be blocked");
        assert!(err.contains("path_escape_blocked"));
    }

    let _ = std::fs::remove_dir_all(&base);
}

#[cfg(windows)]
#[test]
fn windows_job_object_terminates_parent_and_grandchild_zero_orphans() {
    let base = std::env::current_dir()
        .unwrap()
        .join("tmp")
        .join("job_test");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let pid_file = base.join("grandchild.pid");

    let job = KillOnCloseJob::create_kill_on_close().expect("create job object");
    let ps_cmd = format!(
        "$p = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile','-Command','Start-Sleep -Seconds 30') -PassThru -WindowStyle Hidden; [System.IO.File]::WriteAllText('{}', [string]$p.Id); Start-Sleep -Seconds 30",
        pid_file.display().to_string().replace('\'', "''")
    );
    let mut parent = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &ps_cmd])
        .spawn()
        .unwrap();
    let parent_pid = parent.id();
    job.assign_pid(parent_pid).expect("assign parent to job");

    // Wait until grandchild PID file is written
    let start = std::time::Instant::now();
    while !pid_file.exists() {
        assert!(start.elapsed() < std::time::Duration::from_secs(10), "timed out waiting for grandchild pid");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let grandchild_pid: u32 = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();

    // Closing the Job Object kills BOTH parent & grandchild immediately!
    drop(job);
    let _ = parent.wait();
    std::thread::sleep(std::time::Duration::from_millis(300));

    let check = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-Command",
            &format!(
                "$alive = Get-Process -Id {},{} -ErrorAction SilentlyContinue; if ($alive) {{ exit 1 }} else {{ exit 0 }}",
                parent_pid, grandchild_pid
            ),
        ])
        .output()
        .unwrap();
    assert!(check.status.success(), "grandchild or parent orphaned after Job close!");

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn exact_approval_single_use_tamper_expiry_and_unattended_policy_gate() {
    let base = std::env::current_dir().unwrap();
    let token = ApprovalToken {
        approval_id: "apr-001".to_string(),
        command_sha256: sha256_str("git push origin feat/x"),
        target_canon_sha256: sha256_str(&base.display().to_string()),
        revision_sha: "abc1234".to_string(),
        expires_at_ms: 10_000,
    };
    let mut reg = ApprovalRegistry::new();

    // Revision tamper fails
    assert!(reg
        .consume_exact(&token, "git push origin feat/x", &base, "OTHER_SHA", 5_000)
        .is_err());
    // Command tamper fails
    assert!(reg
        .consume_exact(&token, "git push --force origin main", &base, "abc1234", 5_000)
        .is_err());
    // Expired fails
    assert!(reg
        .consume_exact(&token, "git push origin feat/x", &base, "abc1234", 10_001)
        .is_err());
    // Valid once succeeds
    assert!(reg
        .consume_exact(&token, "git push origin feat/x", &base, "abc1234", 5_000)
        .is_ok());
    // Replay of spent approval fails!
    assert!(reg
        .consume_exact(&token, "git push origin feat/x", &base, "abc1234", 5_000)
        .is_err());

    // Unattended Autonomous execution gate
    assert!(matches!(
        evaluate_unattended_execution(PermissionProfile::Autonomous, EnforcementLevel::L0None),
        UnattendedDecision::DenyUnattended(_)
    ));
    assert!(matches!(
        evaluate_unattended_execution(
            PermissionProfile::Autonomous,
            EnforcementLevel::L1ProcessTreeAndPathAcl
        ),
        UnattendedDecision::DenyUnattended(_)
    ));
    assert_eq!(
        evaluate_unattended_execution(PermissionProfile::Autonomous, EnforcementLevel::L2OsSandbox),
        UnattendedDecision::Allow
    );
    assert_eq!(
        evaluate_unattended_execution(PermissionProfile::Autonomous, EnforcementLevel::L3ContainerVm),
        UnattendedDecision::Allow
    );
}
