use sp01_independent_runtime::{
    inspect_lock, query_process_start_time_100ns, write_lock_atomic, EventLog, ExclusiveLockError,
    ExclusiveRuntimeLock, LockStatus, RuntimeLockRecord,
};
use std::path::PathBuf;

fn temp_lock_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("skiff_sp01_unit");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

#[test]
fn detects_live_self_and_pid_reuse_mismatch() {
    let pid = std::process::id();
    let real_start = query_process_start_time_100ns(pid)
        .expect("query self")
        .expect("self exists");

    let lock_path = temp_lock_path("pid_reuse_test.lock.json");
    let _ = std::fs::remove_file(&lock_path);

    let live_record = RuntimeLockRecord {
        pid,
        process_start_time_100ns: real_start,
        runtime_instance_id: "01900000-0000-7000-8000-000000000001".to_string(),
        ipc_addr: "127.0.0.1:45000".to_string(),
        auth_token: "test-token".to_string(),
        started_at_epoch_ms: 1,
    };
    write_lock_atomic(&lock_path, &live_record).unwrap();
    assert_eq!(inspect_lock(&lock_path).unwrap(), LockStatus::LiveMatch(live_record.clone()));

    let forged = RuntimeLockRecord {
        process_start_time_100ns: real_start.saturating_sub(999_999),
        ..live_record
    };
    write_lock_atomic(&lock_path, &forged).unwrap();
    match inspect_lock(&lock_path).unwrap() {
        LockStatus::StalePidReused {
            observed_start_time,
            ..
        } => {
            assert_eq!(observed_start_time, real_start);
        }
        other => panic!("expected StalePidReused, got {:?}", other),
    }
    let _ = std::fs::remove_file(&lock_path);
}

#[test]
fn detects_dead_pid() {
    let lock_path = temp_lock_path("dead_pid_test.lock.json");
    let _ = std::fs::remove_file(&lock_path);

    let dead = RuntimeLockRecord {
        pid: 4_294_967_290,
        process_start_time_100ns: 12345,
        runtime_instance_id: "01900000-0000-7000-8000-000000000002".to_string(),
        ipc_addr: "127.0.0.1:45001".to_string(),
        auth_token: "test-token".to_string(),
        started_at_epoch_ms: 1,
    };
    write_lock_atomic(&lock_path, &dead).unwrap();
    assert_eq!(inspect_lock(&lock_path).unwrap(), LockStatus::StaleDeadPid(dead));
    let _ = std::fs::remove_file(&lock_path);
}

#[test]
fn exclusive_lock_prevents_concurrent_owners() {
    let lock_path = temp_lock_path("exclusive_race_test.lock.json");
    let lock1 = ExclusiveRuntimeLock::try_acquire(&lock_path).expect("first lock succeeds");
    match ExclusiveRuntimeLock::try_acquire(&lock_path) {
        Err(ExclusiveLockError::AlreadyLocked) => {}
        Ok(_) => panic!("second concurrent lock must fail"),
        Err(ExclusiveLockError::Io(e)) => panic!("unexpected io error: {}", e),
    }
    drop(lock1);
    let _lock2 = ExclusiveRuntimeLock::try_acquire(&lock_path).expect("lock succeeds after drop");
}

#[cfg(windows)]
#[test]
fn lock_file_has_user_only_dacl() {
    use sp01_independent_runtime::read_file_sddl;

    let lock_path = temp_lock_path("acl_test.lock.json");
    let _ = std::fs::remove_file(&lock_path);
    let rec = RuntimeLockRecord {
        pid: std::process::id(),
        process_start_time_100ns: 1,
        runtime_instance_id: "01900000-0000-7000-8000-000000000003".to_string(),
        ipc_addr: "127.0.0.1:45002".to_string(),
        auth_token: "secret-bearer-token".to_string(),
        started_at_epoch_ms: 1,
    };
    write_lock_atomic(&lock_path, &rec).unwrap();
    let sddl = read_file_sddl(&lock_path).expect("read SDDL");
    assert!(sddl.starts_with("D:P"), "DACL must be protected (no inherited ACEs), got {}", sddl);
    // Count ACEs '(A;' - should be exactly 1 ACE for the current user SID, no Everyone (WD) or Users (BU)
    let ace_count = sddl.matches("(A;").count();
    assert_eq!(ace_count, 1, "Expected exactly 1 allow ACE, got {}: {}", ace_count, sddl);
    assert!(!sddl.contains(";;;WD)"), "Must not grant Everyone: {}", sddl);
    assert!(!sddl.contains(";;;BU)"), "Must not grant Builtin Users: {}", sddl);
    let _ = std::fs::remove_file(&lock_path);
}

