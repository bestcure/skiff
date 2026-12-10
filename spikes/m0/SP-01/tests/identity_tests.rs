use sp01_independent_runtime::{
    inspect_lock, query_process_start_time_100ns, write_lock_atomic, LockStatus, RuntimeLockRecord,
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

    // Forge start_time mismatch to simulate OS reusing a PID for an unrelated process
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

    // 4_294_967_290 is invalid/non-existent PID on Windows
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
