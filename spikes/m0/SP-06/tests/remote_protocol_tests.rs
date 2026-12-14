use futures_util::StreamExt;
use hyper::body::Bytes;
use hyper::{Method, Request};
use hyper_util::rt::TokioIo;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::server::{ClientHello, ResolvesServerCert};
use rustls::sign::CertifiedKey;
use rustls::{ClientConfig, DigitallySignedStruct, Error as RustlsError, ServerConfig, SignatureScheme};
use sha2::{Digest, Sha256};
use sp06_remote_protocol::{
    CommandEnvelope, CommandReceipt, DeviceRole, PairingCompleteRequest, PairingCompleteResponse,
    RemoteBindPolicy, RunningHttpsServer, ServerWsFrame, PROTOCOL_VERSION,
};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_tungstenite::client_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as WsMsg;

#[derive(Debug)]
struct RogueCertResolver(Arc<CertifiedKey>);
impl ResolvesServerCert for RogueCertResolver {
    fn resolve(&self, _client_hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        Some(self.0.clone())
    }
}

#[derive(Debug)]
struct PinnedCertVerifier {
    expected_sha256: String,
}

impl ServerCertVerifier for PinnedCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, RustlsError> {
        let mut hasher = Sha256::new();
        hasher.update(end_entity.as_ref());
        let actual = format!("{:x}", hasher.finalize());
        if actual == self.expected_sha256 {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(RustlsError::General("Host certificate fingerprint mismatch".into()))
        }
    }

    #[allow(deprecated)]
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        let provider = rustls::crypto::ring::default_provider();
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &provider.signature_verification_algorithms,
        )
    }

    #[allow(deprecated)]
    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        let provider = rustls::crypto::ring::default_provider();
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &provider.signature_verification_algorithms,
        )
    }

    #[allow(deprecated)]
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        rustls::crypto::ring::default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[allow(deprecated)]
fn tls_connector_for(expected_sha256: String) -> TlsConnector {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let cfg = ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(PinnedCertVerifier { expected_sha256 }))
        .with_no_client_auth();
    TlsConnector::from(Arc::new(cfg))
}

async fn https_request(
    addr: SocketAddr,
    fp: &str,
    method: Method,
    path: &str,
    headers: &[(&str, &str)],
    body: Vec<u8>,
) -> (u16, Vec<u8>) {
    let tcp = TcpStream::connect(addr).await.unwrap();
    let connector = tls_connector_for(fp.to_string());
    let server_name = ServerName::try_from("localhost").unwrap();
    let tls = connector.connect(server_name, tcp).await.unwrap();
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(tls))
        .await
        .unwrap();
    tokio::spawn(async move {
        let _ = conn.await;
    });

    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header("host", format!("127.0.0.1:{}", addr.port()))
        .header("content-type", "application/json");
    for (k, v) in headers {
        builder = builder.header(*k, *v);
    }
    let req = builder
        .body(http_body_util::Full::new(Bytes::from(body)))
        .unwrap();
    let resp = sender.send_request(req).await.unwrap();
    let status = resp.status().as_u16();
    use http_body_util::BodyExt;
    let collected = resp.into_body().collect().await.unwrap().to_bytes();
    (status, collected.to_vec())
}

async fn wss_connect(
    addr: SocketAddr,
    fp: &str,
    path_and_query: &str,
    bearer_token: Option<&str>,
) -> Result<
    tokio_tungstenite::WebSocketStream<tokio_rustls::client::TlsStream<TcpStream>>,
    String,
> {
    let tcp = TcpStream::connect(addr).await.map_err(|e| e.to_string())?;
    let connector = tls_connector_for(fp.to_string());
    let server_name = ServerName::try_from("localhost").unwrap();
    let tls = connector
        .connect(server_name, tcp)
        .await
        .map_err(|e| e.to_string())?;
    let url = format!("wss://127.0.0.1:{}{}", addr.port(), path_and_query);
    let mut req = url.into_client_request().unwrap();
    if let Some(tok) = bearer_token {
        req.headers_mut()
            .insert("Authorization", format!("Bearer {tok}").parse().unwrap());
    }
    match client_async(req, tls).await {
        Ok((ws, _resp)) => Ok(ws),
        Err(e) => Err(format!("{e}")),
    }
}

