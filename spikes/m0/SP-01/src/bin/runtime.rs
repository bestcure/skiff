use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use sp01_independent_runtime::{
    inspect_lock, now_epoch_ms, query_process_start_time_100ns, write_lock_atomic, EventLog,
    EventsPage, ExclusiveLockError, ExclusiveRuntimeLock, HealthResponse, LockStatus,
};
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex,
};
use tokio::net::TcpListener;
use tokio::sync::Notify;
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    pid: u32,
    start_time_100ns: u64,
    instance_id: String,
    auth_token: String,
    worker_ticks: Arc<AtomicU64>,
    event_log: Arc<Mutex<EventLog>>,
    shutdown: Arc<Notify>,
}

#[derive(Deserialize)]
struct EventsQuery {
    after_seq: Option<u64>,
    limit: Option<usize>,
}

fn check_auth(headers: &HeaderMap, expected: &str) -> bool {
    match headers.get("authorization").and_then(|v| v.to_str().ok()) {
        Some(val) => val == format!("Bearer {}", expected),
        None => false,
    }
}

async fn health_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<HealthResponse>, StatusCode> {
    if !check_auth(&headers, &state.auth_token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let guard = state.event_log.lock().unwrap();
    Ok(Json(HealthResponse {
        pid: state.pid,
        process_start_time_100ns: state.start_time_100ns,
        runtime_instance_id: state.instance_id.clone(),
        worker_ticks: state.worker_ticks.load(Ordering::SeqCst),
        total_retained_events: guard.retained_len(),
        earliest_retained_seq: guard.earliest_retained_seq(),
        latest_seq: guard.latest_seq(),
    }))
}

async fn events_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<EventsQuery>,
) -> Result<Json<EventsPage>, StatusCode> {
    if !check_auth(&headers, &state.auth_token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let after = q.after_seq.unwrap_or(0);
    let limit = q.limit.unwrap_or(500).clamp(1, 2000);
    let guard = state.event_log.lock().unwrap();
    Ok(Json(guard.query_after(after, limit)))
}

async fn shutdown_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    if !check_auth(&headers, &state.auth_token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    state.shutdown.notify_one();
    Ok(Json(serde_json::json!({ "status": "shutting_down", "instance_id": state.instance_id })))
}

fn spawn_detached_child(
    lock_path: &PathBuf,
    interval_ms: u64,
    max_retained: usize,
) -> std::io::Result<std::process::Child> {
    let exe = std::env::current_exe()?;
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--lock-file")
        .arg(lock_path)
        .arg("--worker-interval-ms")
        .arg(interval_ms.to_string())
        .arg("--max-retained")
        .arg(max_retained.to_string())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());

    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::Foundation::{
            SetHandleInformation, HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE,
        };
        const DETACHED_PROCESS: u32 = 0x00000008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x00000200;
        unsafe {
            for h in [
                std::io::stdin().as_raw_handle(),
                std::io::stdout().as_raw_handle(),
                std::io::stderr().as_raw_handle(),
            ] {
                if !h.is_null() && h as *mut std::ffi::c_void != INVALID_HANDLE_VALUE {
                    SetHandleInformation(h as _, HANDLE_FLAG_INHERIT, 0);
                }
            }
        }
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }

    cmd.spawn()
}

