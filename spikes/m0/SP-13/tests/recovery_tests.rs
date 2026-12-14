use rusqlite::params;
use sp13_recovery::{
    acquire_or_recover_lock, create_consistent_backup, current_process_identity,
    fetch_events_since, open_wal_db, query_process_state, reconcile_after_crash_or_reboot,
    restore_from_backup, sha256_hex, verify_artifacts, CursorFetchOutcome, LockAcquireOutcome,
    ProcessCheck, RecoveryAction, RuntimeLockRecord,
};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

fn temp_case_dir(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("skiff-sp13-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    base
}

fn worker_bin_path() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sp13_worker"))
}

#[test]
fn multi_process_ui_close_exclusive_lock_contention_and_pid_reuse_defense() {
    let dir = temp_case_dir("ui_and_lock");
    let db_path = dir.join("skiff.sqlite");
    let lock_path = dir.join("runtime.lock");
    let bin = worker_bin_path();

    // 1. Spawn 6 simultaneous worker processes racing on the SAME exclusive OS runtime lock (CDX-W3-006)
    let mut racers = Vec::new();
    for _ in 0..6 {
        let child = Command::new(&bin)
            .args([db_path.to_str().unwrap(), lock_path.to_str().unwrap(), "1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn racer");
        racers.push(child);
    }

    // Give racers time to compete cleanly, then count winners vs LOCK_CONFLICT losers
    std::thread::sleep(Duration::from_millis(350));
    let mut winner_idx = None;
    let mut losers = 0usize;
    for (idx, child) in racers.iter_mut().enumerate() {
        match child.try_wait().unwrap() {
            None => {
                assert!(winner_idx.is_none(), "ONLY ONE runtime process may hold exclusive lock!");
                winner_idx = Some(idx);
            }
            Some(status) => {
                assert_eq!(status.code(), Some(3), "contender must exit with LOCK_CONFLICT (3)");
                losers += 1;
            }
        }
    }
    let winner_idx = winner_idx.expect("exactly 1 winner must hold exclusive lock");
    assert_eq!(losers, 5, "all 5 competing processes must lose exclusive lock race");
    let mut rt = racers.swap_remove(winner_idx);
    let mut reader = BufReader::new(rt.stdout.take().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    assert!(line.contains("WORKER_READY"), "expected winner ready, got {line}");

    // 2. Real separate UI client OS process reads tick, exits cleanly (exit=0), while runtime stays alive (CDX-W3-008)
    let ui_out = Command::new(&bin)
        .args(["--ui-client", db_path.to_str().unwrap()])
        .output()
        .expect("run separate ui client process");
    assert!(ui_out.status.success());
    let ui_stdout = String::from_utf8_lossy(&ui_out.stdout);
    let tick1: u64 = ui_stdout
        .trim()
        .strip_prefix("UI_READ_TICK=")
        .unwrap()
        .parse()
        .unwrap();
    assert!(tick1 >= 1);

    std::thread::sleep(Duration::from_millis(260));
    assert!(rt.try_wait().unwrap().is_none(), "runtime MUST survive separate UI process exit");

    let ui_out2 = Command::new(&bin)
        .args(["--ui-client", db_path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(ui_out2.status.success());
    let tick2: u64 = String::from_utf8_lossy(&ui_out2.stdout)
        .trim()
        .strip_prefix("UI_READ_TICK=")
        .unwrap()
        .parse()
        .unwrap();
    assert!(tick2 > tick1, "runtime must advance state while UI is closed ({tick2} > {tick1})");

    // 3. In-process challenger hits kernel-enforced ActiveConflict while runtime lives
    let challenger = current_process_identity("host-sp13", 1);
    assert!(matches!(
        acquire_or_recover_lock(&lock_path, &challenger).unwrap(),
        LockAcquireOutcome::ActiveConflict(_)
    ));

    // 4. Hard-kill runtime -> kernel releases exclusive handle -> next acquirer recovers stale lock cleanly
    let dead_pid = rt.id();
    rt.kill().unwrap();
    rt.wait().unwrap();
    let out = acquire_or_recover_lock(&lock_path, &challenger).unwrap();
    let guard_a = match out {
        LockAcquireOutcome::RecoveredStale(reason, g) => {
            assert!(reason.contains(&dead_pid.to_string()));
            g
        }
        other => panic!("expected stale recovery after hard kill, got {:?}", other),
    };
    drop(guard_a);

    // 5. PID-reuse defense: write unrelated live PID with mismatched creation timestamp
    let mut unrelated = Command::new("cmd.exe")
        .args(["/C", "ping -n 4 127.0.0.1 >nul"])
        .spawn()
        .unwrap();
    let unrelated_pid = unrelated.id();
    let real_ct = match query_process_state(unrelated_pid) {
        ProcessCheck::Alive(t) => t,
        other => panic!("expected alive unrelated process, got {:?}", other),
    };
    let recycled_lock = RuntimeLockRecord {
        pid: unrelated_pid,
        create_time_100ns: real_ct.saturating_sub(99_999_999),
        host_id: "host-sp13".into(),
        boot_epoch: 1,
    };
    std::fs::write(&lock_path, serde_json::to_string(&recycled_lock).unwrap()).unwrap();
    let out_reuse = acquire_or_recover_lock(&lock_path, &challenger).unwrap();
    assert!(
        matches!(out_reuse, LockAcquireOutcome::RecoveredStale(ref s, _) if s.contains("recycled")),
        "mismatched OS creation time must recover as recycled PID"
    );
    drop(out_reuse);

    let _ = unrelated.kill();
    let _ = unrelated.wait();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn real_crash_mid_tx_wal_rollback_single_read_restore_and_reboot() {
    let dir = temp_case_dir("wal_and_reboot");
    let db_path = dir.join("skiff.sqlite");
    let lock_path = dir.join("runtime.lock");
    let art_dir = dir.join("artifacts");
    std::fs::create_dir_all(&art_dir).unwrap();

    // Seed pre-crash state in SQLite WAL (note auto_retry_eligible intentionally seeded = 1 to verify transition -> 0)
    {
        let conn = open_wal_db(&db_path).unwrap();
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
        conn.execute(
            "INSERT INTO command_receipts VALUES ('cmd-int-1', 0, 'applied', 0, 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO command_receipts VALUES ('cmd-ext-push-1', 1, 'in_flight', 1, 1)",
            [],
        )
        .unwrap();

        let ok_bytes = b"verified-artifact-bytes";
        let bad_bytes = b"original-bytes";
        std::fs::write(art_dir.join("ok.bin"), ok_bytes).unwrap();
        std::fs::write(art_dir.join("bad.bin"), bad_bytes).unwrap();
        conn.execute("INSERT INTO artifacts VALUES ('art-ok', ?1, 'ok.bin')", [sha256_hex(ok_bytes)])
            .unwrap();
        conn.execute("INSERT INTO artifacts VALUES ('art-bad', ?1, 'bad.bin')", [sha256_hex(bad_bytes)])
            .unwrap();
        conn.execute("INSERT INTO artifacts VALUES ('art-miss', ?1, 'missing.bin')", [sha256_hex(b"never")])
            .unwrap();
        std::fs::write(art_dir.join("bad.bin"), b"TAMPERED-bytes").unwrap();

        for seq in 41..=50i64 {
            conn.execute("INSERT INTO events VALUES (?1, ?2)", params![seq, format!("{{\"seq\":{seq}}}")])
                .unwrap();
        }
        conn.execute("INSERT OR REPLACE INTO meta VALUES ('retained_floor_seq', '41')", [])
            .unwrap();

        let wt_path = dir.join("wt-1");
        std::fs::create_dir_all(&wt_path).unwrap();
        conn.execute(
            "INSERT INTO worktrees VALUES ('wt-1', ?1, 'sess-1', 'active')",
            [wt_path.to_str().unwrap()],
        )
        .unwrap();
        conn.execute("INSERT INTO routines VALUES ('rout-daily', 5000, 1, 0, 'scheduled')", [])
            .unwrap();
        conn.execute("INSERT INTO ui_layouts VALUES ('main-layout', '{\"panes\":2}')", [])
            .unwrap();
    }

    // Create consistent backup BEFORE mid-TX crash
    let backup_path = dir.join("backup.sqlite");
    let backup_sha = create_consistent_backup(&db_path, &backup_path).unwrap();

    // Real separate worker process opens BEGIN IMMEDIATE, writes uncommitted part 2, then gets HARD-KILLED (CDX-W3-008)
    let mut tx_worker = Command::new(worker_bin_path())
        .args(["--crash-mid-tx", db_path.to_str().unwrap()])
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn crash-mid-tx worker");
    let mut tx_reader = BufReader::new(tx_worker.stdout.take().unwrap());
    let mut tx_line = String::new();
    tx_reader.read_line(&mut tx_line).unwrap();
    assert!(tx_line.contains("TX_UNCOMMITTED_READY"), "expected worker holding tx, got {tx_line}");
    tx_worker.kill().unwrap();
    tx_worker.wait().unwrap();

    // Simulate OS Reboot: boot_epoch changes 1 -> 2 invalidates old lock without assuming live processes survive
    let old_lock = RuntimeLockRecord {
        pid: std::process::id(),
        create_time_100ns: 1,
        host_id: "host-sp13".into(),
        boot_epoch: 1,
    };
    std::fs::write(&lock_path, serde_json::to_string(&old_lock).unwrap()).unwrap();
    let new_holder = current_process_identity("host-sp13", 2);
    let lock_res = acquire_or_recover_lock(&lock_path, &new_holder).unwrap();
    assert!(matches!(lock_res, LockAcquireOutcome::RecoveredStale(ref s, _) if s.contains("boot_epoch")));
    drop(lock_res);

    // Reopen SQLite WAL from fresh connection and run reconciliation
    let mut conn = open_wal_db(&db_path).unwrap();
    let (actions, missed_routines) = reconcile_after_crash_or_reboot(&mut conn, 2, 9000).unwrap();

    // WAL rolled back p2-uncommitted from killed worker; run-1 -> 'interrupted' (not 'completed')
    let p2_cnt: usize = conn
        .query_row("SELECT COUNT(*) FROM message_parts WHERE part_id='p2-uncommitted'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(p2_cnt, 0);
    let r1_status: String = conn
        .query_row("SELECT status FROM runs WHERE run_id='run-1'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(r1_status, "interrupted");
    let p1_interrupted: i64 = conn
        .query_row("SELECT interrupted FROM message_parts WHERE part_id='p1'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(p1_interrupted, 1);

    // UnknownOutcome transition explicitly reset auto_retry_eligible from seeded 1 -> 0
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

    assert!(actions.contains(&RecoveryAction::CliResume { bot_id: "bot-resume-yes".into() }));
    assert!(actions.contains(&RecoveryAction::ContextReconstruction {
        bot_id: "bot-resume-no".into(),
        reason: "cli_resume_capability=Unsupported".into()
    }));
    assert!(actions.contains(&RecoveryAction::UiStateRestore { layout_id: "main-layout".into() }));
    assert_eq!(missed_routines, 1);

    let art_res = verify_artifacts(&conn, &art_dir).unwrap();
    assert!(art_res.contains(&("art-ok".into(), "Valid".into())));
    assert!(art_res.contains(&("art-bad".into(), "CorruptArtifact".into())));
    assert!(art_res.contains(&("art-miss".into(), "MissingArtifact".into())));

    match fetch_events_since(&conn, 10).unwrap() {
        CursorFetchOutcome::SnapshotRequired {
            requested_cursor: 10,
            retained_floor_seq: 41,
            watermark_seq: 50,
            message_count: 1,
        } => {}
        other => panic!("expected SnapshotRequired, got {:?}", other),
    }

    // Single-read verified atomic staging restore (CDX-W3-007 + CDX-W3R2-002):
    // 1. Failing hash check on an absent target never publishes target_db
    let restored_db = dir.join("restored.sqlite");
    assert!(restore_from_backup(&backup_path, &"0".repeat(64), &restored_db).is_err());
    assert!(!restored_db.exists(), "failed hash check must never publish target DB");

    // 2. Restore over an EXISTING database containing sentinel data -> MoveFileExW replaces atomically
    {
        let existing = open_wal_db(&restored_db).unwrap();
        existing
            .execute("INSERT OR REPLACE INTO meta (k, v) VALUES ('sentinel', 'prior-db-intact')", [])
            .unwrap();
    }
    // Failed restore over EXISTING target_db MUST keep existing DB 100% intact
    assert!(restore_from_backup(&backup_path, &"f".repeat(64), &restored_db).is_err());
    {
        let still_existing = open_wal_db(&restored_db).unwrap();
        let val: String = still_existing
            .query_row("SELECT v FROM meta WHERE k='sentinel'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(val, "prior-db-intact");
    }

    // Valid restore atomically replaces existing DB with backup state & disables routines
    restore_from_backup(&backup_path, &backup_sha, &restored_db).unwrap();
    let rconn = open_wal_db(&restored_db).unwrap();
    let sentinel_gone: usize = rconn
        .query_row("SELECT COUNT(*) FROM meta WHERE k='sentinel'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(sentinel_gone, 0, "atomic MoveFileExW must replace prior database contents");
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
            "exclusive_kernel_lock_contention_winners": 1,
            "separate_ui_exit_runtime_survived": true,
            "real_kill_mid_tx_wal_rollback_ok": true,
            "atomic_movefileexw_existing_db_replace_ok": true,
            "unknown_external_side_effect_retry_reset_1_to_0": true,
            "missed_routines_count": missed_routines
        })
    );

    let _ = std::fs::remove_dir_all(&dir);
}
