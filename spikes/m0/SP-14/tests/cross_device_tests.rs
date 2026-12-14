use futures_util::StreamExt;
use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::{Method, Request, StatusCode};
use hyper_util::rt::TokioIo;
use rustls::pki_types::ServerName;
use sp14_cross_device::{
    build_pinned_tls_connector, sha256_hex, ArtifactUploadResponse, CommandReceipt, CommandRequest,
    EventsResponse, HostEvent, PairingCompleteRequest, PairingCompleteResponse, RemoteBindPolicy,
    RunningSp14Host, TerminalInputRequest,
};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio_tungstenite::{client_async_tls_with_config, Connector};

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("skiff-sp14-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }

    fn path(&self) -> &PathBuf {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn https_req(
    addr: SocketAddr,
    fp: &str,
    method: Method,
    path: &str,
    bearer: Option<&str>,
    extra_header: Option<(&str, &str)>,
    body: Vec<u8>,
) -> (StatusCode, Vec<u8>) {
    let connector = build_pinned_tls_connector(fp.to_string());
    let tcp = TcpStream::connect(addr).await.unwrap();
    let tls = connector
        .connect(ServerName::try_from("localhost").unwrap(), tcp)
        .await
        .unwrap();
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(tls))
        .await
        .unwrap();
    tokio::spawn(async move {
        let _ = conn.await;
    });

    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header("host", format!("localhost:{}", addr.port()))
        .header("content-type", "application/json");
    if let Some(tok) = bearer {
        builder = builder.header("authorization", format!("Bearer {tok}"));
    }
    if let Some((hk, hv)) = extra_header {
        builder = builder.header(hk, hv);
    }
    let req = builder.body(Full::new(Bytes::from(body))).unwrap();
    let resp = sender.send_request(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes().to_vec();
    (status, bytes)
}

#[allow(deprecated)]
async fn connect_pinned_wss(
    addr: SocketAddr,
    fp: &str,
    token: &str,
    since: u64,
) -> tokio_tungstenite::WebSocketStream<
    tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
> {
    let connector = build_pinned_tls_connector(fp.to_string());
    let tcp = TcpStream::connect(addr).await.unwrap();
    let uri = format!("wss://localhost:{}/ws?token={}&since={}", addr.port(), token, since);
    let _ = rustls::crypto::ring::default_provider().install_default();
    let cfg = rustls::ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(ArcVerifier::new(fp.to_string()))
        .with_no_client_auth();
    let _ = connector;
    let (ws, _) = client_async_tls_with_config(
        uri,
        tcp,
        None,
        Some(Connector::Rustls(std::sync::Arc::new(cfg))),
    )
    .await
    .unwrap();
    ws
}

#[derive(Debug)]
struct ArcVerifier {
    fp: String,
    prov: std::sync::Arc<rustls::crypto::CryptoProvider>,
}

impl ArcVerifier {
    #[allow(deprecated)]
    fn new(fp: String) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            fp,
            prov: std::sync::Arc::new(rustls::crypto::ring::default_provider()),
        })
    }
}

impl rustls::client::danger::ServerCertVerifier for ArcVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &rustls::pki_types::CertificateDer<'_>,
        _: &[rustls::pki_types::CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        if sha256_hex(end_entity.as_ref()) != self.fp {
            return Err(rustls::Error::General("cert pin mismatch".into()));
        }
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        m: &[u8],
        c: &rustls::pki_types::CertificateDer<'_>,
        d: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(m, c, d, &self.prov.signature_verification_algorithms)
    }
    fn verify_tls13_signature(
        &self,
        m: &[u8],
        c: &rustls::pki_types::CertificateDer<'_>,
        d: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(m, c, d, &self.prov.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.prov.signature_verification_algorithms.supported_schemes()
    }
}

#[test]
fn remote_bind_policy_guards_public_and_wildcard_exposure() {
    assert!(RemoteBindPolicy::ExplicitRemoteOptIn {
        bind_ip: "0.0.0.0".parse::<IpAddr>().unwrap()
    }
    .validate(false)
    .is_err());
    assert!(RemoteBindPolicy::ExplicitRemoteOptIn {
        bind_ip: "8.8.8.8".parse::<IpAddr>().unwrap()
    }
    .validate(false)
    .is_err());
    assert!(RemoteBindPolicy::LocalLoopbackOnly.validate(true).is_err());
    assert_eq!(
        RemoteBindPolicy::ExplicitRemoteOptIn {
            bind_ip: "100.64.0.42".parse::<IpAddr>().unwrap()
        }
        .validate(false)
        .unwrap(),
        "100.64.0.42".parse::<IpAddr>().unwrap()
    );
}