fn print_already_running(existing: &sp01_independent_runtime::RuntimeLockRecord) {
    println!(
        "{}",
        serde_json::json!({
            "event": "ALREADY_RUNNING",
            "pid": existing.pid,
            "process_start_time_100ns": existing.process_start_time_100ns,
            "runtime_instance_id": existing.runtime_instance_id,
            "ipc_addr": existing.ipc_addr
        })
    );
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut lock_path = PathBuf::from("runtime.lock.json");
    let mut detached = false;
    let mut interval_ms: u64 = 250;
    let mut max_retained: usize = 10_000;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--lock-file" if i + 1 < args.len() => {
                lock_path = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--worker-interval-ms" if i + 1 < args.len() => {
                interval_ms = args[i + 1].parse().unwrap_or(250);
                i += 2;
            }
            "--max-retained" if i + 1 < args.len() => {
                max_retained = args[i + 1].parse().unwrap_or(10_000);
                i += 2;
            }
            "--detached" => {
                detached = true;
                i += 1;
            }
            _ => {
                i += 1;
            }
        }
    }

    if detached {
        // Quick non-blocking pre-check via OS lock; release immediately so child acquires it cleanly
        match ExclusiveRuntimeLock::try_acquire(&lock_path) {
            Err(ExclusiveLockError::AlreadyLocked) => {
                if let Ok(LockStatus::LiveMatch(existing)) = inspect_lock(&lock_path) {
                    print_already_running(&existing);
                } else {
                    println!(
                        "{}",
                        serde_json::json!({
                            "event": "ALREADY_LOCKED",
                            "lock_file": lock_path.display().to_string()
                        })
                    );
                    eprintln!("ALREADY_LOCKED: exclusive runtime lock is currently held");
                }
                std::process::exit(2);
            }
            Err(ExclusiveLockError::Io(e)) => {
                eprintln!("LOCK_ERROR: {}", e);
                std::process::exit(3);
            }
            Ok(_probe_lock) => {
                drop(_probe_lock);
            }
        }

        // Also fail closed in launcher if lockfile is corrupted/unreadable without a live process holding it
        match inspect_lock(&lock_path) {
            Ok(LockStatus::LiveMatch(existing)) => {
                print_already_running(&existing);
                std::process::exit(2);
            }
            Ok(LockStatus::StaleDeadPid(_))
            | Ok(LockStatus::StalePidReused { .. })
            | Ok(LockStatus::NoLock) => {}
            Err(e) => {
                eprintln!("FAIL_CLOSED: lock inspect error (refusing to delete): {}", e);
                std::process::exit(3);
            }
        }

        let mut child =
            spawn_detached_child(&lock_path, interval_ms, max_retained).expect("spawn detached");
        let child_pid = child.id();

        for _ in 0..50 {
            if let Ok(Some(status)) = child.try_wait() {
                if status.code() == Some(2) {
                    if let Ok(LockStatus::LiveMatch(existing)) = inspect_lock(&lock_path) {
                        print_already_running(&existing);
                    }
                    std::process::exit(2);
                }
                eprintln!("ERROR: detached child exited early with {:?}", status.code());
                std::process::exit(status.code().unwrap_or(1));
            }
            if let Ok(LockStatus::LiveMatch(rec)) = inspect_lock(&lock_path) {
                if rec.pid == child_pid {
                    println!(
                        "{}",
                        serde_json::json!({
                            "event": "STARTED_DETACHED",
                            "pid": rec.pid,
                            "process_start_time_100ns": rec.process_start_time_100ns,
                            "runtime_instance_id": rec.runtime_instance_id,
                            "ipc_addr": rec.ipc_addr
                        })
                    );
                    return;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        eprintln!("ERROR: detached child did not become ready in time");
        std::process::exit(1);
    }

    // Acquire exclusive OS lock BEFORE inspecting or publishing lock_path
    let _exclusive_lock = match ExclusiveRuntimeLock::try_acquire(&lock_path) {
        Ok(lock) => lock,
        Err(ExclusiveLockError::AlreadyLocked) => {
            if let Ok(LockStatus::LiveMatch(existing)) = inspect_lock(&lock_path) {
                print_already_running(&existing);
            } else {
                println!(
                    "{}",
                    serde_json::json!({
                        "event": "ALREADY_LOCKED",
                        "lock_file": lock_path.display().to_string()
                    })
                );
                eprintln!("ALREADY_LOCKED: exclusive runtime lock held by another process");
            }
            std::process::exit(2);
        }
        Err(ExclusiveLockError::Io(e)) => {
            eprintln!("FAIL_CLOSED: failed to acquire exclusive lock: {}", e);
            std::process::exit(3);
        }
    };

    // Inspect lock metadata while holding exclusive OS lock
    match inspect_lock(&lock_path) {
        Ok(LockStatus::LiveMatch(existing)) => {
            print_already_running(&existing);
            std::process::exit(2);
        }
        Ok(LockStatus::StaleDeadPid(rec)) => {
            eprintln!(
                "RECOVERED_STALE_LOCK: reason=dead_pid old_pid={} old_instance_id={}",
                rec.pid, rec.runtime_instance_id
            );
            let _ = std::fs::remove_file(&lock_path);
        }
        Ok(LockStatus::StalePidReused {
            record,
            observed_start_time,
        }) => {
            eprintln!(
                "RECOVERED_STALE_LOCK: reason=pid_reused pid={} recorded_start={} observed_start={} (did NOT touch unrelated process)",
                record.pid, record.process_start_time_100ns, observed_start_time
            );
            let _ = std::fs::remove_file(&lock_path);
        }
        Ok(LockStatus::NoLock) => {}
        Err(e) => {
            // Fail closed: do NOT delete indeterminate/unparseable lockfile
            eprintln!("FAIL_CLOSED: lock inspect error (refusing to delete): {}", e);
            std::process::exit(3);
        }
    }

    let pid = std::process::id();
    let start_time_100ns = query_process_start_time_100ns(pid)
        .expect("query own process start time")
        .expect("own process exists");
    let instance_id = Uuid::now_v7().to_string();
    let auth_token = Uuid::new_v4().to_string();

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind localhost");
    let addr = listener.local_addr().expect("local_addr").to_string();

    let lock_record = sp01_independent_runtime::RuntimeLockRecord {
        pid,
        process_start_time_100ns: start_time_100ns,
        runtime_instance_id: instance_id.clone(),
        ipc_addr: addr.clone(),
        auth_token: auth_token.clone(),
        started_at_epoch_ms: now_epoch_ms(),
    };
    write_lock_atomic(&lock_path, &lock_record).expect("write lock");

    let mut log = EventLog::new(max_retained);
    log.push(
        &instance_id,
        "runtime.started",
        0,
        format!("Runtime {} started on pid {}", instance_id, pid),
    );
    let event_log = Arc::new(Mutex::new(log));
    let worker_ticks = Arc::new(AtomicU64::new(0));
    let shutdown = Arc::new(Notify::new());

    {
        let event_log = Arc::clone(&event_log);
        let ticks = Arc::clone(&worker_ticks);
        let iid = instance_id.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_millis(interval_ms));
            loop {
                ticker.tick().await;
                let t = ticks.fetch_add(1, Ordering::SeqCst) + 1;
                let mut guard = event_log.lock().unwrap();
                guard.push(
                    &iid,
                    "worker.heartbeat",
                    t,
                    format!("Background worker tick #{}", t),
                );
            }
        });
    }

    let state = AppState {
        pid,
        start_time_100ns,
        instance_id: instance_id.clone(),
        auth_token,
        worker_ticks,
        event_log,
        shutdown: Arc::clone(&shutdown),
    };

    let app = Router::new()
        .route("/health", get(health_handler))
        .route("/events", get(events_handler))
        .route("/shutdown", post(shutdown_handler))
        .with_state(state);

    let shutdown_signal = async move {
        shutdown.notified().await;
    };

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal)
        .await
        .expect("axum serve");

    let _ = std::fs::remove_file(&lock_path);
}
