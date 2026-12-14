use sp13_recovery::{
    acquire_or_recover_lock, current_process_identity, open_wal_db,
    restore_from_backup_with_options, LockAcquireOutcome, RestoreHook, RestoreOptions,
};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: sp13_worker <db_path> <lock_path> <boot_epoch> | --ui-client <db_path> | --crash-mid-tx <db_path> | --crash-mid-restore <backup_db> <backup_sha> <target_db> <lock_path>");
        std::process::exit(2);
    }

    if args[1] == "--crash-mid-restore" {
        if args.len() < 6 {
            std::process::exit(2);
        }
        let backup_db = PathBuf::from(&args[2]);
        let backup_sha = &args[3];
        let target_db = PathBuf::from(&args[4]);
        let lock_path = PathBuf::from(&args[5]);
        let pages_per_step: i32 = args.get(6).and_then(|s| s.parse().ok()).unwrap_or(500);
        let res = restore_from_backup_with_options(
            &backup_db,
            backup_sha,
            &target_db,
            &lock_path,
            None,
            &RestoreOptions {
                pages_per_step,
                hook: RestoreHook::PauseAfterFirstStepForKill,
            },
        );
        if let Err(e) = res {
            eprintln!("RESTORE_WORKER_ERR={e}");
            std::process::exit(4);
        }
        return;
    }

    if args[1] == "--commit-wal-and-crash" {
        if args.len() < 7 {
            std::process::exit(2);
        }
        let db_path = PathBuf::from(&args[2]);
        let key = &args[3];
        let val = &args[4];
        let start_idx: i64 = args[5].parse().unwrap_or(1000);
        let count: i64 = args[6].parse().unwrap_or(40);
        let mut conn = open_wal_db(&db_path).expect("wal commit open db");
        conn.execute_batch("PRAGMA wal_autocheckpoint = 0;")
            .expect("disable autocheckpoint");
        {
            let tx = conn
                .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
                .expect("begin wal commit tx");
            tx.execute(
                "INSERT OR REPLACE INTO meta (k, v) VALUES (?1, ?2)",
                rusqlite::params![key, val],
            )
            .expect("insert wal marker");
            let pad = "W".repeat(512);
            for i in start_idx..(start_idx + count) {
                tx.execute(
                    "INSERT OR REPLACE INTO message_parts VALUES (?1, 'run-live', ?2, ?3, 0, 0)",
                    rusqlite::params![format!("wal-part-{i}"), i, format!("wal-commit-payload-{i}-{pad}")],
                )
                .expect("insert wal part");
            }
            tx.commit().expect("commit wal tx");
        }
        println!("WAL_COMMITTED_UNCHECKPOINTED");
        std::io::stdout().flush().unwrap();
        std::thread::sleep(Duration::from_secs(30));
        return;
    }

    if args[1] == "--ui-client" {
        let db_path = PathBuf::from(&args[2]);
        let conn = open_wal_db(&db_path).expect("ui open db");
        let tick: u64 = conn
            .query_row("SELECT CAST(v AS INTEGER) FROM meta WHERE k='heartbeat_tick'", [], |r| r.get(0))
            .unwrap_or(0);
        println!("UI_READ_TICK={tick}");
        return;
    }

    if args[1] == "--crash-mid-tx" {
        let db_path = PathBuf::from(&args[2]);
        let mut conn = open_wal_db(&db_path).expect("crash worker open db");
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .expect("begin immediate tx");
        tx.execute("UPDATE runs SET status = 'completed' WHERE run_id = 'run-1'", []).unwrap();
        tx.execute(
            "INSERT INTO message_parts VALUES ('p2-uncommitted', 'run-1', 2, 'Uncommitted mid-crash chunk', 0, 0)",
            [],
        )
        .unwrap();
        println!("TX_UNCOMMITTED_READY");
        std::io::stdout().flush().unwrap();
        // Hold uncommitted transaction open until killed by test harness
        std::thread::sleep(Duration::from_secs(30));
        tx.commit().unwrap();
        return;
    }

    if args.len() < 4 {
        std::process::exit(2);
    }
    let db_path = PathBuf::from(&args[1]);
    let lock_path = PathBuf::from(&args[2]);
    let boot_epoch: u64 = args[3].parse().unwrap_or(1);

    let holder = current_process_identity("host-sp13", boot_epoch);
    let _guard = match acquire_or_recover_lock(&lock_path, &holder).expect("lock acquire") {
        LockAcquireOutcome::ActiveConflict(c) => {
            eprintln!("LOCK_CONFLICT holder={:?}", c.map(|r| r.pid));
            std::process::exit(3);
        }
        LockAcquireOutcome::AcquiredNew(g) | LockAcquireOutcome::RecoveredStale(_, g) => g,
    };

    let conn = open_wal_db(&db_path).expect("open db");
    for tick in 1..=200u64 {
        let _ = conn.execute(
            "INSERT OR REPLACE INTO meta (k, v) VALUES ('heartbeat_tick', ?1)",
            [tick.to_string()],
        );
        if tick == 1 {
            println!("WORKER_READY pid={} create_time={}", holder.pid, holder.create_time_100ns);
            std::io::stdout().flush().unwrap();
        }
        std::thread::sleep(Duration::from_millis(80));
    }
}