#[test]
fn event_log_remains_strictly_monotonic_past_capacity_and_flags_truncation() {
    let mut log = EventLog::new(10_000);
    let mut prev_seq = 0;
    for i in 1..=11_000u64 {
        let ev = log.push("iid-1", "tick", i, format!("m{}", i));
        assert_eq!(ev.seq, i);
        assert!(ev.seq > prev_seq, "sequence regressed at {}", i);
        prev_seq = ev.seq;
    }

    assert_eq!(log.latest_seq(), 11_000);
    assert!(log.earliest_retained_seq() > 1, "oldest events should be evicted");
    assert_eq!(log.retained_len(), 10_000);

    // Stale cursor (before earliest retained) must flag truncated = true
    let stale_page = log.query_after(5, 100);
    assert!(stale_page.truncated, "stale cursor must report truncated=true");
    assert!(stale_page.has_more);
    assert_eq!(stale_page.events.len(), 100);

    // Fresh cursor near tail must have truncated = false and deliver latest event
    let tail_page = log.query_after(10_995, 100);
    assert!(!tail_page.truncated);
    assert!(!tail_page.has_more);
    assert_eq!(tail_page.events.len(), 5);
    assert_eq!(tail_page.events.last().unwrap().seq, 11_000);
}

#[test]
fn debug_output_redacts_auth_token() {
    let rec = RuntimeLockRecord {
        pid: 1234,
        process_start_time_100ns: 999,
        runtime_instance_id: "01900000-0000-7000-8000-000000000099".to_string(),
        ipc_addr: "127.0.0.1:45099".to_string(),
        auth_token: "super-secret-bearer-token-do-not-print".to_string(),
        started_at_epoch_ms: 42,
    };
    let rec_dbg = format!("{:?}", rec);
    let status_dbg = format!("{:?}", LockStatus::LiveMatch(rec.clone()));
    assert!(!rec_dbg.contains(&rec.auth_token), "Debug must redact auth_token: {}", rec_dbg);
    assert!(!status_dbg.contains(&rec.auth_token), "LockStatus Debug must redact auth_token");
    assert!(rec_dbg.contains("<REDACTED>"));
    assert!(status_dbg.contains("<REDACTED>"));
}

#[test]
fn write_file_with_user_only_dacl_rejects_preexisting_file() {
    use sp01_independent_runtime::write_file_with_user_only_dacl;

    let path = temp_lock_path("preexisting_secret_reject.tmp");
    let _ = std::fs::remove_file(&path);
    std::fs::write(&path, b"PREEXISTING_CONTENT").unwrap();

    let err = write_file_with_user_only_dacl(&path, b"NEW_SECRET_BYTES")
        .expect_err("CREATE_NEW must reject pre-existing file rather than inheriting old ACL");
    assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(std::fs::read(&path).unwrap(), b"PREEXISTING_CONTENT");
    let _ = std::fs::remove_file(&path);
}

