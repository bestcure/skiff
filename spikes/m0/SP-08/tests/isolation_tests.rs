use sp08_os_isolation::{
    evaluate_delegated_execution, evaluate_unattended_execution, resolve_confined_worktree_path,
    ApprovalRegistry, EnforcementLevel, PermissionProfile, UnattendedDecision,
};
use std::path::PathBuf;
use std::process::Command;

#[cfg(windows)]
use sp08_os_isolation::{
    open_confined_readonly_file, open_confined_write_file, KillOnCloseJob,
};
#[cfg(windows)]
use std::io::Write;

#[test]
fn path_traversal_relative_cwd_bypass_hardlink_reparse_and_secrets_blocked() {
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

    // Valid relative path INSIDE worktree succeeds when anchored to worktree (even if cwd != worktree)
    assert!(resolve_confined_worktree_path(
        &worktree,
        Some(&secrets),
        &PathBuf::from("allowed.txt")
    )
    .is_ok());

    // Relative path existing relative to process cwd MUST be anchored to worktree and blocked!
    let rel_existing_escape = PathBuf::from("..")
        .join("outside_worktree")
        .join("host_secret.txt");
    assert!(resolve_confined_worktree_path(&worktree, Some(&secrets), &rel_existing_escape).is_err());

    // Extended secret patterns (.env, .env.local, id_rsa, id_ecdsa, .npmrc, .git-credentials, credentials.json, .pfx, .p12, .pem)
    for sec_name in [
        ".env",
        ".env.production",
        "id_rsa",
        "id_ecdsa",
        ".npmrc",
        ".git-credentials",
        "credentials.json",
        "cert.pfx",
        "bundle.p12",
        "leaked.pem",
    ] {
        let p = worktree.join(sec_name);
        std::fs::write(&p, b"SECRET").unwrap();
        let err = resolve_confined_worktree_path(&worktree, Some(&secrets), &p)
            .expect_err("secret filename MUST be blocked");
        assert!(err.contains("secret_component_blocked"), "unexpected err for {}: {}", sec_name, err);
    }

    #[cfg(windows)]
    {
        // NTFS directory junction escape inside worktree pointing outside is blocked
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

        // P6 & P7: Handle-based read & write reject NTFS hardlink to outside secret WITHOUT truncating outside target!
        let hardlink_inside = worktree.join("hardlinked_secret.txt");
        let hl = Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/H",
                &hardlink_inside.display().to_string(),
                &outside.join("host_secret.txt").display().to_string(),
            ])
            .output()
            .unwrap();
        assert!(hl.status.success(), "mklink /H failed");
        let hl_read_err = open_confined_readonly_file(&worktree, Some(&secrets), &hardlink_inside)
            .expect_err("hardlink with nNumberOfLinks > 1 MUST be rejected by open_confined_readonly_file");
        assert!(hl_read_err.contains("hardlink_escape_blocked"), "got {}", hl_read_err);

        let hl_write_err = open_confined_write_file(&worktree, Some(&secrets), &hardlink_inside, false)
            .expect_err("hardlink overwrite MUST be rejected BEFORE truncation");
        assert!(hl_write_err.contains("hardlink_escape_blocked"), "got {}", hl_write_err);
        assert_eq!(
            std::fs::read_to_string(outside.join("host_secret.txt")).unwrap(),
            "OUTSIDE",
            "outside hardlink target MUST remain untouched!"
        );

        // P8: Dangling file symlink pointing outside is blocked if OS permits creating symlink in test
        let dangling_link = worktree.join("dangling_out.txt");
        let dangling_target = outside.join("dangling_created.txt");
        if std::os::windows::fs::symlink_file(&dangling_target, &dangling_link).is_ok() {
            let sym_err = open_confined_write_file(&worktree, Some(&secrets), &dangling_link, false)
                .expect_err("dangling symlink write MUST be blocked");
            assert!(
                sym_err.contains("reparse_point_blocked") || sym_err.contains("path_escape_blocked"),
                "unexpected err: {}",
                sym_err
            );
            assert!(
                !dangling_target.exists(),
                "outside dangling symlink target MUST NOT be created"
            );
        }

        // P10: Write through junction subdirectory MUST fail and never create outside file
        let p10_err = open_confined_write_file(
            &worktree,
            Some(&secrets),
            &PathBuf::from("escape_link").join("p10_escape.txt"),
            false,
        )
        .expect_err("write through junction parent MUST be blocked");
        assert!(
            p10_err.contains("path_escape_blocked") || p10_err.contains("reparse_point_blocked"),
            "unexpected p10 err: {}",
            p10_err
        );
        assert!(
            !outside.join("p10_escape.txt").exists(),
            "outside P10 file MUST NOT be created"
        );

        // Normal unlinked file succeeds via open_confined_readonly_file and open_confined_write_file
        let (_f, canon) =
            open_confined_readonly_file(&worktree, Some(&secrets), &PathBuf::from("allowed.txt"))
                .expect("normal inside file opens via handle validator");
        assert!(canon.ends_with("allowed.txt"));

        let sub_dir = worktree.join("sub_ok");
        std::fs::create_dir_all(&sub_dir).unwrap();
        {
            let (mut wf, _) = open_confined_write_file(
                &worktree,
                Some(&secrets),
                &PathBuf::from("sub_ok").join("safe.txt"),
                true,
            )
            .expect("create_new inside worktree succeeds");
            wf.write_all(b"INITIAL_LONGER_TEXT").unwrap();
        }
        {
            let (mut wf2, _) = open_confined_write_file(
                &worktree,
                Some(&secrets),
                &PathBuf::from("sub_ok").join("safe.txt"),
                false,
            )
            .expect("overwrite inside worktree succeeds with post-check truncation");
            wf2.write_all(b"OK").unwrap();
        }
        assert_eq!(std::fs::read_to_string(sub_dir.join("safe.txt")).unwrap(), "OK");
    }

    let _ = std::fs::remove_dir_all(&base);
}

