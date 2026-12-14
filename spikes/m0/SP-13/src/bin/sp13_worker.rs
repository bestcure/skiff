use sp13_recovery::{
    acquire_or_recover_lock, current_process_identity, open_wal_db, LockAcquireOutcome,
};
use std::path::PathBuf;
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: sp13_worker <db_path> <lock_path> <boot_epoch> [--sleep-ms N]");
        std::process::exit(2);
    }
    let db_path = PathBuf::from(&args[1]);
    let lock_path = PathBuf::from(&args[2]);
    let boot_epoch: u64 = args[3].parse().unwrap_or(1);

    let holder = current_process_identity("host-sp13", boot_epoch);
    match acquire_or_recover_lock(&lock_path, &holder).expect("lock acquire") {
        LockAcquireOutcome::ActiveConflict(c) => {
            eprintln!("LOCK_CONFLICT pid={}", c.pid);
            std::process::exit(3);
        }
        LockAcquireOutcome::AcquiredNew | LockAcquireOutcome::RecoveredStale(_) => {}
    }

    let conn = open_wal_db(&db_path).expect("open db");
    for tick in 1..=200u64 {
        let _ = conn.execute(
            "INSERT OR REPLACE INTO meta (k, v) VALUES ('heartbeat_tick', ?1)",
            [tick.to_string()],
        );
        if tick == 1 {
            println!("WORKER_READY pid={} create_time={}", holder.pid, holder.create_time_100ns);
        }
        std::thread::sleep(Duration::from_millis(80));
    }
}
