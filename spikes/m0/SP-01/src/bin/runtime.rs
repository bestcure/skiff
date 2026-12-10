use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use sp01_independent_runtime::{
    inspect_lock, now_epoch_ms, query_process_start_time_100ns, write_lock_atomic, HealthResponse,
    LockStatus, RuntimeEvent, RuntimeLockRecord,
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
    events: Arc<Mutex<Vec<RuntimeEvent>>>,
    shutdown: Arc<Notify>,
}

#[derive(Deserialize)]
struct EventsQuery {
    after_seq: Option<u64>,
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
    let total_events = state.events.lock().unwrap().len();
    Ok(Json(HealthResponse {
        pid: state.pid,
        process_start_time_100ns: state.start_time_100ns,
        runtime_instance_id: state.instance_id.clone(),
        worker_ticks: state.worker_ticks.load(Ordering::SeqCst),
        total_events,
    }))
}

async fn events_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<EventsQuery>,
) -> Result<Json<Vec<RuntimeEvent>>, StatusCode> {
    if !check_auth(&headers, &state.auth_token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let after = q.after_seq.unwrap_or(0);
    let guard = state.events.lock().unwrap();
    let list: Vec<RuntimeEvent> = guard.iter().filter(|e| e.seq > after).cloned().collect();
    Ok(Json(list))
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

fn spawn_detached_child(lock_path: &PathBuf, interval_ms: u64) -> std::io::Result<u32> {
    let exe = std::env::current_exe()?;
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--lock-file")
        .arg(lock_path)
        .arg("--worker-interval-ms")
        .arg(interval_ms.to_string())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x00000008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x00000200;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }

    let child = cmd.spawn()?;
    Ok(child.id())
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut lock_path = PathBuf::from("runtime.lock.json");
    let mut detached = false;
    let mut interval_ms: u64 = 250;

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
            "--detached" => {
                detached = true;
                i += 1;
            }
            _ => {
                i += 1;
            }
        }
    }

    match inspect_lock(&lock_path) {
        Ok(LockStatus::LiveMatch(existing)) => {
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
            eprintln!("WARN: lock inspect error: {}", e);
            let _ = std::fs::remove_file(&lock_path);
        }
    }

    if detached {
        let child_pid = spawn_detached_child(&lock_path, interval_ms).expect("spawn detached");
        // Wait up to 5s for lock file to appear with child_pid
        for _ in 0..50 {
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

    let lock_record = RuntimeLockRecord {
        pid,
        process_start_time_100ns: start_time_100ns,
        runtime_instance_id: instance_id.clone(),
        ipc_addr: addr.clone(),
        auth_token: auth_token.clone(),
        started_at_epoch_ms: now_epoch_ms(),
    };
    write_lock_atomic(&lock_path, &lock_record).expect("write lock");

    let events = Arc::new(Mutex::new(vec![RuntimeEvent {
        seq: 1,
        runtime_instance_id: instance_id.clone(),
        kind: "runtime.started".to_string(),
        worker_tick: 0,
        message: format!("Runtime {} started on pid {}", instance_id, pid),
        timestamp_ms: now_epoch_ms(),
    }]));
    let worker_ticks = Arc::new(AtomicU64::new(0));
    let shutdown = Arc::new(Notify::new());

    // Background worker independent of any UI client connection
    {
        let events = Arc::clone(&events);
        let ticks = Arc::clone(&worker_ticks);
        let iid = instance_id.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_millis(interval_ms));
            loop {
                ticker.tick().await;
                let t = ticks.fetch_add(1, Ordering::SeqCst) + 1;
                let mut guard = events.lock().unwrap();
                let next_seq = (guard.len() as u64) + 1;
                guard.push(RuntimeEvent {
                    seq: next_seq,
                    runtime_instance_id: iid.clone(),
                    kind: "worker.heartbeat".to_string(),
                    worker_tick: t,
                    message: format!("Background worker tick #{}", t),
                    timestamp_ms: now_epoch_ms(),
                });
                if guard.len() > 10_000 {
                    guard.drain(0..1000);
                }
            }
        });
    }

    let state = AppState {
        pid,
        start_time_100ns,
        instance_id: instance_id.clone(),
        auth_token,
        worker_ticks,
        events,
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