#[cfg(windows)]
#[test]
fn windows_suspended_job_spawn_terminates_parent_and_grandchild_zero_orphans() {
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
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-Command", &ps_cmd]);
    let mut parent = job
        .spawn_suspended_in_job(&mut cmd)
        .expect("spawn_suspended_in_job binds before any thread executes");
    let parent_pid = parent.id();

    let start = std::time::Instant::now();
    while !pid_file.exists() {
        assert!(start.elapsed() < std::time::Duration::from_secs(10), "timed out waiting for grandchild pid");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let grandchild_pid: u32 = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();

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
fn server_issued_approval_actor_binding_delegation_ceiling_and_custom_gate() {
    let base = std::env::current_dir().unwrap();
    let mut reg = ApprovalRegistry::new();
    let approval_id = reg.issue_approval(
        "worker-alpha",
        "git push origin feat/x",
        &base,
        "abc1234",
        10_000,
    );

    // Forged/unknown ID fails
    assert!(reg
        .consume_exact(
            "apr-forged",
            "worker-alpha",
            "git push origin feat/x",
            &base,
            "abc1234",
            5_000,
        )
        .unwrap_err()
        .contains("approval_unknown_or_forged"));

    // Cross-actor theft/delegation swap fails
    assert!(reg
        .consume_exact(
            &approval_id,
            "worker-beta",
            "git push origin feat/x",
            &base,
            "abc1234",
            5_000,
        )
        .unwrap_err()
        .contains("approval_actor_mismatch"));

    // Revision tamper, command tamper, expired fail
    assert!(reg
        .consume_exact(&approval_id, "worker-alpha", "git push origin feat/x", &base, "OTHER_SHA", 5_000)
        .is_err());
    assert!(reg
        .consume_exact(&approval_id, "worker-alpha", "git push --force origin main", &base, "abc1234", 5_000)
        .is_err());
    assert!(reg
        .consume_exact(&approval_id, "worker-alpha", "git push origin feat/x", &base, "abc1234", 10_001)
        .is_err());

    // Exact authorized consumption succeeds once
    assert!(reg
        .consume_exact(&approval_id, "worker-alpha", "git push origin feat/x", &base, "abc1234", 5_000)
        .is_ok());
    // Replay fails
    assert!(reg
        .consume_exact(&approval_id, "worker-alpha", "git push origin feat/x", &base, "abc1234", 5_000)
        .unwrap_err()
        .contains("approval_replay_rejected"));

    // Unattended Autonomous & Custom denied below L2
    assert!(matches!(
        evaluate_unattended_execution(PermissionProfile::Autonomous, EnforcementLevel::L1ProcessTreeAndPathAcl),
        UnattendedDecision::DenyUnattended(_)
    ));
    assert!(matches!(
        evaluate_unattended_execution(PermissionProfile::Custom, EnforcementLevel::L1ProcessTreeAndPathAcl),
        UnattendedDecision::DenyUnattended(_)
    ));
    assert_eq!(
        evaluate_unattended_execution(PermissionProfile::Custom, EnforcementLevel::L2OsSandbox),
        UnattendedDecision::Allow
    );

    // Delegation ceiling prevents subagent escalation beyond parent
    assert!(matches!(
        evaluate_delegated_execution(
            PermissionProfile::Balanced,
            PermissionProfile::Autonomous,
            EnforcementLevel::L3ContainerVm,
            false
        ),
        UnattendedDecision::DenyUnattended(_)
    ));
    assert!(matches!(
        evaluate_delegated_execution(
            PermissionProfile::ReadOnly,
            PermissionProfile::Custom,
            EnforcementLevel::L3ContainerVm,
            false
        ),
        UnattendedDecision::DenyUnattended(_)
    ));
    assert_eq!(
        evaluate_delegated_execution(
            PermissionProfile::Balanced,
            PermissionProfile::ReadOnly,
            EnforcementLevel::L1ProcessTreeAndPathAcl,
            true
        ),
        UnattendedDecision::Allow
    );
}