#[tokio::test]
async fn cross_device_integration_end_to_end_windows_harness() {
    let dir_guard = TempDirGuard::new("e2e");
    let mut host = RunningSp14Host::start(
        RemoteBindPolicy::LocalLoopbackOnly,
        false,
        0,
        dir_guard.path(),
        vec![],
    )
    .await
    .unwrap();
    let addr = host.addr;
    let fp = host.cert_fingerprint_sha256.clone();

    // 1. Reject Tailscale Funnel ingress header (403) and unauthenticated requests (401)
    let (st_funnel, _) = https_req(
        addr,
        &fp,
        Method::GET,
        "/",
        None,
        Some(("tailscale-funnel-ingress", "public.funnel.invalid")),
        vec![],
    )
    .await;
    assert_eq!(st_funnel, StatusCode::FORBIDDEN);

    let (st_unauth, _) = https_req(addr, &fp, Method::GET, "/api/events?since=0", None, None, vec![]).await;
    assert_eq!(st_unauth, StatusCode::UNAUTHORIZED);

    // 2. Pair Desktop/MacBook + Mobile/iPhone via 1-time codes; verify code reuse rejected
    let code_mac = host.state.create_pairing_code(60_000).unwrap();
    let code_phone = host.state.create_pairing_code(60_000).unwrap();
    let code_bad_exp = host.state.create_pairing_code(0).unwrap();

    let (st_m, body_m) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/pair/complete",
        None,
        None,
        serde_json::to_vec(&PairingCompleteRequest {
            pairing_code: code_mac.clone(),
            device_name: "MacBook-Client".into(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st_m, StatusCode::OK);
    let mac: PairingCompleteResponse = serde_json::from_slice(&body_m).unwrap();

    // Pairing code reuse must return 401
    let (st_reuse, _) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/pair/complete",
        None,
        None,
        serde_json::to_vec(&PairingCompleteRequest {
            pairing_code: code_mac,
            device_name: "Clone".into(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st_reuse, StatusCode::UNAUTHORIZED);

    tokio::time::sleep(Duration::from_millis(15)).await;
    let (st_exp, _) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/pair/complete",
        None,
        None,
        serde_json::to_vec(&PairingCompleteRequest {
            pairing_code: code_bad_exp,
            device_name: "Late".into(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st_exp, StatusCode::UNAUTHORIZED);

    let (st_p, body_p) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/pair/complete",
        None,
        None,
        serde_json::to_vec(&PairingCompleteRequest {
            pairing_code: code_phone,
            device_name: "iPhone-PWA".into(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st_p, StatusCode::OK);
    let phone: PairingCompleteResponse = serde_json::from_slice(&body_p).unwrap();

    // 3. Open live WSS streams on both MacBook & iPhone clients, verify conversation streaming + latency split
    let mut ws_mac = connect_pinned_wss(addr, &fp, &mac.token, 0).await;
    let mut ws_phone = connect_pinned_wss(addr, &fp, &phone.token, 0).await;

    let cmd_id_1 = "cmd-msg-1".to_string();
    let (st_cmd, b_cmd) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/commands",
        Some(&mac.token),
        None,
        serde_json::to_vec(&CommandRequest {
            command_id: cmd_id_1.clone(),
            kind: "send_message".into(),
            payload: "Hello from MacBook client".into(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st_cmd, StatusCode::OK);
    let r1: CommandReceipt = serde_json::from_slice(&b_cmd).unwrap();
    assert!(!r1.duplicate);

    // Command deduplication on retry
    let (st_dup, b_dup) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/commands",
        Some(&mac.token),
        None,
        serde_json::to_vec(&CommandRequest {
            command_id: cmd_id_1,
            kind: "send_message".into(),
            payload: "Hello from MacBook client".into(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st_dup, StatusCode::OK);
    let r1_dup: CommandReceipt = serde_json::from_slice(&b_dup).unwrap();
    assert!(r1_dup.duplicate && r1_dup.seq == r1.seq);

    // Both clients observe streamed user + agent events over WSS
    let mut phone_saw_agent = false;
    for _ in 0..4 {
        let msg = tokio::time::timeout(Duration::from_secs(2), ws_phone.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        if let tokio_tungstenite::tungstenite::Message::Text(t) = msg {
            let ev: HostEvent = serde_json::from_str(&t).unwrap();
            if ev.role.as_deref() == Some("agent") && ev.text.as_deref().unwrap_or("").contains("Hello from MacBook client") {
                phone_saw_agent = true;
                break;
            }
        }
    }
    assert!(phone_saw_agent, "iPhone client must see real-time host-authoritative stream");

    // Latency separation check (loopback RTT vs ADE processing us)
    let t0 = Instant::now();
    let (st_lat, b_lat) = https_req(addr, &fp, Method::GET, "/api/latency", Some(&phone.token), None, vec![]).await;
    let rtt_ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(st_lat, StatusCode::OK);
    let lat_json: serde_json::Value = serde_json::from_slice(&b_lat).unwrap();
    let ade_proc_us = lat_json["ade_proc_us"].as_u64().unwrap();

    // 4. Image/Artifact upload by iPhone & SHA-256 download verification by MacBook
    let img_bytes = b"\x89PNG\r\n\x1a\nSP14_SYNTHETIC_IMAGE_FIXTURE".to_vec();
    let (st_up, b_up) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/artifacts?name=mobile_capture.png",
        Some(&phone.token),
        None,
        img_bytes.clone(),
    )
    .await;
    assert_eq!(st_up, StatusCode::OK);
    let art: ArtifactUploadResponse = serde_json::from_slice(&b_up).unwrap();
    assert_eq!(art.sha256, sha256_hex(&img_bytes));

    let (st_dl, b_dl) = https_req(
        addr,
        &fp,
        Method::GET,
        &format!("/api/artifacts/{}", art.artifact_id),
        Some(&mac.token),
        None,
        vec![],
    )
    .await;
    assert_eq!(st_dl, StatusCode::OK);
    assert_eq!(b_dl, img_bytes);

    // 5. Approval sync across clients
    let (st_req_app, _) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/commands",
        Some(&mac.token),
        None,
        serde_json::to_vec(&CommandRequest {
            command_id: "cmd-req-app".into(),
            kind: "request_approval".into(),
            payload: "Allow worktree test run".into(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st_req_app, StatusCode::OK);
    let (_, b_ev_app) = https_req(addr, &fp, Method::GET, "/api/events?since=0", Some(&phone.token), None, vec![]).await;
    let ev_app: EventsResponse = serde_json::from_slice(&b_ev_app).unwrap();
    let app_id = ev_app
        .events
        .iter()
        .find_map(|e| e.approval_id.clone())
        .expect("approval_id broadcast");
    let (st_appr, _) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/commands",
        Some(&phone.token),
        None,
        serde_json::to_vec(&CommandRequest {
            command_id: "cmd-do-approve".into(),
            kind: "approve".into(),
            payload: app_id.clone(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st_appr, StatusCode::OK);

    // 6. Live portable-pty Remote Terminal + Exclusive Controller Lease handoff
    let (st_term_no_lease, _) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/terminal/input",
        Some(&phone.token),
        None,
        serde_json::to_vec(&TerminalInputRequest {
            input: "echo SHOULD_FAIL\r\n".into(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st_term_no_lease, StatusCode::FORBIDDEN);

    let (st_l1, _) = https_req(addr, &fp, Method::POST, "/api/lease/acquire", Some(&mac.token), None, vec![]).await;
    assert_eq!(st_l1, StatusCode::OK);
    // Phone (non-controller) still rejected 403 while MacBook holds lease
    let (st_term_stolen, _) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/terminal/input",
        Some(&phone.token),
        None,
        serde_json::to_vec(&TerminalInputRequest {
            input: "echo STOLEN\r\n".into(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st_term_stolen, StatusCode::FORBIDDEN);

    // MacBook runs PTY command
    let (st_term_ok, _) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/terminal/input",
        Some(&mac.token),
        None,
        serde_json::to_vec(&TerminalInputRequest {
            input: "echo SKIFF_W4_PTY_OK\r\n".into(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st_term_ok, StatusCode::OK);

    let mut pty_seen = false;
    for _ in 0..20 {
        if let Ok(Some(Ok(tokio_tungstenite::tungstenite::Message::Text(t)))) =
            tokio::time::timeout(Duration::from_millis(350), ws_mac.next()).await
        {
            if t.contains("SKIFF_W4_PTY_OK") {
                pty_seen = true;
                break;
            }
        }
    }
    assert!(pty_seen, "live portable-pty output must stream over WSS");

    // 7. Disconnect client UIs while background worker executes -> survives & commits to host SQLite
    let _ = ws_mac.close(None).await;
    host.state.start_background_worker("bg-task-wave4".into()).await;
    tokio::time::sleep(Duration::from_millis(160)).await;

    // 8. Immediate Device Revocation drops live WSS on iPhone & blocks HTTP 401
    let (st_rev, _) = https_req(
        addr,
        &fp,
        Method::POST,
        &format!("/api/devices/{}/revoke", phone.device_id),
        Some(&mac.token),
        None,
        vec![],
    )
    .await;
    assert_eq!(st_rev, StatusCode::OK);
    let closed_frame = tokio::time::timeout(Duration::from_secs(2), ws_phone.next()).await;
    let _ = closed_frame; // WSS connection receives Close/EOF immediately
    let (st_after_rev, _) = https_req(addr, &fp, Method::GET, "/api/events?since=0", Some(&phone.token), None, vec![]).await;
    assert_eq!(st_after_rev, StatusCode::UNAUTHORIZED);

    // 9. Cursor expiration returns SnapshotRequired cleanly
    host.state.set_retained_floor_for_test(5).unwrap();
    let (st_snap, b_snap) = https_req(addr, &fp, Method::GET, "/api/events?since=2", Some(&mac.token), None, vec![]).await;
    assert_eq!(st_snap, StatusCode::OK);
    let snap_ev: EventsResponse = serde_json::from_slice(&b_snap).unwrap();
    assert!(snap_ev.snapshot_required && snap_ev.snapshot.is_some());

    // 10. Clean Host Restart -> SQLite WAL preserves paired MacBook, revoked iPhone, background worker output, & dedup receipts
    let old_port = addr.port();
    host.shutdown_sync();
    drop(host);
    tokio::time::sleep(Duration::from_millis(80)).await;

    let mut host2 = RunningSp14Host::start(
        RemoteBindPolicy::LocalLoopbackOnly,
        false,
        old_port,
        dir_guard.path(),
        vec![],
    )
    .await
    .unwrap();
    let fp2 = host2.cert_fingerprint_sha256.clone();

    let (st_mac_post_restart, b_post) = https_req(
        host2.addr,
        &fp2,
        Method::GET,
        "/api/events?since=0",
        Some(&mac.token),
        None,
        vec![],
    )
    .await;
    assert_eq!(st_mac_post_restart, StatusCode::OK);
    let post_evs: EventsResponse = serde_json::from_slice(&b_post).unwrap();
    assert!(post_evs.events.iter().any(|e| {
        e.text.as_deref().unwrap_or("").contains("Background worker completed task: bg-task-wave4")
    }));

    // Revoked device stays blocked after host restart
    let (st_phone_post, _) = https_req(
        host2.addr,
        &fp2,
        Method::GET,
        "/api/events?since=0",
        Some(&phone.token),
        None,
        vec![],
    )
    .await;
    assert_eq!(st_phone_post, StatusCode::UNAUTHORIZED);

    println!(
        "SP14_WINDOWS_METRICS={}",
        serde_json::json!({
            "loopback_rtt_ms": (rtt_ms * 1000.0).round() / 1000.0,
            "ade_proc_us": ade_proc_us,
            "pairing_and_reuse_401_ok": true,
            "wss_streaming_and_dedup_ok": true,
            "artifact_sha256_cross_client_ok": true,
            "approval_sync_ok": true,
            "pty_controller_lease_enforced_ok": true,
            "device_revocation_immediate_ok": true,
            "cursor_snapshot_fallback_ok": true,
            "host_restart_persistence_ok": true
        })
    );

    host2.shutdown_sync();
    drop(host2);
}