#[cfg(windows)]
#[test]
fn detached_launcher_closes_caller_stdout_pipe_while_daemon_runs() {
    use std::process::{Command, Stdio};

    let lock_path = temp_lock_path("detached_pipe_eof_test.lock.json");
    let _ = std::fs::remove_file(&lock_path);
    let _ = std::fs::remove_file(format!("{}.exclusivelock", lock_path.display()));

    let runtime_bin = env!("CARGO_BIN_EXE_runtime");
    let client_bin = env!("CARGO_BIN_EXE_client");

    let output = Command::new(runtime_bin)
        .args([
            "--detached",
            "--lock-file",
            &lock_path.display().to_string(),
            "--worker-interval-ms",
            "200",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("spawn detached runtime with piped stdio");

    // wait_with_output() blocks until BOTH stdout and stderr pipe EOF; reaching here proves daemon did NOT inherit caller pipes.
    assert!(
        output.status.success(),
        "detached launcher failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout_str = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout_str.contains("\"event\":\"STARTED_DETACHED\""),
        "expected STARTED_DETACHED JSON, got {}",
        stdout_str
    );

    // Daemon must still be alive; clean shutdown via client verifies independent survival & cleans up cleanly.
    let client_status = Command::new(client_bin)
        .args(["--lock-file", &lock_path.display().to_string(), "--shutdown"])
        .status()
        .expect("shutdown detached runtime");
    assert!(client_status.success(), "client --shutdown must succeed against surviving daemon");
}

#[cfg(unix)]
#[test]
fn unix_lock_file_has_0600_mode_and_alias_exclusion() {
    use std::os::unix::fs::PermissionsExt;

    let base_dir = std::env::temp_dir().join(format!("skiff_sp01_unix_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base_dir);
    let real_dir = base_dir.join("real");
    std::fs::create_dir_all(&real_dir).unwrap();
    let link_dir = base_dir.join("link");
    std::os::unix::fs::symlink(&real_dir, &link_dir).unwrap();

    let real_lock = real_dir.join("runtime.lock.json");
    let alias_lock = link_dir.join("runtime.lock.json");

    let rec = RuntimeLockRecord {
        pid: std::process::id(),
        process_start_time_100ns: 1,
        runtime_instance_id: "01900000-0000-7000-8000-000000000099".to_string(),
        ipc_addr: "127.0.0.1:45099".to_string(),
        auth_token: "secret-unix-token".to_string(),
        started_at_epoch_ms: 1,
    };
    write_lock_atomic(&real_lock, &rec).unwrap();
    let mode = std::fs::metadata(&real_lock).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "lock file permissions must be 0o600, got {:o}", mode);

    let guard = ExclusiveRuntimeLock::try_acquire(&real_lock).expect("primary exclusive lock");
    let excl_mode = std::fs::metadata(guard.path()).unwrap().permissions().mode() & 0o777;
    assert_eq!(excl_mode, 0o600, "exclusivelock permissions must be 0o600, got {:o}", excl_mode);
    match ExclusiveRuntimeLock::try_acquire(&alias_lock) {
        Err(ExclusiveLockError::AlreadyLocked) => {}
        Ok(_) => panic!("symlink alias lock acquisition must fail while primary lock is held"),
        Err(ExclusiveLockError::Io(e)) => panic!("unexpected io error: {}", e),
    }
    drop(guard);
    let _guard2 = ExclusiveRuntimeLock::try_acquire(&alias_lock).expect("lock succeeds after drop");
    drop(_guard2);

    // CDX-MAC2-001 / CLD-MAC-002: Preexisting 0o644 lock must tighten to 0o600, and symlink leaf at .exclusivelock must fail closed
    let perm_lock = real_dir.join("perm.lock.json");
    let perm_excl = real_dir.join("perm.lock.json.exclusivelock");
    std::fs::write(&perm_excl, b"").unwrap();
    std::fs::set_permissions(&perm_excl, std::fs::Permissions::from_mode(0o644)).unwrap();
    let perm_guard = ExclusiveRuntimeLock::try_acquire(&perm_lock).expect("tightens permissive exclusivelock");
    let tight_mode = std::fs::metadata(&perm_excl).unwrap().permissions().mode() & 0o777;
    assert_eq!(tight_mode, 0o600, "preexisting .exclusivelock must tighten to 0o600, got {:o}", tight_mode);
    drop(perm_guard);

    let sym_lock = real_dir.join("sym.lock.json");
    let sym_excl = real_dir.join("sym.lock.json.exclusivelock");
    let decoy = real_dir.join("decoy.txt");
    std::fs::write(&decoy, b"keep").unwrap();
    std::os::unix::fs::symlink(&decoy, &sym_excl).unwrap();
    assert!(
        matches!(ExclusiveRuntimeLock::try_acquire(&sym_lock), Err(ExclusiveLockError::Io(_))),
        "symlink leaf at .exclusivelock must fail closed via O_NOFOLLOW"
    );

    let _ = std::fs::remove_dir_all(&base_dir);
}