#[tokio::test]
async fn bind_policy_and_tailnet_auth_isolation() {
    // Public internet, globally routable IP, wildcard 0.0.0.0 & Funnel strictly denied by policy
    assert!(RemoteBindPolicy::LocalLoopbackOnly.validate(true).is_err());
    assert!(RemoteBindPolicy::ExplicitRemoteOptIn {
        bind_ip: "0.0.0.0".parse::<IpAddr>().unwrap(),
    }
    .validate(false)
    .is_err());
    assert!(RemoteBindPolicy::ExplicitRemoteOptIn {
        bind_ip: "8.8.8.8".parse::<IpAddr>().unwrap(),
    }
    .validate(false)
    .is_err());
    assert!(RemoteBindPolicy::ExplicitRemoteOptIn {
        bind_ip: "100.64.10.2".parse::<IpAddr>().unwrap(),
    }
    .validate(false)
    .is_ok());
    assert!(RemoteBindPolicy::ExplicitRemoteOptIn {
        bind_ip: "127.0.0.1".parse::<IpAddr>().unwrap(),
    }
    .validate(false)
    .is_ok());

    let srv = RunningHttpsServer::start(RemoteBindPolicy::LocalLoopbackOnly, false, 0, None)
        .await
        .unwrap();
    let fp = &srv.cert_fingerprint_sha256;

    // 0. Over-the-wire TLS handshake signature verification (`CDX-W3R2-003` + `CLD-W3R2-001`):
    //    Connect via TlsConnector directly (not wss_connect) and assert cryptographic BadSignature failure,
    //    plus verify matching-key control succeeds on srv.addr.
    let rogue_key_pair = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    #[allow(deprecated)]
    let wrong_signing_key = rustls::crypto::ring::sign::any_supported_type(
        &PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(rogue_key_pair.key_pair.serialize_der())),
    )
    .unwrap();
    let rogue_ck = Arc::new(CertifiedKey::new(
        vec![CertificateDer::from(srv.cert_der.clone())],
        wrong_signing_key,
    ));
    #[allow(deprecated)]
    let rogue_srv_cfg = ServerConfig::builder()
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(RogueCertResolver(rogue_ck)));
    let rogue_acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(rogue_srv_cfg));
    let rogue_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let rogue_addr = rogue_listener.local_addr().unwrap();
    let rogue_task = tokio::spawn(async move {
        if let Ok((sock, _)) = rogue_listener.accept().await {
            let _ = rogue_acceptor.accept(sock).await;
        }
    });
    let rogue_tcp = TcpStream::connect(rogue_addr).await.unwrap();
    let rogue_tls_err = tls_connector_for(fp.to_string())
        .connect(ServerName::try_from("localhost").unwrap(), rogue_tcp)
        .await
        .expect_err("rogue TLS server presenting copied cert with wrong private key MUST fail TLS handshake");
    let rogue_err_msg = format!("{rogue_tls_err:?}");
    assert!(
        rogue_err_msg.contains("BadSignature") || rogue_err_msg.contains("Signature"),
        "expected cryptographic BadSignature failure from TlsConnector, got: {rogue_err_msg}"
    );
    rogue_task.abort();

    // Control check: matching keypair on genuine server passes TlsConnector::connect cleanly
    let ctrl_tcp = TcpStream::connect(srv.addr).await.unwrap();
    tls_connector_for(fp.to_string())
        .connect(ServerName::try_from("localhost").unwrap(), ctrl_tcp)
        .await
        .expect("matching keypair control handshake must succeed");

    // 1. Tailnet peer headers WITHOUT Skiff device token MUST fail with 401
    let (st, _) = https_request(
        srv.addr,
        fp,
        Method::GET,
        "/api/snapshot",
        &[
            ("Tailscale-User-Login", "user@example.ts.net"),
            ("X-Forwarded-For", "100.64.0.12"),
        ],
        vec![],
    )
    .await;
    assert_eq!(st, 401, "tailnet identity must NEVER substitute for Skiff auth");

    // 1b. Funnel ingress header also denied on pre-auth endpoints (/api/host-info & /api/pairing/complete)
    let (hi_st, _) = https_request(
        srv.addr,
        fp,
        Method::GET,
        "/api/host-info",
        &[("Tailscale-Funnel-Ingress", "1")],
        vec![],
    )
    .await;
    assert_eq!(hi_st, 403);
    let (pc_st, _) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/pairing/complete",
        &[("Tailscale-Funnel-Ingress", "1")],
        b"{}".to_vec(),
    )
    .await;
    assert_eq!(pc_st, 403);

    // 2. Host certificate pinning verification fails if fingerprint mismatches
    let wrong_fp = "0".repeat(64);
    let res = wss_connect(srv.addr, &wrong_fp, "/ws", Some("fake")).await;
    assert!(res.is_err(), "TLS cert fingerprint mismatch must fail");

    // 3. Even with valid token, Tailscale Funnel ingress header is denied 403
    let t = srv.state.issue_pairing_ticket(DeviceRole::Full, 30_000, true).await;
    let body = serde_json::to_vec(&PairingCompleteRequest {
        pairing_code: t.pairing_code,
        device_name: "laptop".into(),
    })
    .unwrap();
    let (pst, pbytes) = https_request(srv.addr, fp, Method::POST, "/api/pairing/complete", &[], body).await;
    assert_eq!(pst, 200);
    let paired: PairingCompleteResponse = serde_json::from_slice(&pbytes).unwrap();

    let (fst, _) = https_request(
        srv.addr,
        fp,
        Method::GET,
        "/api/snapshot",
        &[
            ("Authorization", &format!("Bearer {}", paired.token)),
            ("Tailscale-Funnel-Ingress", "1"),
        ],
        vec![],
    )
    .await;
    assert_eq!(fst, 403, "Funnel ingress must be rejected even with valid device token");
}

