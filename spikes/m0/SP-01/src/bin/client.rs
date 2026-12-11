use sp01_independent_runtime::{inspect_lock, EventsPage, HealthResponse, LockStatus};
use std::path::PathBuf;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

async fn http_request(
    addr: &str,
    method: &str,
    path: &str,
    token: Option<&str>,
) -> Result<(u16, String), String> {
    let mut stream = TcpStream::connect(addr)
        .await
        .map_err(|e| format!("connect error: {}", e))?;

    let mut req = format!(
        "{} {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n",
        method, path, addr
    );
    if let Some(tok) = token {
        req.push_str(&format!("Authorization: Bearer {}\r\n", tok));
    }
    if method == "POST" {
        req.push_str("Content-Length: 0\r\n");
    }
    req.push_str("\r\n");

    stream
        .write_all(req.as_bytes())
        .await
        .map_err(|e| format!("write error: {}", e))?;

    let mut buf = Vec::new();
    stream
        .read_to_end(&mut buf)
        .await
        .map_err(|e| format!("read error: {}", e))?;

    let raw = String::from_utf8_lossy(&buf).to_string();
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
    let status = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);

    Ok((status, body.to_string()))
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut lock_path = PathBuf::from("runtime.lock.json");
    let mut after_seq: u64 = 0;
    let mut poll_count: u32 = 1;
    let mut shutdown_after = false;
    let mut test_unauth = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--lock-file" if i + 1 < args.len() => {
                lock_path = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--after-seq" if i + 1 < args.len() => {
                after_seq = args[i + 1].parse().unwrap_or(0);
                i += 2;
            }
            "--poll-count" if i + 1 < args.len() => {
                poll_count = args[i + 1].parse().unwrap_or(1);
                i += 2;
            }
            "--shutdown" => {
                shutdown_after = true;
                i += 1;
            }
            "--test-unauth" => {
                test_unauth = true;
                i += 1;
            }
            _ => i += 1,
        }
    }

    let record = match inspect_lock(&lock_path) {
        Ok(LockStatus::LiveMatch(r)) => r,
        other => {
            eprintln!("CLIENT_ERROR: no live runtime ({:?})", other);
            std::process::exit(1);
        }
    };

    if test_unauth {
        let (code, _) = http_request(&record.ipc_addr, "GET", "/health", Some("wrong-token"))
            .await
            .expect("unauth req");
        println!("UNAUTH_CHECK_STATUS={}", code);
        assert_eq!(code, 401, "expected 401 for wrong token");
    }

    let (status, body) = http_request(
        &record.ipc_addr,
        "GET",
        "/health",
        Some(&record.auth_token),
    )
    .await
    .expect("health");
    assert_eq!(status, 200);
    let health: HealthResponse = serde_json::from_str(&body).expect("parse health");
    println!(
        "HEALTH pid={} start={} instance_id={} ticks={} retained={} earliest={} latest={}",
        health.pid,
        health.process_start_time_100ns,
        health.runtime_instance_id,
        health.worker_ticks,
        health.total_retained_events,
        health.earliest_retained_seq,
        health.latest_seq
    );

    let mut cursor = after_seq;
    for _ in 0..poll_count {
        let path = format!("/events?after_seq={}&limit=500", cursor);
        let (st, ev_body) = http_request(&record.ipc_addr, "GET", &path, Some(&record.auth_token))
            .await
            .expect("events");
        assert_eq!(st, 200);
        let page: EventsPage = serde_json::from_str(&ev_body).expect("parse events page");
        if page.truncated {
            println!(
                "TRUNCATED_CURSOR requested_after={} earliest_retained={} latest={}",
                cursor, page.earliest_retained_seq, page.latest_seq
            );
        }
        for ev in page.events {
            cursor = ev.seq;
            println!(
                "EVENT seq={} kind={} tick={} instance_id={}",
                ev.seq, ev.kind, ev.worker_tick, ev.runtime_instance_id
            );
        }
        if poll_count > 1 {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        }
    }
    println!("LAST_SEQ={}", cursor);

    if shutdown_after {
        let (st, body) = http_request(
            &record.ipc_addr,
            "POST",
            "/shutdown",
            Some(&record.auth_token),
        )
        .await
        .expect("shutdown");
        println!("SHUTDOWN status={} body={}", st, body);
    }
}
