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
        for _ in 0..10 {
            if std::fs::remove_dir_all(&self.0).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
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
    let tcp = TcpStream::connect(addr).await.unwrap();
    let uri = format!("wss://localhost:{}/ws?token={}&since={}", addr.port(), token, since);
    let _ = rustls::crypto::ring::default_provider().install_default();
    let cfg = rustls::ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(ArcVerifier::new(fp.to_string()))
        .with_no_client_auth();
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

    // 1. Reject Tailscale Funnel ingress headers across ALL routes (root + static assets + Funnel-Request) & unauth 401
    for route in ["/", "/manifest.webmanifest", "/sw.js", "/icon.svg", "/api/events"] {
        let (st_funnel, _) = https_req(
            addr,
            &fp,
            Method::GET,
            route,
            None,
            Some(("tailscale-funnel-ingress", "public.funnel.invalid")),
            vec![],
        )
        .await;
        assert_eq!(st_funnel, StatusCode::FORBIDDEN, "funnel guard failed on {route}");
    }
    let (st_freq, _) = https_req(
        addr,
        &fp,
        Method::GET,
        "/",
        None,
        Some(("tailscale-funnel-request", "1")),
        vec![],
    )
    .await;
    assert_eq!(st_freq, StatusCode::FORBIDDEN);

    let (st_unauth, _) = https_req(addr, &fp, Method::GET, "/api/events?since=0", None, None, vec![]).await;
    assert_eq!(st_unauth, StatusCode::UNAUTHORIZED);

    // 2. Pair Desktop/MacBook + Mobile/iPhone via 1-time codes; verify reuse & expiry 401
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
    let pairing_ok = st_unauth == StatusCode::UNAUTHORIZED
        && st_reuse == StatusCode::UNAUTHORIZED
        && st_exp == StatusCode::UNAUTHORIZED;

    // 3. WSS stream + CONCURRENT atomic deduplication race (tokio::join!) + conflict 409 check
    let mut ws_mac = connect_pinned_wss(addr, &fp, &mac.token, 0).await;
    let mut ws_phone = connect_pinned_wss(addr, &fp, &phone.token, 0).await;

    let cmd_id_1 = "cmd-msg-concurrent-1".to_string();
    let send_one = |tok: String, cid: String, pin: String| async move {
        https_req(
            addr,
            &pin,
            Method::POST,
            "/api/commands",
            Some(&tok),
            None,
            serde_json::to_vec(&CommandRequest {
                command_id: cid,
                kind: "send_message".into(),
                payload: "Hello from MacBook client".into(),
            })
            .unwrap(),
        )
        .await
    };
    let (ra, rb, rc, rd) = tokio::join!(
        send_one(mac.token.clone(), cmd_id_1.clone(), fp.clone()),
        send_one(mac.token.clone(), cmd_id_1.clone(), fp.clone()),
        send_one(mac.token.clone(), cmd_id_1.clone(), fp.clone()),
        send_one(mac.token.clone(), cmd_id_1.clone(), fp.clone()),
    );
    let receipts: Vec<CommandReceipt> = [ra, rb, rc, rd]
        .into_iter()
        .map(|(st, b)| {
            assert_eq!(st, StatusCode::OK);
            serde_json::from_slice(&b).unwrap()
        })
        .collect();
    let non_dups = receipts.iter().filter(|r| !r.duplicate).count();
    let dups = receipts.iter().filter(|r| r.duplicate).count();
    assert_eq!(non_dups, 1, "atomic dedup must apply exactly 1 concurrent command");
    assert_eq!(dups, 3, "other 3 concurrent retries must deduplicate cleanly");

    // Structured dedup key: ("send_message", "x:y") MUST NOT collide with ("send_message:x", "y") (`CDX-W4R2-003`)
    let (st_c1, _) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/commands",
        Some(&phone.token),
        None,
        serde_json::to_vec(&CommandRequest {
            command_id: "cmd-sep-colon".into(),
            kind: "send_message".into(),
            payload: "x:y".into(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st_c1, StatusCode::OK);
    let (st_c2, _) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/commands",
        Some(&phone.token),
        None,
        serde_json::to_vec(&CommandRequest {
            command_id: "cmd-sep-colon".into(),
            kind: "send_message:x".into(),
            payload: "y".into(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st_c2, StatusCode::CONFLICT, "different kind/payload tuple must return 409 Conflict");

    // Conflicting payload under same command_id must return 409 Conflict (`CLD-W4-008`)
    let (st_conflict, _) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/commands",
        Some(&phone.token),
        None,
        serde_json::to_vec(&CommandRequest {
            command_id: cmd_id_1.clone(),
            kind: "send_message".into(),
            payload: "DIFFERENT_PAYLOAD".into(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st_conflict, StatusCode::CONFLICT);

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
    let wss_dedup_ok = non_dups == 1
        && dups == 3
        && st_conflict == StatusCode::CONFLICT
        && st_c2 == StatusCode::CONFLICT
        && phone_saw_agent;

    // Warm Keep-Alive TLS latency measurement (separates pure HTTP RTT from TLS handshake & ADE proc us)
    let lat_connector = build_pinned_tls_connector(fp.clone());
    let lat_tcp = TcpStream::connect(addr).await.unwrap();
    let lat_tls = lat_connector
        .connect(ServerName::try_from("localhost").unwrap(), lat_tcp)
        .await
        .unwrap();
    let (mut lat_sender, lat_conn) = hyper::client::conn::http1::handshake(TokioIo::new(lat_tls))
        .await
        .unwrap();
    tokio::spawn(async move {
        let _ = lat_conn.await;
    });
    // Warm-up call
    let _ = lat_sender
        .send_request(
            Request::builder()
                .method(Method::GET)
                .uri("/api/latency")
                .header("host", format!("localhost:{}", addr.port()))
                .header("authorization", format!("Bearer {}", phone.token))
                .body(Full::new(Bytes::new()))
                .unwrap(),
        )
        .await
        .unwrap();
    let t0 = Instant::now();
    let lat_resp = lat_sender
        .send_request(
            Request::builder()
                .method(Method::GET)
                .uri("/api/latency")
                .header("host", format!("localhost:{}", addr.port()))
                .header("authorization", format!("Bearer {}", phone.token))
                .body(Full::new(Bytes::new()))
                .unwrap(),
        )
        .await
        .unwrap();
    let keepalive_rtt_ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(lat_resp.status(), StatusCode::OK);
    let b_lat = lat_resp.into_body().collect().await.unwrap().to_bytes();
    let lat_json: serde_json::Value = serde_json::from_slice(&b_lat).unwrap();
    let ade_proc_us = lat_json["ade_proc_us"].as_u64().unwrap();

    // 4. Image/Artifact upload (>2MB returns clean 413; valid PNG upload & cross-client SHA-256 sync)
    let (st_big, _) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/artifacts?name=too_big.bin",
        Some(&phone.token),
        None,
        vec![0xAA; 2 * 1024 * 1024 + 1024],
    )
    .await;
    assert_eq!(st_big, StatusCode::PAYLOAD_TOO_LARGE);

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
    let artifact_ok = st_big == StatusCode::PAYLOAD_TOO_LARGE && art.sha256 == sha256_hex(&img_bytes) && b_dl == img_bytes;

    // 5. Approval request & cross-client resolution visibility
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
    let app_id = ev_app.events.iter().find_map(|e| e.approval_id.clone()).expect("approval_id broadcast");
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
    let (_, b_mac_app) = https_req(addr, &fp, Method::GET, "/api/events?since=0", Some(&mac.token), None, vec![]).await;
    let mac_evs: EventsResponse = serde_json::from_slice(&b_mac_app).unwrap();
    let approval_ok = mac_evs.events.iter().any(|e| {
        e.kind == "approval_resolved"
            && e.approval_id.as_deref() == Some(app_id.as_str())
            && e.decision.as_deref() == Some("approved")
    });
    assert!(approval_ok);

    // 6. Live portable-pty Remote Terminal + Exclusive Controller Lease HANDOFF (`CDX-W4-004` + `CDX-W4-006`)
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
    let (st_term_ok1, _) = https_req(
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
    assert_eq!(st_term_ok1, StatusCode::OK);

    let mut pty_seen_mac = false;
    for _ in 0..20 {
        if let Ok(Some(Ok(tokio_tungstenite::tungstenite::Message::Text(t)))) =
            tokio::time::timeout(Duration::from_millis(350), ws_mac.next()).await
        {
            if t.contains("SKIFF_W4_PTY_OK") {
                pty_seen_mac = true;
                break;
            }
        }
    }
    assert!(pty_seen_mac, "live portable-pty output must stream over WSS");

    // Handoff lease to iPhone -> MacBook MUST now be blocked 403 while iPhone succeeds 200
    let (st_l2, _) = https_req(addr, &fp, Method::POST, "/api/lease/acquire", Some(&phone.token), None, vec![]).await;
    assert_eq!(st_l2, StatusCode::OK);
    let (st_mac_revoked_lease, _) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/terminal/input",
        Some(&mac.token),
        None,
        serde_json::to_vec(&TerminalInputRequest {
            input: "echo STALE_CTRL\r\n".into(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st_mac_revoked_lease, StatusCode::FORBIDDEN);
    let (st_phone_ctrl_ok, _) = https_req(
        addr,
        &fp,
        Method::POST,
        "/api/terminal/input",
        Some(&phone.token),
        None,
        serde_json::to_vec(&TerminalInputRequest {
            input: "echo SKIFF_PHONE_LEASE_OK\r\n".into(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st_phone_ctrl_ok, StatusCode::OK);
    let lease_handoff_ok = st_term_no_lease == StatusCode::FORBIDDEN
        && pty_seen_mac
        && st_mac_revoked_lease == StatusCode::FORBIDDEN
        && st_phone_ctrl_ok == StatusCode::OK;

    // 8. Immediate Device Revocation under backpressure -> assert prompt Close/EOF (`Message::Close` or `None`) + HTTP 401 (`CDX-W4R2-001` & `CLD-W4R2-003`)
    let _ = ws_mac.close(None).await;
    host.state.start_background_worker("bg-task-wave4".into()).await;
    tokio::time::sleep(Duration::from_millis(160)).await;

    // Seed backlog burst on ws_phone without draining first (tests backpressured cancellation priority)
    for i in 0..8 {
        let _ = https_req(
            addr,
            &fp,
            Method::POST,
            "/api/commands",
            Some(&mac.token),
            None,
            serde_json::to_vec(&CommandRequest {
                command_id: format!("cmd-burst-{i}"),
                kind: "send_message".into(),
                payload: format!("burst-{i}"),
            })
            .unwrap(),
        )
        .await;
    }

    let t_rev = Instant::now();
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
    let rev_elapsed = t_rev.elapsed();
    assert!(rev_elapsed < Duration::from_secs(1), "revocation stalled: {:?}", rev_elapsed);

    // Assert exact Close/EOF (NO wildcard Error accept, per `CDX-W4R2-005`)
    let ws_close_seen = matches!(
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                match ws_phone.next().await {
                    Some(Ok(tokio_tungstenite::tungstenite::Message::Close(_))) | None => return true,
                    Some(Ok(_)) => continue,
                    Some(Err(e)) => panic!("unexpected WebSocket error on revocation: {e}"),
                }
            }
        })
        .await,
        Ok(true)
    );
    assert!(ws_close_seen, "revoked device WSS stream must emit Close/EOF promptly");

    // Verify controller lease cleared (`CLD-W4R2-003`) + phone gets 401
    let (_, b_post_rev) = https_req(addr, &fp, Method::GET, "/api/events?since=0", Some(&mac.token), None, vec![]).await;
    let ev_post_rev: EventsResponse = serde_json::from_slice(&b_post_rev).unwrap();
    assert!(ev_post_rev.controller_device_id.is_none(), "revoking controller must clear lease");
    let (st_after_rev, _) = https_req(addr, &fp, Method::GET, "/api/events?since=0", Some(&phone.token), None, vec![]).await;
    assert_eq!(st_after_rev, StatusCode::UNAUTHORIZED);
    let revocation_ok = ws_close_seen && ev_post_rev.controller_device_id.is_none() && st_after_rev == StatusCode::UNAUTHORIZED;

    // 9. Cursor expiration -> since=0 AND since=2 emit snapshot_required + forced broadcast lag emits snapshot_required (`CDX-W4R2-004` & `005`)
    host.state.set_retained_floor_for_test(999).unwrap();
    let (st_snap0, b_snap0) = https_req(addr, &fp, Method::GET, "/api/events?since=0", Some(&mac.token), None, vec![]).await;
    assert_eq!(st_snap0, StatusCode::OK);
    let snap_ev0: EventsResponse = serde_json::from_slice(&b_snap0).unwrap();
    assert!(snap_ev0.snapshot_required, "since=0 below floor must require snapshot");

    let (st_snap, b_snap) = https_req(addr, &fp, Method::GET, "/api/events?since=2", Some(&mac.token), None, vec![]).await;
    assert_eq!(st_snap, StatusCode::OK);
    let snap_ev: EventsResponse = serde_json::from_slice(&b_snap).unwrap();
    assert!(snap_ev.snapshot_required);
    let snap_payload = snap_ev.snapshot.as_ref().unwrap();
    assert!(!snap_payload.approvals.is_empty(), "snapshot must carry approvals state");

    let mut ws_snap0 = connect_pinned_wss(addr, &fp, &mac.token, 0).await;
    let first_ws_msg0 = tokio::time::timeout(Duration::from_secs(2), ws_snap0.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let ws_snap0_json: serde_json::Value = match first_ws_msg0 {
        tokio_tungstenite::tungstenite::Message::Text(t) => serde_json::from_str(&t).unwrap(),
        other => panic!("expected snapshot_required on since=0, got {:?}", other),
    };
    assert_eq!(ws_snap0_json["kind"], "snapshot_required");
    let _ = ws_snap0.close(None).await;

    // Exercise RecvError::Lagged on live WSS subscriber (`CDX-W4R2-005`)
    host.state.set_retained_floor_for_test(1).unwrap();
    let mut ws_lag = connect_pinned_wss(addr, &fp, &mac.token, 99999).await;
    for k in 0..560u64 {
        let _ = host.state.events_tx.send(HostEvent {
            seq: 100000 + k,
            kind: "terminal".into(),
            role: None,
            text: Some(format!("lag-{k}")),
            approval_id: None,
            summary: None,
            decision: None,
            controller_device_id: None,
        });
    }
    let mut saw_lag_snapshot = false;
    for _ in 0..10 {
        if let Ok(Some(Ok(tokio_tungstenite::tungstenite::Message::Text(t)))) =
            tokio::time::timeout(Duration::from_millis(500), ws_lag.next()).await
        {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
                if v["kind"] == "snapshot_required" {
                    saw_lag_snapshot = true;
                    break;
                }
            }
        }
    }
    assert!(saw_lag_snapshot, "broadcast lag must trigger WSS snapshot_required frame");
    let _ = ws_lag.close(None).await;
    let cursor_snapshot_ok = snap_ev0.snapshot_required && snap_ev.snapshot_required && ws_snap0_json["kind"] == "snapshot_required" && saw_lag_snapshot;

    // 10. Acquire lease & keep an authenticated WSS socket DELIBERATELY OPEN across host.shutdown().await (`CDX-W4R2-002`)
    let _ = https_req(addr, &fp, Method::POST, "/api/lease/acquire", Some(&mac.token), None, vec![]).await;
    let mut ws_open_during_shutdown = connect_pinned_wss(addr, &fp, &mac.token, 0).await;

    let old_port = addr.port();
    drop(lat_sender);
    host.shutdown().await;
    drop(host);

    // Upgraded WebSocket deliberately left open MUST receive Close/EOF promptly from shutdown!
    let ws_shutdown_closed = matches!(
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                match ws_open_during_shutdown.next().await {
                    Some(Ok(tokio_tungstenite::tungstenite::Message::Close(_))) | None => return true,
                    Some(Ok(_)) => continue,
                    Some(Err(e)) => panic!("unexpected WS error on host shutdown: {e}"),
                }
            }
        })
        .await,
        Ok(true)
    );
    assert!(ws_shutdown_closed, "host.shutdown() must close open upgraded WebSocket connections cleanly");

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

    let (st_mac_post, b_post) = https_req(host2.addr, &fp2, Method::GET, "/api/events?since=0", Some(&mac.token), None, vec![]).await;
    assert_eq!(st_mac_post, StatusCode::OK);
    let post_evs: EventsResponse = serde_json::from_slice(&b_post).unwrap();
    let worker_persisted = post_evs.events.iter().any(|e| {
        e.text.as_deref().unwrap_or("").contains("Background worker completed task: bg-task-wave4")
    });
    let lease_persisted = post_evs.controller_device_id.as_deref() == Some(mac.device_id.as_str());
    let approval_persisted = post_evs.events.iter().any(|e| e.kind == "approval_resolved" && e.approval_id.as_deref() == Some(app_id.as_str()));

    let (st_dedup_post, b_dedup_post) = https_req(
        host2.addr,
        &fp2,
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
    assert_eq!(st_dedup_post, StatusCode::OK);
    let rec_post: CommandReceipt = serde_json::from_slice(&b_dedup_post).unwrap();

    let (st_art_post, b_art_post) = https_req(
        host2.addr,
        &fp2,
        Method::GET,
        &format!("/api/artifacts/{}", art.artifact_id),
        Some(&mac.token),
        None,
        vec![],
    )
    .await;
    assert_eq!(st_art_post, StatusCode::OK);

    let (st_phone_post, _) = https_req(host2.addr, &fp2, Method::GET, "/api/events?since=0", Some(&phone.token), None, vec![]).await;
    assert_eq!(st_phone_post, StatusCode::UNAUTHORIZED);

    let host_restart_ok = worker_persisted
        && lease_persisted
        && approval_persisted
        && rec_post.duplicate
        && b_art_post == img_bytes
        && st_phone_post == StatusCode::UNAUTHORIZED;
    assert!(host_restart_ok);

    println!(
        "SP14_WINDOWS_METRICS={}",
        serde_json::json!({
            "keepalive_rtt_ms": (keepalive_rtt_ms * 1000.0).round() / 1000.0,
            "ade_proc_us": ade_proc_us,
            "pairing_and_reuse_401_ok": pairing_ok,
            "wss_streaming_and_dedup_ok": wss_dedup_ok,
            "artifact_sha256_cross_client_ok": artifact_ok,
            "approval_sync_ok": approval_ok,
            "pty_controller_lease_enforced_ok": lease_handoff_ok,
            "device_revocation_immediate_ok": revocation_ok,
            "cursor_snapshot_fallback_ok": cursor_snapshot_ok,
            "host_restart_persistence_ok": host_restart_ok
        })
    );

    host2.shutdown().await;
    drop(host2);
    // Explicitly assert temp directory deletion succeeds (never swallow cleanup error, per `CDX-W4R2-005`)
    let dir_path = dir_guard.path().clone();
    drop(dir_guard);
    assert!(!dir_path.exists(), "temp folder {} must be deleted cleanly", dir_path.display());
}
