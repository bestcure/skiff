use rusqlite::params;
use sp13_recovery::{
    acquire_or_recover_lock, create_consistent_backup, current_process_identity,
    fetch_events_since, open_wal_db, query_process_create_time_100ns, reconcile_after_crash_or_reboot,
    restore_from_backup, sha256_hex, verify_artifacts, CursorFetchOutcome, LockAcquireOutcome,
    RecoveryAction, RuntimeLockRecord,
};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

fn temp_case_dir(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join("skiff-sp13").join(name);
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    base
}

fn worker_bin_path() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sp13_worker"))
}

#[test]
fn ui_close_runtime_survival_hard_kill_and_pid_reuse_lock_defense() {
    let dir = temp_case_dir("ui_and_lock");
    let db_path = dir.join("skiff.sqlite");
    let lock_path = dir.join("runtime.lock");
    let bin = worker_bin_path();

    // 1. Spawn independent runtime process
    let mut rt = Command::new(&bin)
        .args([
            db_path.to_str().unwrap(),
            lock_path.to_str().unwrap(),
            "1",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn sp13_worker");

    let mut reader = BufReader::new(rt.stdout.take().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    assert!(line.contains("WORKER_READY"), "expected worker ready, got {line}");

    // 2. Simulate UI client #1 reading heartbeat, then closing while runtime continues updating
    let conn1 = open_wal_db(&db_path).unwrap();
    let tick1: u64 = conn1
        .query_row("SELECT CAST(v AS INTEGER) FROM meta WHERE k='heartbeat_tick'", [], |r| r.get(0))
        .unwrap();
    drop(conn1); // Desktop UI #1 exited cleanly

    std::thread::sleep(Duration::from_millis(260));
    assert!(rt.try_wait().unwrap().is_none(), "runtime must survive UI client close");

    let conn2 = open_wal_db(&db_path).unwrap();
    let tick2: u64 = conn2
        .query_row("SELECT CAST(v AS INTEGER) FROM meta WHERE k='heartbeat_tick'", [], |r| r.get(0))
        .unwrap();
    assert!(tick2 > tick1, "runtime must stay active after UI close ({tick2} > {tick1})");

    // 3. Concurrent second acquirer sees ActiveConflict while runtime is genuinely alive
    let challenger = current_process_identity("host-sp13", 1);
    assert!(matches!(
        acquire_or_recover_lock(&lock_path, &challenger).unwrap(),
        LockAcquireOutcome::ActiveConflict(_)
    ));

    // 4. Hard-kill runtime -> lock recovers stale lock deterministically
    let dead_pid = rt.id();
    rt.kill().unwrap();
    rt.wait().unwrap();
    let out = acquire_or_recover_lock(&lock_path, &challenger).unwrap();
    match out {
        LockAcquireOutcome::RecoveredStale(reason) => {
            assert!(reason.contains(&dead_pid.to_string()));
        }
        other => panic!("expected stale recovery after hard kill, got {:?}", other),
    }

    // 5. PID-reuse / create_time mismatch defense:
    // Spawn an unrelated benign live process (powershell Wait/Sleep or cmd), write its PID with mismatched create_time
    let mut unrelated = Command::new("cmd.exe")
        .args(["/C", "ping -n 4 127.0.0.1 >nul"])
        .spawn()
        .unwrap();
    let unrelated_pid = unrelated.id();
    let real_ct = query_process_create_time_100ns(unrelated_pid).unwrap();
    let recycled_lock = RuntimeLockRecord {
        pid: unrelated_pid,
        create_time_100ns: real_ct.saturating_sub(99_999_999), // mismatched start timestamp
        host_id: "host-sp13".into(),
        boot_epoch: 1,
    };
    std::fs::write(&lock_path, serde_json::to_string(&recycled_lock).unwrap()).unwrap();
    let out_reuse = acquire_or_recover_lock(&lock_path, &challenger).unwrap();
    assert!(
        matches!(out_reuse, LockAcquireOutcome::RecoveredStale(ref s) if s.contains("recycled")),
        "mismatched OS process creation time must NOT cause false ActiveConflict: {:?}",
        out_reuse
    );
    let _ = unrelated.kill();
    let _ = unrelated.wait();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn wal_partial_stream_unknown_external_side_effect_backup_cursor_and_reboot() {
    let dir = temp_case_dir("wal_and_reboot");
    let db_path = dir.join("skiff.sqlite");
    let lock_path = dir.join("runtime.lock");
    let art_dir = dir.join("artifacts");
    std::fs::create_dir_all(&art_dir).unwrap();

    // Seed pre-crash state in SQLite WAL
    let mut conn = open_wal_db(&db_path).unwrap();
    conn.execute(
        "INSERT INTO runs VALUES ('run-1', 'bot-resume-yes', 'running', 'Supported', 1000)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO runs VALUES ('run-2', 'bot-resume-no', 'running', 'Unsupported', 1000)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO message_parts VALUES ('p1', 'run-1', 1, 'Checkpointed chunk 1', 1, 0)",
        [],
    )
    .unwrap();
    // Simulate mid-TX uncommitted write that crashes before commit
    {
        let tx = conn.transaction().unwrap();
        tx.execute("UPDATE runs SET status = 'completed' WHERE run_id = 'run-1'", []).unwrap();
        tx.execute(
            "INSERT INTO message_parts VALUES ('p2-uncommitted', 'run-1', 2, 'Uncommitted', 0, 0)",
            [],
        )
        .unwrap();
        // Drop tx without commit -> WAL rollback
    }

    // Internal idempotent receipt vs in-flight external side effect
    conn.execute(
        "INSERT INTO command_receipts VALUES ('cmd-int-1', 0, 'applied', 0, 1)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO command_receipts VALUES ('cmd-ext-push-1', 1, 'in_flight', 0, 1)",
        [],
    )
    .unwrap();

    // Artifacts (intact + tampered + missing)
    let ok_bytes = b"verified-artifact-bytes";
    let bad_bytes = b"original-bytes";
    std::fs::write(art_dir.join("ok.bin"), ok_bytes).unwrap();
    std::fs::write(art_dir.join("bad.bin"), bad_bytes).unwrap();
    conn.execute(
        "INSERT INTO artifacts VALUES ('art-ok', ?1, 'ok.bin')",
        [sha256_hex(ok_bytes)],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO artifacts VALUES ('art-bad', ?1, 'bad.bin')",
        [sha256_hex(bad_bytes)],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO artifacts VALUES ('art-miss', ?1, 'missing.bin')",
        [sha256_hex(b"never")],
    )
    .unwrap();
    std::fs::write(art_dir.join("bad.bin"), b"TAMPERED-bytes").unwrap();

    // Events 1..50 with retained_floor_seq = 41 -> stale cursor 10 triggers SnapshotRequired
    for seq in 41..=50i64 {
        conn.execute(
            "INSERT INTO events VALUES (?1, ?2)",
            params![seq, format!("{{\"seq\":{seq}}}")],
        )
        .unwrap();
    }
    conn.execute(
        "INSERT OR REPLACE INTO meta VALUES ('retained_floor_seq', '41')",
        [],
    )
    .unwrap();

    // Worktree + Missed Routine + UI Layout
    let wt_path = dir.join("wt-1");
    std::fs::create_dir_all(&wt_path).unwrap();
    conn.execute(
        "INSERT INTO worktrees VALUES ('wt-1', ?1, 'sess-1', 'active')",
        [wt_path.to_str().unwrap()],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO routines VALUES ('rout-daily', 5000, 1, 0, 'scheduled')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO ui_layouts VALUES ('main-layout', '{\"panes\":2}')",
        [],
    )
    .unwrap();

    // Create consistent SQLite backup BEFORE tampering restore test
    let backup_path = dir.join("backup.sqlite");
    let backup_sha = create_consistent_backup(&db_path, &backup_path).unwrap();

    // Simulate OS Reboot: boot_epoch changes 1 -> 2 even if old PID exists in lock
    let old_lock = RuntimeLockRecord {
        pid: std::process::id(), // Deliberately set to live PID to prove boot_epoch change wins cleanly
        create_time_100ns: 1,
        host_id: "host-sp13".into(),
        boot_epoch: 1,
    };
    std::fs::write(&lock_path, serde_json::to_string(&old_lock).unwrap()).unwrap();
    let new_holder = current_process_identity("host-sp13", 2);
    let lock_res = acquire_or_recover_lock(&lock_path, &new_holder).unwrap();
    assert!(matches!(
        lock_res,
        LockAcquireOutcome::RecoveredStale(ref s) if s.contains("boot_epoch")
    ));

    // Reopen & reconcile WAL after crash + OS reboot at t = 9000ms
    let (actions, missed_routines) = reconcile_after_crash_or_reboot(&mut conn, 2, 9000).unwrap();

    // Uncommitted 'p2-uncommitted' must not exist; run-1 & run-2 must be 'interrupted' (NOT completed)
    let p2_cnt: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM message_parts WHERE part_id='p2-uncommitted'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(p2_cnt, 0);
    let r1_status: String = conn
        .query_row("SELECT status FROM runs WHERE run_id='run-1'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(r1_status, "interrupted");
    let p1_interrupted: i64 = conn
        .query_row(
            "SELECT interrupted FROM message_parts WHERE part_id='p1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(p1_interrupted, 1);

    // Unknown external side effect policy: auto_retry_eligible == 0, side_effect_count still 1
    let (ext_status, auto_retry, eff_cnt): (String, i64, i64) = conn
        .query_row(
            "SELECT status, auto_retry_eligible, side_effect_count FROM command_receipts WHERE command_id='cmd-ext-push-1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(ext_status, "UnknownOutcome");
    assert_eq!(auto_retry, 0);
    assert_eq!(eff_cnt, 1);

    // Distinct recovery taxonomy assertions
    assert!(actions.contains(&RecoveryAction::CliResume {
        bot_id: "bot-resume-yes".into()
    }));
    assert!(actions.contains(&RecoveryAction::ContextReconstruction {
        bot_id: "bot-resume-no".into(),
        reason: "cli_resume_capability=Unsupported".into()
    }));
    assert!(actions.contains(&RecoveryAction::UiStateRestore {
        layout_id: "main-layout".into()
    }));
    assert_eq!(missed_routines, 1);
    let r_status: String = conn
        .query_row(
            "SELECT status FROM routines WHERE routine_id='rout-daily'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(r_status, "Missed");

    // Artifact integrity check detects Valid, CorruptArtifact, MissingArtifact
    let art_res = verify_artifacts(&conn, &art_dir).unwrap();
    assert!(art_res.contains(&("art-ok".into(), "Valid".into())));
    assert!(art_res.contains(&("art-bad".into(), "CorruptArtifact".into())));
    assert!(art_res.contains(&("art-miss".into(), "MissingArtifact".into())));

    // Event cursor expiration -> SnapshotRequired fallback
    match fetch_events_since(&conn, 10).unwrap() {
        CursorFetchOutcome::SnapshotRequired {
            requested_cursor: 10,
            retained_floor_seq: 41,
            watermark_seq: 50,
            message_count: 1,
        } => {}
        other => panic!("expected SnapshotRequired, got {:?}", other),
    }
    match fetch_events_since(&conn, 48).unwrap() {
        CursorFetchOutcome::Events(evs) => assert_eq!(evs.len(), 2),
        other => panic!("expected replay 2 events, got {:?}", other),
    }

    // Corrupt backup fails pre-open SHA-256 verification; valid backup disables routines on restore
    let restored_db = dir.join("restored.sqlite");
    assert!(restore_from_backup(&backup_path, &"0".repeat(64), &restored_db).is_err());
    restore_from_backup(&backup_path, &backup_sha, &restored_db).unwrap();
    let rconn = open_wal_db(&restored_db).unwrap();
    let (enabled, req_conf): (i64, i64) = rconn
        .query_row(
            "SELECT enabled, requires_user_confirmation FROM routines WHERE routine_id='rout-daily'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(enabled, 0);
    assert_eq!(req_conf, 1);
    drop(rconn);
    drop(conn);

    println!(
        "SP13_SUMMARY_JSON={}",
        serde_json::json!({
            "wal_rollback_interrupted_partial_ok": true,
            "pid_creation_time_lock_reuse_blocked": true,
            "unknown_external_side_effect_no_auto_retry": true,
            "artifact_hash_corruption_and_missing_detected": true,
            "backup_preopen_sha_verified_routines_disabled": true,
            "cursor_expired_snapshot_required_verified": true,
            "missed_routines_count": missed_routines,
            "reboot_distinct_taxonomy_verified": true
        })
    );

    let _ = std::fs::remove_dir_all(&dir);
}
