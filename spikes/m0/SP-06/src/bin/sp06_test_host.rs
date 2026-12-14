use sp06_remote_protocol::{DeviceRole, RemoteBindPolicy, RunningHttpsServer};
use std::collections::HashMap;
use std::path::PathBuf;

fn content_type_for(path: &str) -> String {
    if path.ends_with(".html") {
        "text/html; charset=utf-8".into()
    } else if path.ends_with(".js") || path.ends_with(".mjs") {
        "application/javascript; charset=utf-8".into()
    } else if path.ends_with(".css") {
        "text/css; charset=utf-8".into()
    } else if path.ends_with(".webmanifest") || path.ends_with(".json") {
        "application/manifest+json; charset=utf-8".into()
    } else if path.ends_with(".svg") {
        "image/svg+xml".into()
    } else if path.ends_with(".png") {
        "image/png".into()
    } else {
        "application/octet-stream".into()
    }
}

fn load_static_dir(dir: &PathBuf) -> HashMap<String, (String, Vec<u8>)> {
    let mut map = HashMap::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                    if let Ok(bytes) = std::fs::read(&p) {
                        map.insert(name.to_string(), (content_type_for(name), bytes));
                    }
                }
            }
        }
    }
    map
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut static_dir: Option<PathBuf> = None;
    let mut enable_remote = false;
    let mut port: u16 = 0;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--static-dir" if i + 1 < args.len() => {
                static_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--enable-remote" => {
                enable_remote = true;
                i += 1;
            }
            "--port" if i + 1 < args.len() => {
                port = args[i + 1].parse().unwrap_or(0);
                i += 2;
            }
            _ => i += 1,
        }
    }

    let policy = if enable_remote {
        RemoteBindPolicy::ExplicitRemoteOptIn {
            bind_ip: "127.0.0.1".parse().unwrap(),
        }
    } else {
        RemoteBindPolicy::LocalLoopbackOnly
    };
    let static_files = static_dir.as_ref().map(load_static_dir);
    let server = RunningHttpsServer::start(policy, false, port, static_files)
        .await
        .expect("start SP-06 test host");

    let ticket = server
        .state
        .issue_pairing_ticket(DeviceRole::BotTask, 300_000, true)
        .await;
    let full_ticket = server
        .state
        .issue_pairing_ticket(DeviceRole::Full, 300_000, true)
        .await;

    let ready = serde_json::json!({
        "url": format!("https://127.0.0.1:{}", server.addr.port()),
        "ws_url": format!("wss://127.0.0.1:{}/ws", server.addr.port()),
        "port": server.addr.port(),
        "host_id": server.state.host_id,
        "cert_fingerprint_sha256": server.cert_fingerprint_sha256,
        "bot_pairing_code": ticket.pairing_code,
        "full_pairing_code": full_ticket.pairing_code
    });
    println!("READY_JSON={}", ready);
    tokio::signal::ctrl_c().await.ok();
}