#[tokio::test]
async fn one_time_pairing_expiry_replay_rbac_and_revocation_e2e_19() {
    let srv = RunningHttpsServer::start(
        RemoteBindPolicy::ExplicitRemoteOptIn {
            bind_ip: "127.0.0.1".parse().unwrap(),
        },
        false,
        0,
        None,
    )
    .await
    .unwrap();
    let fp = &srv.cert_fingerprint_sha256;

    // Host approval pending denied
    let unapproved = srv.state.issue_pairing_ticket(DeviceRole::BotTask, 10_000, false).await;
    let (st, _) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/pairing/complete",
        &[],
        serde_json::to_vec(&PairingCompleteRequest {
            pairing_code: unapproved.pairing_code,
            device_name: "phone".into(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st, 403);

    // Expired ticket rejected (410)
    let expired = srv.state.issue_pairing_ticket(DeviceRole::BotTask, 1, true).await;
    tokio::time::sleep(Duration::from_millis(15)).await;
    let (st, _) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/pairing/complete",
        &[],
        serde_json::to_vec(&PairingCompleteRequest {
            pairing_code: expired.pairing_code,
            device_name: "phone".into(),
        })
        .unwrap(),
    )
    .await;
    assert_eq!(st, 410);

    // Valid one-time pairing succeeds once, then replay fails (409)
    let ro_ticket = srv.state.issue_pairing_ticket(DeviceRole::ReadOnly, 30_000, true).await;
    let req_bytes = serde_json::to_vec(&PairingCompleteRequest {
        pairing_code: ro_ticket.pairing_code.clone(),
        device_name: "readonly-tablet".into(),
    })
    .unwrap();
    let (st1, b1) = https_request(srv.addr, fp, Method::POST, "/api/pairing/complete", &[], req_bytes.clone()).await;
    assert_eq!(st1, 200);
    let ro_dev: PairingCompleteResponse = serde_json::from_slice(&b1).unwrap();
    let (st2, _) = https_request(srv.addr, fp, Method::POST, "/api/pairing/complete", &[], req_bytes).await;
    assert_eq!(st2, 409, "replayed pairing code must be rejected");

    // ReadOnly device denied mutating command (403)
    let ro_env = CommandEnvelope {
        command_id: "cmd-ro-1".into(),
        host_id: srv.state.host_id.clone(),
        protocol_version: PROTOCOL_VERSION.into(),
        actor_device_id: ro_dev.device_id.clone(),
        target_id: "bot-main".into(),
        kind: "send_message".into(),
        payload: serde_json::json!({ "text": "forbidden" }),
    };
    let (cmd_st, _) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/commands",
        &[("Authorization", &format!("Bearer {}", ro_dev.token))],
        serde_json::to_vec(&ro_env).unwrap(),
    )
    .await;
    assert_eq!(cmd_st, 403);

    // Pair Full + BotTask devices and verify immediate E2E-19 revocation closes active WSS
    let admin_t = srv.state.issue_pairing_ticket(DeviceRole::Full, 30_000, true).await;
    let (_, ab) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/pairing/complete",
        &[],
        serde_json::to_vec(&PairingCompleteRequest {
            pairing_code: admin_t.pairing_code,
            device_name: "admin-pc".into(),
        })
        .unwrap(),
    )
    .await;
    let admin: PairingCompleteResponse = serde_json::from_slice(&ab).unwrap();

    let mut ro_ws = wss_connect(srv.addr, fp, "/ws?cursor=0", Some(&ro_dev.token))
        .await
        .expect("connect ro ws");

    // Revoke ro_dev via admin HTTP call
    let (rev_st, _) = https_request(
        srv.addr,
        fp,
        Method::POST,
        &format!("/api/devices/{}/revoke", ro_dev.device_id),
        &[("Authorization", &format!("Bearer {}", admin.token))],
        vec![],
    )
    .await;
    assert_eq!(rev_st, 204);

    // Existing WSS stream terminates promptly
    let frame = tokio::time::timeout(Duration::from_secs(2), ro_ws.next())
        .await
        .expect("close notification before timeout");
    match frame {
        Some(Ok(WsMsg::Close(_))) | None => {}
        other => panic!("expected WSS Close/None after revocation, got {:?}", other),
    }

    // Subsequent HTTP and WSS calls fail immediately with 401
    let (after_http, _) = https_request(
        srv.addr,
        fp,
        Method::GET,
        "/api/snapshot",
        &[("Authorization", &format!("Bearer {}", ro_dev.token))],
        vec![],
    )
    .await;
    assert_eq!(after_http, 401);
    assert!(wss_connect(srv.addr, fp, "/ws", Some(&ro_dev.token)).await.is_err());

    // Negative envelope validation assertions (CDX-W3-008 polish)
    let bad_ver = CommandEnvelope {
        command_id: "cmd-bad-ver".into(),
        host_id: srv.state.host_id.clone(),
        protocol_version: "99".into(),
        actor_device_id: admin.device_id.clone(),
        target_id: "bot-main".into(),
        kind: "ping".into(),
        payload: serde_json::json!({}),
    };
    let (bver_st, _) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/commands",
        &[("Authorization", &format!("Bearer {}", admin.token))],
        serde_json::to_vec(&bad_ver).unwrap(),
    )
    .await;
    assert_eq!(bver_st, 400);

    let bad_host = CommandEnvelope {
        command_id: "cmd-bad-host".into(),
        host_id: "host-wrong".into(),
        protocol_version: PROTOCOL_VERSION.into(),
        actor_device_id: admin.device_id.clone(),
        target_id: "bot-main".into(),
        kind: "ping".into(),
        payload: serde_json::json!({}),
    };
    let (bh_st, _) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/commands",
        &[("Authorization", &format!("Bearer {}", admin.token))],
        serde_json::to_vec(&bad_host).unwrap(),
    )
    .await;
    assert_eq!(bh_st, 409);

    let spoof_actor = CommandEnvelope {
        command_id: "cmd-spoof-actor".into(),
        host_id: srv.state.host_id.clone(),
        protocol_version: PROTOCOL_VERSION.into(),
        actor_device_id: "dev-other".into(),
        target_id: "bot-main".into(),
        kind: "ping".into(),
        payload: serde_json::json!({}),
    };
    let (sp_st, _) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/commands",
        &[("Authorization", &format!("Bearer {}", admin.token))],
        serde_json::to_vec(&spoof_actor).unwrap(),
    )
    .await;
    assert_eq!(sp_st, 403);

    // Concurrent same-millisecond mixed-role pairings never collide (CDX-W3-001)
    let mut join_set = tokio::task::JoinSet::new();
    for idx in 0..8usize {
        let role = if idx % 2 == 0 { DeviceRole::ReadOnly } else { DeviceRole::Full };
        let t = srv.state.issue_pairing_ticket(role, 30_000, true).await;
        let addr = srv.addr;
        let fp_c = fp.to_string();
        join_set.spawn(async move {
            let (s, b) = https_request(
                addr,
                &fp_c,
                Method::POST,
                "/api/pairing/complete",
                &[],
                serde_json::to_vec(&PairingCompleteRequest {
                    pairing_code: t.pairing_code,
                    device_name: format!("concurrent-{idx}"),
                })
                .unwrap(),
            )
            .await;
            assert_eq!(s, 200);
            serde_json::from_slice::<PairingCompleteResponse>(&b).unwrap()
        });
    }
    let mut seen_ids = std::collections::HashSet::new();
    let mut conc_devs = Vec::new();
    while let Some(res) = join_set.join_next().await {
        let d = res.unwrap();
        assert!(seen_ids.insert(d.device_id.clone()), "device_id collision detected!");
        conc_devs.push(d);
    }
    assert_eq!(seen_ids.len(), 8);

    // Slow/stalled writer cancellation test (CDX-W3-004): slow delay = 4000ms MUST cancel cleanly in < 1s on revoke!
    let victim = conc_devs.iter().find(|d| d.role == DeviceRole::ReadOnly).unwrap();
    let tail_seq = srv.state.emit_event("pre_stall", "bot-main", serde_json::json!({})).await.seq;
    srv.state.slow_consumer_delay_ms.store(4000, std::sync::atomic::Ordering::Relaxed);
    let mut stalled_ws = wss_connect(srv.addr, fp, &format!("/ws?cursor={tail_seq}"), Some(&victim.token)).await.unwrap();
    srv.state.emit_event("slow_trigger", "bot-main", serde_json::json!({})).await;
    tokio::time::sleep(Duration::from_millis(80)).await;
    let t_rev = Instant::now();
    let (rv_st, _) = https_request(
        srv.addr,
        fp,
        Method::POST,
        &format!("/api/devices/{}/revoke", victim.device_id),
        &[("Authorization", &format!("Bearer {}", admin.token))],
        vec![],
    )
    .await;
    assert_eq!(rv_st, 204);
    let cancelled_frame = tokio::time::timeout(Duration::from_millis(1000), stalled_ws.next())
        .await
        .expect("revocation MUST interrupt blocked slow writer within 1s instead of waiting 4s");
    assert!(matches!(cancelled_frame, Some(Ok(WsMsg::Close(_))) | None));
    assert!(t_rev.elapsed() < Duration::from_secs(1));
    srv.state.slow_consumer_delay_ms.store(0, std::sync::atomic::Ordering::Relaxed);
}

