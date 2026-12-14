use sp14_cross_device::{RemoteBindPolicy, RunningSp14Host};
use std::net::IpAddr;
use std::path::PathBuf;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut remote_ip: Option<IpAddr> = None;
    let mut port: u16 = 8443;
    let mut data_dir = std::env::temp_dir().join(format!("skiff-sp14-host-{}", std::process::id()));
    let mut extra_sans: Vec<String> = Vec::new();
    let mut pair_count: usize = 3;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--remote-bind" if i + 1 < args.len() => {
                remote_ip = Some(args[i + 1].parse().expect("valid bind IP"));
                i += 2;
            }
            "--port" if i + 1 < args.len() => {
                port = args[i + 1].parse().expect("valid port");
                i += 2;
            }
            "--data-dir" if i + 1 < args.len() => {
                data_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--san" if i + 1 < args.len() => {
                extra_sans.push(args[i + 1].clone());
                i += 2;
            }
            "--pair-count" if i + 1 < args.len() => {
                pair_count = args[i + 1].parse().unwrap_or(3).max(1);
                i += 2;
            }
            "--help" | "-h" => {
                println!("Usage: sp14_host [--remote-bind <PRIVATE_OR_TAILNET_IP>] [--port <PORT>] [--data-dir <DIR>] [--san <HOST>] [--pair-count <N>]");
                return;
            }
            other => {
                eprintln!("Unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }

    let policy = match remote_ip {
        Some(bind_ip) => RemoteBindPolicy::ExplicitRemoteOptIn { bind_ip },
        None => RemoteBindPolicy::LocalLoopbackOnly,
    };

    let mut host = RunningSp14Host::start(policy, false, port, &data_dir, extra_sans)
        .await
        .expect("start sp14_host");

    let cert_pem_hint = data_dir.join("sp14-disposable-cert.der");
    let _ = std::fs::write(&cert_pem_hint, &host.cert_der);

    println!("============================================================");
    println!("Skiff SP-14 Cross-Device Host Listening: https://{}", host.addr);
    println!("Disposable Cert SHA-256 Pin: {}", host.cert_fingerprint_sha256);
    println!("Disposable Cert DER Path:    {}", cert_pem_hint.display());
    println!("Public Funnel Exposure:      DISABLED (enforced)");
    println!("------------------------------------------------------------");
    for idx in 1..=pair_count {
        let code = host
            .state
            .create_pairing_code(3_600_000)
            .expect("create pairing code");
        println!("One-Time Pairing Code #{idx}: {code}");
    }
    println!("============================================================");
    println!("Press Ctrl+C to stop host cleanly.");

    let _ = tokio::signal::ctrl_c().await;
    host.shutdown().await;
    println!("SP14 Host stopped cleanly.");
}
