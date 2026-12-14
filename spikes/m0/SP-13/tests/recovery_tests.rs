use rusqlite::params;
use sp13_recovery::{
    acquire_or_recover_lock, create_consistent_backup, current_process_identity,
    fetch_events_since, has_valid_hot_journal_header, open_wal_db, query_process_state,
    reconcile_after_crash_or_reboot, restore_from_backup, restore_from_backup_with_options,
    sha256_hex, verify_artifacts, CursorFetchOutcome, LockAcquireOutcome, ProcessCheck,
    RecoveryAction, RestoreHook, RestoreOptions, RuntimeLockRecord,
};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(name: &str) -> Self {
        let base = std::env::temp_dir().join(format!("skiff-sp13-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        Self(base)
    }

    fn path(&self) -> &PathBuf {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        for _ in 0..10 {
            if std::fs::remove_dir_all(&self.0).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn worker_bin_path() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sp13_worker"))
}

#[test]
fn multi_process_ui_close_exclusive_lock_contention_and_pid_reuse_defense() {
    let dir_guard = TempDirGuard::new("ui_and_lock");
    let dir = dir_guard.path().clone();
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

    // Poll up to 8s for all 5 losers to exit with LOCK_CONFLICT (3), avoiding fixed-sleep flakes on cold macOS launches.
    let race_deadline = std::time::Instant::now() + Duration::from_secs(8);
    let mut exited_codes: Vec<Option<i32>> = vec![None; racers.len()];
    loop {
        let mut running_count = 0usize;
        for (idx, child) in racers.iter_mut().enumerate() {
            if exited_codes[idx].is_some() {
                continue;
            }
            match child.try_wait().unwrap() {
                None => running_count += 1,
                Some(status) => {
                    assert_eq!(
                        status.code(),
                        Some(3),
                        "contender must exit with LOCK_CONFLICT (3), got {:?}",
                        status.code()
                    );
                    exited_codes[idx] = Some(status.code().unwrap_or(-1));
                }
            }
        }
        if running_count <= 1 {
            break;
        }
        if std::time::Instant::now() >= race_deadline {
            panic!(
                "ONLY ONE runtime process may hold exclusive lock! running={} after 8s",
                running_count
            );
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let mut winner_idx = None;
    let mut losers = 0usize;
    for (idx, code_opt) in exited_codes.iter().enumerate() {
        if code_opt.is_none() {
            assert!(winner_idx.is_none(), "ONLY ONE runtime process may hold exclusive lock!");
            winner_idx = Some(idx);
        } else {
            losers += 1;
        }
    }
    let winner_idx = winner_idx.expect("exactly 1 winner must hold exclusive lock");
    assert_eq!(losers, 5, "all 5 competing processes must lose exclusive lock race");
    std::thread::sleep(Duration::from_millis(100));
    assert!(
        racers[winner_idx].try_wait().unwrap().is_none(),
        "winning runtime process exited prematurely"
    );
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
    #[cfg(windows)]
    let mut unrelated = Command::new("cmd.exe")
        .args(["/C", "ping -n 4 127.0.0.1 >nul"])
        .spawn()
        .unwrap();
    #[cfg(unix)]
    let mut unrelated = Command::new("sh")
        .args(["-c", "sleep 4"])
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
    drop(dir_guard);
    assert!(!dir.exists(), "temp folder {} must be deleted cleanly", dir.display());
}

#[test]
fn real_crash_mid_tx_wal_rollback_single_read_restore_and_reboot() {
    let dir_guard = TempDirGuard::new("wal_and_reboot");
    let dir = dir_guard.path().clone();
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

    // Single-read verified atomic staging restore:
    // 1. Failing hash check on an absent target never publishes target_db
    let restored_db = dir.join("restored.sqlite");
    let restore_lock = dir.join("restored.runtime.lock");
    assert!(restore_from_backup(&backup_path, &"0".repeat(64), &restored_db, &restore_lock).is_err());
    assert!(!restored_db.exists(), "failed hash check must never publish target DB");

    // 2. Restore over an EXISTING database containing sentinel data
    {
        let existing = open_wal_db(&restored_db).unwrap();
        existing
            .execute("INSERT OR REPLACE INTO meta (k, v) VALUES ('sentinel', 'prior-db-intact')", [])
            .unwrap();
    }
    // Failed restore over EXISTING target_db MUST keep existing DB 100% intact
    assert!(restore_from_backup(&backup_path, &"f".repeat(64), &restored_db, &restore_lock).is_err());
    {
        let still_existing = open_wal_db(&restored_db).unwrap();
        let val: String = still_existing
            .query_row("SELECT v FROM meta WHERE k='sentinel'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(val, "prior-db-intact");
    }

    // Valid restore replaces existing DB with backup state & disables routines
    restore_from_backup(&backup_path, &backup_sha, &restored_db, &restore_lock).unwrap();
    let rconn = open_wal_db(&restored_db).unwrap();
    let sentinel_gone: usize = rconn
        .query_row("SELECT COUNT(*) FROM meta WHERE k='sentinel'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(sentinel_gone, 0, "restore must replace prior database contents");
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
            "online_backup_wal_safe_restore_ok": true,
            "unknown_external_side_effect_retry_reset_1_to_0": true,
            "missed_routines_count": missed_routines
        })
    );

    drop(dir_guard);
    assert!(!dir.exists(), "temp folder {} must be deleted cleanly", dir.display());
}

#[test]
fn uncheckpointed_wal_restore_safety_contention_busy_failure_kill_and_retry() {
    let dir_guard = TempDirGuard::new("cdx_w3r3_001_wal_restore");
    let dir = dir_guard.path().clone();
    let backup_seed = dir.join("backup_seed.sqlite");
    let backup_db = dir.join("backup.sqlite");
    let target_db = dir.join("target.sqlite");
    let runtime_lock = dir.join("runtime.lock");
    let art_dir = dir.join("artifacts");
    std::fs::create_dir_all(&art_dir).unwrap();

    // Seed a large multi-page backup (3,500 rows x ~4 KiB -> >3,500 pages) so Online Backup overflows
    // SQLite's default 2,000-KiB pager cache and spills an authentic hot rollback journal on disk.
    const BACKUP_ROWS: i64 = 3500;
    const TARGET_ROWS: i64 = 3500;
    {
        let bconn = open_wal_db(&backup_seed).unwrap();
        let ok_art = b"restore-artifact-payload";
        std::fs::write(art_dir.join("ok.bin"), ok_art).unwrap();
        bconn
            .execute(
                "INSERT INTO artifacts VALUES ('art-ok', ?1, 'ok.bin')",
                [sha256_hex(ok_art)],
            )
            .unwrap();
        bconn
            .execute("INSERT INTO routines VALUES ('rout-backup', 5000, 1, 0, 'scheduled')", [])
            .unwrap();
        bconn
            .execute("INSERT INTO runs VALUES ('run-backup', 'bot-1', 'completed', 'Supported', 100)", [])
            .unwrap();
        bconn
            .execute("INSERT OR REPLACE INTO meta VALUES ('db_origin', 'from_backup')", [])
            .unwrap();
        let tx = bconn.unchecked_transaction().unwrap();
        let big_payload = "B".repeat(3800);
        for i in 1..=BACKUP_ROWS {
            tx.execute(
                "INSERT INTO events VALUES (?1, ?2)",
                params![i, format!("{{\"i\":{i},\"pad\":\"{big_payload}\"}}")],
            )
            .unwrap();
        }
        tx.commit().unwrap();
    }
    let backup_sha = create_consistent_backup(&backup_seed, &backup_db).unwrap();

    // Helper: spawn separate worker that writes committed rows with wal_autocheckpoint=0 and gets hard-killed
    // so committed frames genuinely sit uncheckpointed inside target.sqlite-wal on disk.
    let seed_uncheckpointed_wal = |key: &str, val: &str, start_idx: i64, count: i64| {
        let mut child = Command::new(worker_bin_path())
            .args([
                "--commit-wal-and-crash",
                target_db.to_str().unwrap(),
                key,
                val,
                &start_idx.to_string(),
                &count.to_string(),
            ])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut reader = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert!(
            line.contains("WAL_COMMITTED_UNCHECKPOINTED"),
            "expected WAL commit signal, got {line}"
        );
        child.kill().unwrap();
        child.wait().unwrap();
        let wal_p = PathBuf::from(format!("{}-wal", target_db.display()));
        assert!(wal_p.exists(), "target WAL sidecar must exist after killed writer");
        let wlen = std::fs::metadata(&wal_p).unwrap().len();
        assert!(wlen > 0, "target WAL must contain uncheckpointed frames (len={wlen})");
    };

    // Seed target_db with 3,500 large rows (seq 10_001..=13_500), checkpoint cleanly, then plant uncheckpointed WAL commits
    {
        let tconn = open_wal_db(&target_db).unwrap();
        tconn
            .execute("INSERT INTO runs VALUES ('run-live', 'bot-live', 'completed', 'Supported', 200)", [])
            .unwrap();
        tconn
            .execute("INSERT OR REPLACE INTO meta VALUES ('db_origin', 'old_main_ckpt')", [])
            .unwrap();
        let tx = tconn.unchecked_transaction().unwrap();
        let old_pad = "O".repeat(3800);
        for i in 1..=TARGET_ROWS {
            tx.execute(
                "INSERT INTO events VALUES (?1, ?2)",
                params![10_000 + i, format!("{{\"old\":{i},\"pad\":\"{old_pad}\"}}")],
            )
            .unwrap();
        }
        tx.commit().unwrap();
        tconn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
    }
    seed_uncheckpointed_wal("wal_only_secret", "committed-in-wal-only", 1000, 40);

    let assert_old_wal_state_intact = |label: &str| {
        let c = open_wal_db(&target_db).unwrap();
        let ic: String = c.query_row("PRAGMA integrity_check;", [], |r| r.get(0)).unwrap();
        assert_eq!(ic.to_ascii_lowercase(), "ok", "{label}: integrity_check failed");
        let secret: String = c
            .query_row("SELECT v FROM meta WHERE k='wal_only_secret'", [], |r| r.get(0))
            .unwrap_or_else(|e| panic!("{label}: lost wal_only_secret: {e}"));
        assert_eq!(secret, "committed-in-wal-only", "{label}: wrong wal_only_secret");
        let wal_cnt: usize = c
            .query_row("SELECT COUNT(*) FROM message_parts WHERE part_id LIKE 'wal-part-%'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(wal_cnt, 40, "{label}: lost uncheckpointed WAL message_parts rows ({wal_cnt})");
        let old_main_cnt: i64 = c
            .query_row("SELECT COUNT(*) FROM events WHERE seq >= 10001", [], |r| r.get(0))
            .unwrap();
        assert_eq!(old_main_cnt, TARGET_ROWS, "{label}: lost old main event rows ({old_main_cnt})");
        let leaked_backup_cnt: i64 = c
            .query_row("SELECT COUNT(*) FROM events WHERE seq < 10000", [], |r| r.get(0))
            .unwrap();
        assert_eq!(leaked_backup_cnt, 0, "{label}: backup rows leaked into target ({leaked_backup_cnt})");
        let origin: String = c
            .query_row("SELECT v FROM meta WHERE k='db_origin'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(origin, "old_main_ckpt", "{label}: unexpected db_origin={origin}");
    };

    // 1. Concurrent DB Writer holding exclusive runtime.lock -> restore MUST abort fail-closed
    let mut active_writer = Command::new(worker_bin_path())
        .args([target_db.to_str().unwrap(), runtime_lock.to_str().unwrap(), "1"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut w_reader = BufReader::new(active_writer.stdout.take().unwrap());
    let mut w_line = String::new();
    w_reader.read_line(&mut w_line).unwrap();
    assert!(w_line.contains("WORKER_READY"), "expected writer ready, got {w_line}");

    let err_lock = restore_from_backup(&backup_db, &backup_sha, &target_db, &runtime_lock)
        .expect_err("restore must fail when runtime.lock is held by active DB writer");
    assert!(err_lock.contains("ActiveRuntimeLockConflict"), "got {err_lock}");
    active_writer.kill().unwrap();
    active_writer.wait().unwrap();
    assert_old_wal_state_intact("after ActiveRuntimeLockConflict");

    // 2. Stray SQLite connection holding read snapshot (checkpoint BUSY) -> restore MUST abort & keep WAL intact
    seed_uncheckpointed_wal("wal_only_secret", "committed-in-wal-only", 1000, 40);
    {
        let stray = open_wal_db(&target_db).unwrap();
        stray.execute_batch("BEGIN DEFERRED; SELECT COUNT(*) FROM meta;").unwrap();
        let err_busy = restore_from_backup(&backup_db, &backup_sha, &target_db, &runtime_lock)
            .expect_err("restore must abort when WAL checkpoint is busy due to active SQLite reader");
        assert!(err_busy.contains("CheckpointBusy"), "got {err_busy}");
        stray.execute_batch("ROLLBACK;").unwrap();
    }
    assert_old_wal_state_intact("after CheckpointBusy");

    // 3a. Artifact corruption, missing artifact, path traversal, and invalid staged DB bytes abort BEFORE touching target DB
    std::fs::write(art_dir.join("ok.bin"), b"CORRUPTED-ARTIFACT").unwrap();
    let err_art = restore_from_backup_with_options(
        &backup_db,
        &backup_sha,
        &target_db,
        &runtime_lock,
        Some(&art_dir),
        &RestoreOptions::default(),
    )
    .expect_err("corrupt artifact must abort restore before modifying target");
    assert!(err_art.contains("ArtifactIntegrityFailure"), "got {err_art}");

    std::fs::remove_file(art_dir.join("ok.bin")).unwrap();
    let err_missing_art = restore_from_backup_with_options(
        &backup_db,
        &backup_sha,
        &target_db,
        &runtime_lock,
        Some(&art_dir),
        &RestoreOptions::default(),
    )
    .expect_err("missing artifact must abort restore before modifying target");
    assert!(err_missing_art.contains("MissingArtifact"), "got {err_missing_art}");
    std::fs::write(art_dir.join("ok.bin"), b"restore-artifact-payload").unwrap();

    // 3b. Corrupt non-SQLite backup bytes paired with a matching SHA-256 fails staging integrity check before touching target
    let garbage_backup = dir.join("garbage_backup.sqlite");
    let garbage_bytes = b"NOT_A_VALID_SQLITE_HEADER_OR_DATABASE".repeat(64);
    std::fs::write(&garbage_backup, &garbage_bytes).unwrap();
    let garbage_sha = sha256_hex(&garbage_bytes);
    let err_staged_ic = restore_from_backup(&garbage_backup, &garbage_sha, &target_db, &runtime_lock)
        .expect_err("corrupt staged SQLite bytes must fail pre-flight check");
    assert!(!err_staged_ic.is_empty());

    // 3c. Verify verify_artifacts rejects parent traversal (`..`) as InvalidArtifactPath (`CLD-W3R4-006`)
    {
        let pconn = open_wal_db(&dir.join("path_check.sqlite")).unwrap();
        pconn
            .execute("INSERT INTO artifacts VALUES ('art-trav', '0', '../outside.txt')", [])
            .unwrap();
        let trav_res = verify_artifacts(&pconn, &art_dir).unwrap();
        assert!(trav_res.contains(&("art-trav".into(), "InvalidArtifactPath".into())));
    }
    assert_old_wal_state_intact("after pre-flight Artifact & Staging rejections");

    // 4a. Read-only target DB replacement blocked -> preserves prior uncheckpointed WAL data
    seed_uncheckpointed_wal("wal_only_secret", "committed-in-wal-only", 1000, 40);
    {
        let mut perms = std::fs::metadata(&target_db).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&target_db, perms).unwrap();
        let err_ro = restore_from_backup(&backup_db, &backup_sha, &target_db, &runtime_lock)
            .expect_err("read-only target DB must fail restore cleanly");
        assert!(!err_ro.is_empty());
        let mut perms_w = std::fs::metadata(&target_db).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perms_w.set_readonly(false);
        std::fs::set_permissions(&target_db, perms_w).unwrap();
    }
    assert_old_wal_state_intact("after read-only target failure");

    // 4b. Injected mid-publication failure AFTER hot journal spills & target DB bytes start changing (`CLD-W3R4-001`)
    seed_uncheckpointed_wal("wal_only_secret", "committed-in-wal-only", 1000, 40);
    let err_fail = restore_from_backup_with_options(
        &backup_db,
        &backup_sha,
        &target_db,
        &runtime_lock,
        Some(&art_dir),
        &RestoreOptions {
            pages_per_step: 600,
            hook: RestoreHook::FailAfterFirstStep,
        },
    )
    .expect_err("FailAfterFirstStep must fail mid-flight after hot journal spill");
    assert!(
        err_fail.contains("InjectedRestoreReplacementFailure")
            && err_fail.contains("hot_journal_magic=d9d505f920a163d7")
            && err_fail.contains("target_mutated=true"),
        "expected hot journal magic + target mutation proof, got {err_fail}"
    );
    assert_old_wal_state_intact("after InjectedRestoreReplacementFailure hot-journal rollback");

    // 5. Mid-restore HARD PROCESS KILL (`sp13_worker --crash-mid-restore`) AFTER hot journal + target mutation
    seed_uncheckpointed_wal("wal_before_kill", "survived-kill-wal", 1000, 40);
    let mut killer = Command::new(worker_bin_path())
        .args([
            "--crash-mid-restore",
            backup_db.to_str().unwrap(),
            &backup_sha,
            target_db.to_str().unwrap(),
            runtime_lock.to_str().unwrap(),
            "600",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut k_reader = BufReader::new(killer.stdout.take().unwrap());
    let mut k_line = String::new();
    k_reader.read_line(&mut k_line).unwrap();
    assert!(
        k_line.contains("RESTORE_MID_FLIGHT")
            && k_line.contains("journal_magic=d9d505f920a163d7")
            && k_line.contains("target_mutated=true")
            && k_line.contains("pre_backup_sha="),
        "expected mid-flight hot rollback journal + pre_backup_sha signal, got: {k_line}"
    );
    // State 1: Checkpointed DELETE-mode baseline SHA right before backup steps mutated target_db
    let pre_backup_sha = k_line
        .split_whitespace()
        .find_map(|tok| tok.strip_prefix("pre_backup_sha="))
        .expect("pre_backup_sha must be emitted")
        .to_string();
    assert_eq!(pre_backup_sha.len(), 64);

    // Independently verify from test process BEFORE hard kill that -journal has valid magic AND target_db mutated on disk
    let journal_path = PathBuf::from(format!("{}-journal", target_db.display()));
    assert!(
        has_valid_hot_journal_header(&journal_path),
        "hot journal magic must be on disk before hard kill"
    );
    let mid_flight_sha = sha256_hex(&std::fs::read(&target_db).unwrap());
    assert_ne!(
        mid_flight_sha, pre_backup_sha,
        "target_db bytes must already differ from pre_backup_sha during mid-flight backup"
    );

    killer.kill().unwrap();
    killer.wait().unwrap();

    // State 2 (IMMEDIATELY post-kill, BEFORE opening ANY SQLite connection!):
    // Verify -journal persists AND on-disk target_db bytes match mutated mid_flight_sha != pre_backup_sha
    assert!(
        has_valid_hot_journal_header(&journal_path),
        "hot journal must persist immediately after process kill"
    );
    let post_kill_pre_recovery_sha = sha256_hex(&std::fs::read(&target_db).unwrap());
    assert_eq!(
        post_kill_pre_recovery_sha, mid_flight_sha,
        "post-kill pre-recovery target_db must retain exact mid-flight mutated bytes"
    );
    assert_ne!(
        post_kill_pre_recovery_sha, pre_backup_sha,
        "post-kill pre-recovery target_db must differ from pre_backup_sha before journal replay"
    );

    // Open SQLite directly (stays in DELETE mode so post-recovery SHA compares byte-for-byte with State 1!)
    {
        let c = rusqlite::Connection::open(&target_db).unwrap();
        let ic: String = c.query_row("PRAGMA integrity_check;", [], |r| r.get(0)).unwrap();
        assert_eq!(ic.to_ascii_lowercase(), "ok");
        let kmarker: String = c
            .query_row("SELECT v FROM meta WHERE k='wal_before_kill'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(kmarker, "survived-kill-wal");
        let ev_cnt: i64 = c
            .query_row("SELECT COUNT(*) FROM events WHERE seq >= 10001", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ev_cnt, TARGET_ROWS);
        let leaked_cnt: i64 = c
            .query_row("SELECT COUNT(*) FROM events WHERE seq < 10000", [], |r| r.get(0))
            .unwrap();
        assert_eq!(leaked_cnt, 0);
        let wal_cnt: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM message_parts WHERE part_id LIKE 'wal-part-%'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(wal_cnt, 40);
        let origin: String = c
            .query_row("SELECT v FROM meta WHERE k='db_origin'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(origin, "old_main_ckpt");
    }

    // State 3: Immediately after hot-journal recovery & close, target_db must match pre_backup_sha byte-for-byte!
    assert!(
        !journal_path.exists(),
        "SQLite must delete hot journal after recovery"
    );
    let post_recovery_sha = sha256_hex(&std::fs::read(&target_db).unwrap());
    assert_eq!(
        post_recovery_sha, pre_backup_sha,
        "hot-journal recovery must restore target_db byte-for-byte to State 1 (pre_backup_sha)"
    );
    assert_ne!(
        post_recovery_sha, post_kill_pre_recovery_sha,
        "recovered target_db must differ from mutated State 2 post-kill bytes"
    );
    assert_old_wal_state_intact("after --crash-mid-restore hot-journal rollback");

    // 6. Retry normal restore after interrupted restore -> succeeds & cleans up orphaned staging files!
    restore_from_backup_with_options(
        &backup_db,
        &backup_sha,
        &target_db,
        &runtime_lock,
        Some(&art_dir),
        &RestoreOptions {
            pages_per_step: 600,
            hook: RestoreHook::None,
        },
    )
    .expect("retry restore after hard kill must recover lock & succeed");

    let final_conn = open_wal_db(&target_db).unwrap();
    let final_ic: String = final_conn
        .query_row("PRAGMA integrity_check;", [], |r| r.get(0))
        .unwrap();
    assert_eq!(final_ic.to_ascii_lowercase(), "ok");
    let final_origin: String = final_conn
        .query_row("SELECT v FROM meta WHERE k='db_origin'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(final_origin, "from_backup");
    let old_secret_cnt: usize = final_conn
        .query_row("SELECT COUNT(*) FROM meta WHERE k='wal_only_secret'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(old_secret_cnt, 0);
    let ev_cnt: i64 = final_conn.query_row("SELECT COUNT(*) FROM events", [], |r| r.get(0)).unwrap();
    assert_eq!(ev_cnt, BACKUP_ROWS);
    let (r_en, r_conf): (i64, i64) = final_conn
        .query_row(
            "SELECT enabled, requires_user_confirmation FROM routines WHERE routine_id='rout-backup'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(r_en, 0);
    assert_eq!(r_conf, 1);
    drop(final_conn);

    // 7. Verify ALL orphaned staging files were cleaned ONLY AFTER successful commit
    let leftover_staging: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().contains(".restore-staging."))
        .collect();
    assert!(
        leftover_staging.is_empty(),
        "successful retry restore must sweep all staging artifacts, found: {:?}",
        leftover_staging
    );

    println!(
        "SP13_CDX_W3R3_001_VERIFIED={}",
        serde_json::json!({
            "active_writer_conflict_rejected": true,
            "checkpoint_busy_rejected_wal_intact": true,
            "artifact_failure_pre_abort_ok": true,
            "readonly_target_failure_wal_intact": true,
            "mid_backup_fail_after_hot_journal_spill_wal_intact": true,
            "crash_mid_restore_hard_kill_hot_journal_magic_and_mutation_verified": true,
            "retry_restore_ok_and_staging_cleaned": true
        })
    );

    drop(dir_guard);
    assert!(!dir.exists(), "temp folder {} must be deleted cleanly", dir.display());
}

#[test]
fn artifact_path_escape_and_reparse_point_guards() {
    let dir_guard = TempDirGuard::new("art-path-guard");
    let root = dir_guard.path().clone();
    let art_dir = root.join("artifacts");
    let outside_dir = root.join("outside");
    std::fs::create_dir_all(art_dir.join("nested")).unwrap();
    std::fs::create_dir_all(&outside_dir).unwrap();

    let ok_bytes = b"valid-root-artifact";
    let nested_bytes = b"valid-nested-artifact";
    let outside_bytes = b"secret-outside-artifact";
    std::fs::write(art_dir.join("ok.bin"), ok_bytes).unwrap();
    std::fs::write(art_dir.join("nested/ok.bin"), nested_bytes).unwrap();
    std::fs::write(outside_dir.join("secret.bin"), outside_bytes).unwrap();

    let conn = open_wal_db(&root.join("art_paths.sqlite")).unwrap();
    let cases = vec![
        ("valid-root", sha256_hex(ok_bytes), "ok.bin", "Valid"),
        ("valid-nested", sha256_hex(nested_bytes), "nested/ok.bin", "Valid"),
        ("win-root-rel", sha256_hex(outside_bytes), r"\outside.txt", "InvalidArtifactPath"),
        ("posix-abs", sha256_hex(outside_bytes), "/outside.txt", "InvalidArtifactPath"),
        ("win-drive-abs", sha256_hex(outside_bytes), r"C:\outside.txt", "InvalidArtifactPath"),
        ("win-drive-rel", sha256_hex(outside_bytes), "C:outside.txt", "InvalidArtifactPath"),
        ("win-unc", sha256_hex(outside_bytes), r"\\server\share\outside.txt", "InvalidArtifactPath"),
        ("parent-rel", sha256_hex(outside_bytes), "../outside.txt", "InvalidArtifactPath"),
        ("parent-nested", sha256_hex(outside_bytes), "sub/../../outside.txt", "InvalidArtifactPath"),
        ("ntfs-ads", sha256_hex(ok_bytes), "ok.bin:hidden", "InvalidArtifactPath"),
        ("missing-ok", sha256_hex(ok_bytes), "nested/missing.bin", "MissingArtifact"),
    ];
    for (id, sha, rel, _) in &cases {
        conn.execute(
            "INSERT INTO artifacts (artifact_id, sha256, rel_path) VALUES (?1, ?2, ?3)",
            params![id, sha, rel],
        )
        .unwrap();
    }

    #[cfg(windows)]
    {
        let junc = art_dir.join("junc_out");
        let st = Command::new("cmd.exe")
            .args([
                "/C",
                "mklink",
                "/J",
                junc.to_str().unwrap(),
                outside_dir.to_str().unwrap(),
            ])
            .status()
            .unwrap();
        assert!(st.success(), "mklink /J must succeed in temp sandbox");
        conn.execute(
            "INSERT INTO artifacts (artifact_id, sha256, rel_path) VALUES (?1, ?2, ?3)",
            params!["win-junction", sha256_hex(outside_bytes), "junc_out/secret.bin"],
        )
        .unwrap();
    }

    let outcomes = verify_artifacts(&conn, &art_dir).unwrap();
    for (id, _, _, expected_status) in &cases {
        assert!(
            outcomes.contains(&(id.to_string(), expected_status.to_string())),
            "case {id} expected {expected_status}, got {:?}",
            outcomes
        );
    }
    #[cfg(windows)]
    {
        assert!(
            outcomes.contains(&("win-junction".to_string(), "InvalidArtifactPath".to_string())),
            "windows directory junction must return InvalidArtifactPath, got {:?}",
            outcomes
        );
        let _ = std::fs::remove_dir(art_dir.join("junc_out"));
    }
    drop(conn);
    drop(dir_guard);
    assert!(!root.exists(), "temp folder {} must be deleted cleanly", root.display());
}

#[test]
fn absent_target_orphan_wal_rejected_without_touching_wal() {
    let dir_guard = TempDirGuard::new("orphan-wal");
    let dir = dir_guard.path().clone();
    let backup_db = dir.join("backup.sqlite");
    let absent_target = dir.join("absent_target.sqlite");
    let orphan_wal = PathBuf::from(format!("{}-wal", absent_target.display()));
    let runtime_lock = dir.join("runtime.lock");

    {
        let b = open_wal_db(&backup_db).unwrap();
        b.execute("INSERT INTO events VALUES (1, 'from-backup')", [])
            .unwrap();
    }
    let backup_sha = create_consistent_backup(&backup_db, &dir.join("backup_snap.sqlite")).unwrap();
    let wal_sentinel = b"ORPHAN_WAL_SENTINEL_UNTOUCHED_BYTES_0123456789";
    std::fs::write(&orphan_wal, wal_sentinel).unwrap();

    let err = restore_from_backup(
        &dir.join("backup_snap.sqlite"),
        &backup_sha,
        &absent_target,
        &runtime_lock,
    )
    .expect_err("absent target with orphan -wal must fail closed");
    assert!(
        err.contains("OrphanTargetWalDetected"),
        "expected OrphanTargetWalDetected, got: {err}"
    );
    assert!(!absent_target.exists(), "absent target must not be created");
    assert_eq!(
        std::fs::read(&orphan_wal).unwrap(),
        wal_sentinel,
        "orphan -wal bytes must remain completely untouched"
    );
    let leftover_staging: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().contains(".restore-staging."))
        .collect();
    assert!(leftover_staging.is_empty(), "leftover staging files: {:?}", leftover_staging);

    drop(dir_guard);
    assert!(!dir.exists(), "temp folder {} must be deleted cleanly", dir.display());
}