#[tokio::test]
async fn deduplication_cursor_snapshot_lease_artifacts_and_backpressure() {
    let srv = RunningHttpsServer::start(RemoteBindPolicy::LocalLoopbackOnly, false, 0, None)
        .await
        .unwrap();
    let fp = &srv.cert_fingerprint_sha256;

    // Pair two BotTask clients
    let t1 = srv.state.issue_pairing_ticket(DeviceRole::BotTask, 30_000, true).await;
    let (_, b1) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/pairing/complete",
        &[],
        serde_json::to_vec(&PairingCompleteRequest {
            pairing_code: t1.pairing_code,
            device_name: "phone-1".into(),
        })
        .unwrap(),
    )
    .await;
    let dev1: PairingCompleteResponse = serde_json::from_slice(&b1).unwrap();

    let t2 = srv.state.issue_pairing_ticket(DeviceRole::BotTask, 30_000, true).await;
    let (_, b2) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/pairing/complete",
        &[],
        serde_json::to_vec(&PairingCompleteRequest {
            pairing_code: t2.pairing_code,
            device_name: "tablet-2".into(),
        })
        .unwrap(),
    )
    .await;
    let dev2: PairingCompleteResponse = serde_json::from_slice(&b2).unwrap();

    // Multi-client: dev1 acquires exclusive controller_lease; dev2 can observe snapshot/ws, denied lease/write 409
    let (l1, _) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/lease/acquire",
        &[("Authorization", &format!("Bearer {}", dev1.token))],
        vec![],
    )
    .await;
    assert_eq!(l1, 200);
    let (l2, _) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/lease/acquire",
        &[("Authorization", &format!("Bearer {}", dev2.token))],
        vec![],
    )
    .await;
    assert_eq!(l2, 409);

    let env2 = CommandEnvelope {
        command_id: "cmd-dev2-blocked".into(),
        host_id: srv.state.host_id.clone(),
        protocol_version: PROTOCOL_VERSION.into(),
        actor_device_id: dev2.device_id.clone(),
        target_id: "bot-main".into(),
        kind: "send_message".into(),
        payload: serde_json::json!({ "text": "steal control" }),
    };
    let (c2_st, _) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/commands",
        &[("Authorization", &format!("Bearer {}", dev2.token))],
        serde_json::to_vec(&env2).unwrap(),
    )
    .await;
    assert_eq!(c2_st, 409);

    // Both dev1 and dev2 open WSS to observe same authoritative stream
    let mut ws1 = wss_connect(srv.addr, fp, "/ws?cursor=0", Some(&dev1.token)).await.unwrap();
    let mut ws2 = wss_connect(srv.addr, fp, "/ws?cursor=0", Some(&dev2.token)).await.unwrap();
    // Drain initial lease_changed event
    let _ = tokio::time::timeout(Duration::from_secs(1), ws1.next()).await;
    let _ = tokio::time::timeout(Duration::from_secs(1), ws2.next()).await;

    // Submit command from dev1 TWICE with identical command_id -> deduplicated receipt, side_effect_count == 1
    let env1 = CommandEnvelope {
        command_id: "cmd-unique-42".into(),
        host_id: srv.state.host_id.clone(),
        protocol_version: PROTOCOL_VERSION.into(),
        actor_device_id: dev1.device_id.clone(),
        target_id: "bot-main".into(),
        kind: "send_message".into(),
        payload: serde_json::json!({ "text": "hello remote skiff" }),
    };
    let env1_bytes = serde_json::to_vec(&env1).unwrap();
    let t_rtt = Instant::now();
    let (s_first, r_first) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/commands",
        &[("Authorization", &format!("Bearer {}", dev1.token))],
        env1_bytes.clone(),
    )
    .await;
    let first_rtt_ms = t_rtt.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(s_first, 200);
    let rec_first: CommandReceipt = serde_json::from_slice(&r_first).unwrap();
    assert!(!rec_first.deduplicated);
    assert_eq!(rec_first.side_effect_count, 1);

    let (s_dup, r_dup) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/commands",
        &[("Authorization", &format!("Bearer {}", dev1.token))],
        env1_bytes,
    )
    .await;
    assert_eq!(s_dup, 200);
    let rec_dup: CommandReceipt = serde_json::from_slice(&r_dup).unwrap();
    assert!(rec_dup.deduplicated);
    assert_eq!(rec_dup.side_effect_count, 1);
    assert_eq!(srv.state.total_side_effects("send_message").await, 1);

    // Observer dev2 receives the live broadcast events without disconnecting
    let f2 = tokio::time::timeout(Duration::from_secs(2), ws2.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let parsed: ServerWsFrame = serde_json::from_str(f2.to_text().unwrap()).unwrap();
    assert_eq!(parsed.frame_type, "event");

    // Simulate offline client: drop ws2, release lease, host continues producing events, dev2 acquires lease & replays cursor
    drop(ws2);
    let (rel_st, _) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/lease/release",
        &[("Authorization", &format!("Bearer {}", dev1.token))],
        vec![],
    )
    .await;
    assert_eq!(rel_st, 204);
    srv.state.emit_event("offline_missed", "bot-main", serde_json::json!({"n": 1})).await;
    srv.state.emit_event("offline_missed", "bot-main", serde_json::json!({"n": 2})).await;

    let mut ws2_reconnected = wss_connect(srv.addr, fp, "/ws?cursor=2", Some(&dev2.token))
        .await
        .unwrap();
    let replay_msg = tokio::time::timeout(Duration::from_secs(2), ws2_reconnected.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let replay_frame: ServerWsFrame = serde_json::from_str(replay_msg.to_text().unwrap()).unwrap();
    assert_eq!(replay_frame.frame_type, "event");
    assert!(replay_frame.event.unwrap().seq > 2);

    // Compact events -> stale cursor triggers snapshot_required
    srv.state.prune_events_before(99).await;
    let mut ws_stale = wss_connect(srv.addr, fp, "/ws?cursor=1", Some(&dev2.token))
        .await
        .unwrap();
    let snap_msg = tokio::time::timeout(Duration::from_secs(2), ws_stale.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let snap_frame: ServerWsFrame = serde_json::from_str(snap_msg.to_text().unwrap()).unwrap();
    assert_eq!(snap_frame.frame_type, "snapshot_required");
    assert!(!snap_frame.snapshot.unwrap().messages.is_empty());

    // Artifact path rejection, size limit, upload + exact byte download
    let (bad_path_st, _) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/artifacts?name=../etc/passwd",
        &[("Authorization", &format!("Bearer {}", dev1.token))],
        b"abc".to_vec(),
    )
    .await;
    assert_eq!(bad_path_st, 400);

    let oversize = vec![7u8; srv.state.max_artifact_bytes + 1];
    let (big_st, _) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/artifacts?name=huge.bin",
        &[("Authorization", &format!("Bearer {}", dev1.token))],
        oversize,
    )
    .await;
    assert_eq!(big_st, 413);

    let payload = b"PNG-MOCK-PIXEL-DATA-SKIFF-REMOTE".to_vec();
    let (up_st, up_bytes) = https_request(
        srv.addr,
        fp,
        Method::POST,
        "/api/artifacts?name=screenshot.png",
        &[("Authorization", &format!("Bearer {}", dev1.token))],
        payload.clone(),
    )
    .await;
    assert_eq!(up_st, 200);
    let up_json: serde_json::Value = serde_json::from_slice(&up_bytes).unwrap();
    let sha = up_json["sha256"].as_str().unwrap();
    let (dl_st, dl_bytes) = https_request(
        srv.addr,
        fp,
        Method::GET,
        &format!("/api/artifacts/{sha}"),
        &[("Authorization", &format!("Bearer {}", dev2.token))],
        vec![],
    )
    .await;
    assert_eq!(dl_st, 200);
    assert_eq!(dl_bytes, payload);

    // Bounded backpressure test under slow consumer
    let current_seq = srv.state.emit_event("pre_bp", "bot-main", serde_json::json!({})).await.seq;
    srv.state.slow_consumer_delay_ms.store(15, std::sync::atomic::Ordering::Relaxed);
    let mut ws_slow = wss_connect(srv.addr, fp, &format!("/ws?cursor={current_seq}"), Some(&dev1.token))
        .await
        .unwrap();
    for k in 0..40u32 {
        srv.state
            .emit_event("bp_burst", "bot-main", serde_json::json!({ "k": k }))
            .await;
    }
    let mut saw_backpressure = false;
    for _ in 0..30 {
        match tokio::time::timeout(Duration::from_millis(500), ws_slow.next()).await {
            Ok(Some(Ok(WsMsg::Text(t)))) => {
                let f: ServerWsFrame = serde_json::from_str(&t).unwrap();
                if f.frame_type == "backpressure_snapshot_required" {
                    saw_backpressure = true;
                    break;
                }
            }
            _ => break,
        }
    }
    assert!(saw_backpressure, "expected bounded queue to emit backpressure_snapshot_required under slow consumer");
    println!(
        "SP06_METRICS_JSON={}",
        serde_json::json!({
            "tls_cmd_rtt_ms": (first_rtt_ms * 1000.0).round() / 1000.0,
            "side_effect_dedup_count": 1,
            "backpressure_snapshot_fallback": true,
            "revocation_ws_close_verified": true
        })
    );
}
