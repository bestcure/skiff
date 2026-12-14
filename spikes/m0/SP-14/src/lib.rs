use axum::{
    body::Bytes,
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        DefaultBodyLimit, Path as AxumPath, Query, State,
    },
    http::{header, HeaderMap, Request as HttpRequest, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use futures_util::{future::join_all, SinkExt, StreamExt};
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder as HyperBuilder;
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use rcgen::generate_simple_self_signed;
use rusqlite::{params, Connection, OptionalExtension};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, ServerConfig, SignatureScheme};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::future::Future;
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::net::TcpListener;
use tokio::sync::{broadcast, mpsc, oneshot, watch, Mutex};
use tokio_rustls::{TlsAcceptor, TlsConnector};
use tower::Service;
use uuid::Uuid;

const INDEX_HTML: &str = include_str!("../public/index.html");
const MANIFEST_JSON: &str = include_str!("../public/manifest.webmanifest");
const SW_JS: &str = include_str!("../public/sw.js");
const ICON_SVG: &str = include_str!("../public/icon.svg");

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

fn is_private_lan_or_tailnet(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || (v4.octets()[0] == 100 && (v4.octets()[1] & 0xC0) == 64)
        }
        IpAddr::V6(v6) => {
            let seg0 = v6.segments()[0];
            v6.is_loopback() || (seg0 & 0xfe00) == 0xfc00 || (seg0 & 0xffc0) == 0xfe80
        }
    }
}

fn reject_if_public_funnel(headers: &HeaderMap) -> Result<(), (StatusCode, &'static str)> {
    if headers.contains_key("tailscale-funnel-ingress")
        || headers.contains_key("tailscale-funnel-request")
        || headers.contains_key("x-skiff-public-funnel")
    {
        return Err((
            StatusCode::FORBIDDEN,
            "Public internet / Tailscale Funnel ingress refused by host policy",
        ));
    }
    Ok(())
}

async fn funnel_guard_middleware(
    req: HttpRequest<axum::body::Body>,
    next: Next,
) -> Response {
    if let Err(err) = reject_if_public_funnel(req.headers()) {
        return err.into_response();
    }
    next.run(req).await
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RemoteBindPolicy {
    LocalLoopbackOnly,
    ExplicitRemoteOptIn { bind_ip: IpAddr },
}

impl RemoteBindPolicy {
    pub fn validate(&self, allow_public_exposure: bool) -> Result<IpAddr, String> {
        if allow_public_exposure {
            return Err("Public internet / Tailscale Funnel exposure forbidden by default policy".into());
        }
        match self {
            RemoteBindPolicy::LocalLoopbackOnly => Ok(IpAddr::from([127, 0, 0, 1])),
            RemoteBindPolicy::ExplicitRemoteOptIn { bind_ip } => {
                if bind_ip.is_unspecified() {
                    return Err("Wildcard 0.0.0.0/:: bind refused; pass explicit LAN/Tailscale IP".into());
                }
                if !is_private_lan_or_tailnet(bind_ip) {
                    return Err("Publicly routable IP refused; only loopback, RFC1918/ULA LAN, or 100.64.0.0/10 Tailnet allowed".into());
                }
                Ok(*bind_ip)
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PairingCompleteRequest {
    pub pairing_code: String,
    pub device_name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PairingCompleteResponse {
    pub host_id: String,
    pub device_id: String,
    pub device_name: String,
    pub token: String,
    pub cert_fingerprint_sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CommandRequest {
    pub command_id: String,
    pub kind: String,
    pub payload: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CommandReceipt {
    pub command_id: String,
    pub duplicate: bool,
    pub seq: u64,
    pub status: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TerminalInputRequest {
    pub input: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HostEvent {
    pub seq: u64,
    pub kind: String,
    pub role: Option<String>,
    pub text: Option<String>,
    pub approval_id: Option<String>,
    pub summary: Option<String>,
    pub decision: Option<String>,
    pub controller_device_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EventsQuery {
    pub since: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SnapshotMessage {
    pub seq: u64,
    pub role: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SnapshotApproval {
    pub approval_id: String,
    pub summary: String,
    pub status: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SnapshotPayload {
    pub watermark_seq: u64,
    pub retained_floor_seq: u64,
    pub messages: Vec<SnapshotMessage>,
    pub approvals: Vec<SnapshotApproval>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EventsResponse {
    pub snapshot_required: bool,
    pub events: Vec<HostEvent>,
    pub snapshot: Option<SnapshotPayload>,
    pub controller_device_id: Option<String>,
    pub worker_status: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ArtifactUploadResponse {
    pub artifact_id: String,
    pub name: String,
    pub size: usize,
    pub sha256: String,
}

struct PtyHandle {
    writer: Box<dyn Write + Send>,
    _master: Box<dyn MasterPty + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    pty_pump_task: tokio::task::JoinHandle<()>,
}

pub struct HostState {
    pub host_id: String,
    pub cert_fingerprint_sha256: String,
    pub data_dir: PathBuf,
    db: StdMutex<Option<Connection>>,
    pub events_tx: broadcast::Sender<HostEvent>,
    revoke_watchers: Mutex<HashMap<String, watch::Sender<bool>>>,
    lease_op_lock: Mutex<()>,
    pty: Mutex<Option<PtyHandle>>,
    background_worker_status: Mutex<String>,
    worker_task: StdMutex<Option<tokio::task::JoinHandle<()>>>,
    shutdown_rx: watch::Receiver<bool>,
    ws_session_dones: StdMutex<Vec<oneshot::Receiver<()>>>,
    ws_abort_handles: StdMutex<Vec<tokio::task::AbortHandle>>,
    pub ws_queue_overflow_drops: AtomicU64,
}

fn init_db(db_path: &Path) -> Result<Connection, String> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = FULL;
        PRAGMA busy_timeout = 2000;
        PRAGMA foreign_keys = ON;
        CREATE TABLE IF NOT EXISTS meta (k TEXT PRIMARY KEY, v TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS pairing_tickets (
            code TEXT PRIMARY KEY,
            expires_at_ms INTEGER NOT NULL,
            used INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS devices (
            device_id TEXT PRIMARY KEY,
            device_name TEXT NOT NULL,
            token_hash TEXT UNIQUE NOT NULL,
            revoked INTEGER NOT NULL DEFAULT 0,
            created_at_ms INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS commands (
            command_id TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            payload_sha256 TEXT NOT NULL,
            seq INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS events (
            seq INTEGER PRIMARY KEY AUTOINCREMENT,
            kind TEXT NOT NULL,
            role TEXT,
            text TEXT,
            approval_id TEXT,
            summary TEXT,
            decision TEXT,
            controller_device_id TEXT
        );
        CREATE TABLE IF NOT EXISTS artifacts (
            artifact_id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            sha256 TEXT NOT NULL,
            size INTEGER NOT NULL,
            rel_path TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS approvals (
            approval_id TEXT PRIMARY KEY,
            summary TEXT NOT NULL,
            status TEXT NOT NULL
        );
        ",
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT OR IGNORE INTO meta (k, v) VALUES ('retained_floor_seq', '1')",
        [],
    )
    .map_err(|e| e.to_string())?;
    Ok(conn)
}

impl HostState {
    pub fn open(
        host_id: impl Into<String>,
        cert_fp: impl Into<String>,
        data_dir: &Path,
        shutdown_rx: watch::Receiver<bool>,
    ) -> Result<Arc<Self>, String> {
        std::fs::create_dir_all(data_dir.join("artifacts")).map_err(|e| e.to_string())?;
        let conn = init_db(&data_dir.join("sp14_host.sqlite"))?;
        let (events_tx, _) = broadcast::channel(512);
        Ok(Arc::new(Self {
            host_id: host_id.into(),
            cert_fingerprint_sha256: cert_fp.into(),
            data_dir: data_dir.to_path_buf(),
            db: StdMutex::new(Some(conn)),
            events_tx,
            revoke_watchers: Mutex::new(HashMap::new()),
            lease_op_lock: Mutex::new(()),
            pty: Mutex::new(None),
            background_worker_status: Mutex::new("Idle".to_string()),
            worker_task: StdMutex::new(None),
            shutdown_rx,
            ws_session_dones: StdMutex::new(Vec::new()),
            ws_abort_handles: StdMutex::new(Vec::new()),
            ws_queue_overflow_drops: AtomicU64::new(0),
        }))
    }

    fn register_ws_session(&self) -> (watch::Receiver<bool>, oneshot::Sender<()>) {
        let (done_tx, done_rx) = oneshot::channel();
        self.ws_session_dones.lock().unwrap().push(done_rx);
        (self.shutdown_rx.clone(), done_tx)
    }

    fn register_ws_abort_handle(&self, handle: tokio::task::AbortHandle) {
        let mut guard = self.ws_abort_handles.lock().unwrap();
        guard.retain(|h| !h.is_finished());
        guard.push(handle);
    }

    fn with_db<F, R>(&self, f: F) -> Result<R, StatusCode>
    where
        F: FnOnce(&mut Connection) -> Result<R, StatusCode>,
    {
        let mut guard = self.db.lock().unwrap();
        let Some(conn) = guard.as_mut() else {
            return Err(StatusCode::SERVICE_UNAVAILABLE);
        };
        f(conn)
    }

    pub fn create_pairing_code(&self, ttl_ms: u64) -> Result<String, String> {
        let code = Uuid::new_v4().to_string();
        let exp = now_ms().saturating_add(ttl_ms);
        let mut guard = self.db.lock().unwrap();
        let db = guard.as_mut().ok_or("DB closed")?;
        db.execute(
            "INSERT INTO pairing_tickets (code, expires_at_ms, used) VALUES (?1, ?2, 0)",
            params![code, exp as i64],
        )
        .map_err(|e| e.to_string())?;
        Ok(code)
    }

    pub async fn complete_pairing(&self, code: &str, device_name: &str) -> Result<PairingCompleteResponse, StatusCode> {
        let token = format!("skiff_tok_{}", Uuid::new_v4().simple());
        let token_hash = sha256_hex(token.as_bytes());
        let device_id = format!("dev-{}", &Uuid::new_v4().simple().to_string()[..8]);

        let mut watchers = self.revoke_watchers.lock().await;
        self.with_db(|db| {
            let tx = db.transaction().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            let row: Option<(i64, i64)> = tx
                .query_row(
                    "SELECT expires_at_ms, used FROM pairing_tickets WHERE code = ?1",
                    params![code],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            let Some((exp, used)) = row else {
                return Err(StatusCode::UNAUTHORIZED);
            };
            if used != 0 || (exp as u64) < now_ms() {
                return Err(StatusCode::UNAUTHORIZED);
            }
            tx.execute("UPDATE pairing_tickets SET used = 1 WHERE code = ?1", params![code])
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            tx.execute(
                "INSERT INTO devices (device_id, device_name, token_hash, revoked, created_at_ms) VALUES (?1, ?2, ?3, 0, ?4)",
                params![device_id, device_name, token_hash, now_ms() as i64],
            )
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            tx.commit().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            Ok(())
        })?;
        let (wtx, _) = watch::channel(false);
        watchers.insert(device_id.clone(), wtx);

        Ok(PairingCompleteResponse {
            host_id: self.host_id.clone(),
            device_id,
            device_name: device_name.to_string(),
            token,
            cert_fingerprint_sha256: self.cert_fingerprint_sha256.clone(),
        })
    }

    fn authenticate_token(&self, token: &str) -> Option<(String, String)> {
        let th = sha256_hex(token.as_bytes());
        self.with_db(|db| {
            Ok(db
                .query_row(
                    "SELECT device_id, device_name FROM devices WHERE token_hash = ?1 AND revoked = 0",
                    params![th],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                )
                .optional()
                .ok()
                .flatten())
        })
        .ok()
        .flatten()
    }

    fn is_device_active(&self, device_id: &str) -> bool {
        self.with_db(|db| {
            Ok(db
                .query_row(
                    "SELECT revoked FROM devices WHERE device_id = ?1",
                    params![device_id],
                    |r| r.get::<_, i64>(0),
                )
                .optional()
                .ok()
                .flatten()
                == Some(0))
        })
        .unwrap_or(false)
    }

    pub async fn revoke_device(&self, device_id: &str) -> bool {
        let _lease_guard = self.lease_op_lock.lock().await;
        let mut watchers = self.revoke_watchers.lock().await;
        let (changed, cleared_lease_ev) = self
            .with_db(|db| {
                let tx = db.transaction().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                let n = tx
                    .execute(
                        "UPDATE devices SET revoked = 1 WHERE device_id = ?1",
                        params![device_id],
                    )
                    .unwrap_or(0);
                let cleared = tx
                    .execute(
                        "DELETE FROM meta WHERE k = 'controller_device_id' AND v = ?1",
                        params![device_id],
                    )
                    .unwrap_or(0);
                let ev = if cleared > 0 {
                    tx.execute(
                        "INSERT INTO events (kind, controller_device_id) VALUES ('lease_changed', NULL)",
                        [],
                    )
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                    Some(HostEvent {
                        seq: tx.last_insert_rowid() as u64,
                        kind: "lease_changed".into(),
                        role: None,
                        text: None,
                        approval_id: None,
                        summary: None,
                        decision: None,
                        controller_device_id: None,
                    })
                } else {
                    None
                };
                tx.commit().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                Ok((n > 0, ev))
            })
            .unwrap_or((false, None));

        if let Some(ev) = cleared_lease_ev {
            let _ = self.events_tx.send(ev);
        }

        let entry = watchers
            .entry(device_id.to_string())
            .or_insert_with(|| watch::channel(true).0);
        let _ = entry.send(true);
        changed
    }

    fn append_event_with_db(db: &Connection, events_tx: &broadcast::Sender<HostEvent>, mut ev: HostEvent) -> Result<HostEvent, String> {
        db.execute(
            "INSERT INTO events (kind, role, text, approval_id, summary, decision, controller_device_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                ev.kind,
                ev.role,
                ev.text,
                ev.approval_id,
                ev.summary,
                ev.decision,
                ev.controller_device_id
            ],
        )
        .map_err(|e| e.to_string())?;
        let seq = db.last_insert_rowid() as u64;
        ev.seq = seq;
        let _ = events_tx.send(ev.clone());
        Ok(ev)
    }

    fn append_event(&self, mut ev: HostEvent) -> Result<HostEvent, String> {
        let seq = {
            let mut guard = self.db.lock().unwrap();
            let db = guard.as_mut().ok_or("DB closed")?;
            db.execute(
                "INSERT INTO events (kind, role, text, approval_id, summary, decision, controller_device_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    ev.kind,
                    ev.role,
                    ev.text,
                    ev.approval_id,
                    ev.summary,
                    ev.decision,
                    ev.controller_device_id
                ],
            )
            .map_err(|e| e.to_string())?;
            db.last_insert_rowid() as u64
        };
        ev.seq = seq;
        let _ = self.events_tx.send(ev.clone());
        Ok(ev)
    }

    fn build_snapshot_from_db(db: &Connection) -> Result<SnapshotPayload, StatusCode> {
        let floor: u64 = db
            .query_row(
                "SELECT COALESCE(CAST(v AS INTEGER), 1) FROM meta WHERE k = 'retained_floor_seq'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(1)
            .max(1) as u64;
        let watermark: u64 = db
            .query_row("SELECT COALESCE(MAX(seq), 0) FROM events", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0)
            .max(0) as u64;
        let mut stmt = db
            .prepare("SELECT seq, role, text FROM events WHERE kind = 'message' ORDER BY seq ASC")
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let messages = stmt
            .query_map([], |r| {
                Ok(SnapshotMessage {
                    seq: r.get::<_, i64>(0)? as u64,
                    role: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    text: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                })
            })
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let mut astmt = db
            .prepare("SELECT approval_id, summary, status FROM approvals ORDER BY approval_id ASC")
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let approvals = astmt
            .query_map([], |r| {
                Ok(SnapshotApproval {
                    approval_id: r.get(0)?,
                    summary: r.get(1)?,
                    status: r.get(2)?,
                })
            })
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        Ok(SnapshotPayload {
            watermark_seq: watermark,
            retained_floor_seq: floor,
            messages,
            approvals,
        })
    }

    pub async fn start_background_worker(self: &Arc<Self>, tag: String) {
        *self.background_worker_status.lock().await = format!("Running:{tag}");
        let state = Arc::clone(self);
        let handle = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(80)).await;
            let _ = state.append_event(HostEvent {
                seq: 0,
                kind: "message".into(),
                role: Some("agent".into()),
                text: Some(format!("Background worker completed task: {tag}")),
                approval_id: None,
                summary: None,
                decision: None,
                controller_device_id: None,
            });
            *state.background_worker_status.lock().await = format!("Completed:{tag}");
        });
        *self.worker_task.lock().unwrap() = Some(handle);
    }

    pub fn set_retained_floor_for_test(&self, floor: u64) -> Result<(), String> {
        let mut guard = self.db.lock().unwrap();
        let db = guard.as_mut().ok_or("DB closed")?;
        db.execute(
            "INSERT OR REPLACE INTO meta (k, v) VALUES ('retained_floor_seq', ?1)",
            params![floor.to_string()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn cleanup_resources(&self) {
        let dones: Vec<_> = self.ws_session_dones.lock().unwrap().drain(..).collect();
        let _ = tokio::time::timeout(Duration::from_millis(800), join_all(dones)).await;
        let abort_handles: Vec<_> = self.ws_abort_handles.lock().unwrap().drain(..).collect();
        for ah in abort_handles {
            ah.abort();
        }
        if let Some(h) = self.worker_task.lock().unwrap().take() {
            h.abort();
            let _ = h.await;
        }
        if let Some(mut pty) = self.pty.lock().await.take() {
            let _ = pty.child.kill();
            let _ = pty.child.wait();
            pty.pty_pump_task.abort();
            let _ = pty.pty_pump_task.await;
        }
        let mut db_guard = self.db.lock().unwrap();
        if let Some(conn) = db_guard.take() {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
            drop(conn);
        }
    }
}

fn ensure_pty_started_locked(
    pty_slot: &mut Option<PtyHandle>,
    events_tx: &broadcast::Sender<HostEvent>,
    data_dir: &Path,
) -> Result<(), String> {
    if pty_slot.is_some() {
        return Ok(());
    }
    let pty_system = native_pty_system();
    let pair = pty_system
        .openpty(PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| e.to_string())?;
    #[cfg(windows)]
    let mut cmd = CommandBuilder::new("cmd.exe");
    #[cfg(not(windows))]
    let mut cmd = CommandBuilder::new("sh");
    #[cfg(windows)]
    cmd.args(["/Q", "/K"]);
    let child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let writer = pair.master.take_writer().map_err(|e| e.to_string())?;

    let (tx, mut rx) = mpsc::channel::<String>(64);
    std::thread::spawn(move || {
        let mut buf = [0u8; 2048];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            let text = String::from_utf8_lossy(&buf[..n]).to_string();
            if tx.blocking_send(text).is_err() {
                break;
            }
        }
    });

    let ev_tx = events_tx.clone();
    let db_path = data_dir.join("sp14_host.sqlite");
    let pump_task = tokio::spawn(async move {
        let conn = Connection::open(&db_path).ok();
        if let Some(ref c) = conn {
            let _ = c.execute_batch("PRAGMA busy_timeout = 2000;");
        }
        while let Some(chunk) = rx.recv().await {
            if let Some(ref c) = conn {
                let _ = HostState::append_event_with_db(
                    c,
                    &ev_tx,
                    HostEvent {
                        seq: 0,
                        kind: "terminal".into(),
                        role: None,
                        text: Some(chunk),
                        approval_id: None,
                        summary: None,
                        decision: None,
                        controller_device_id: None,
                    },
                );
            }
        }
    });

    *pty_slot = Some(PtyHandle {
        writer,
        _master: pair.master,
        child,
        pty_pump_task: pump_task,
    });
    Ok(())
}

fn bearer_token(headers: &HeaderMap) -> Option<String> {
    let val = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    val.strip_prefix("Bearer ").map(|s| s.trim().to_string())
}

async fn require_device(state: &HostState, headers: &HeaderMap) -> Result<(String, String), StatusCode> {
    let tok = bearer_token(headers).ok_or(StatusCode::UNAUTHORIZED)?;
    state.authenticate_token(&tok).ok_or(StatusCode::UNAUTHORIZED)
}

async fn handle_index() -> Response {
    Html(INDEX_HTML).into_response()
}

async fn handle_manifest() -> Response {
    ([(header::CONTENT_TYPE, "application/manifest+json")], MANIFEST_JSON).into_response()
}

async fn handle_sw() -> Response {
    ([(header::CONTENT_TYPE, "application/javascript")], SW_JS).into_response()
}

async fn handle_icon() -> Response {
    ([(header::CONTENT_TYPE, "image/svg+xml")], ICON_SVG).into_response()
}

async fn handle_latency(
    State(state): State<Arc<HostState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let t0 = Instant::now();
    let _ = require_device(&state, &headers).await?;
    let ade_proc_us = t0.elapsed().as_micros() as u64;
    Ok(Json(serde_json::json!({ "ade_proc_us": ade_proc_us })))
}

async fn handle_pair_complete(
    State(state): State<Arc<HostState>>,
    Json(req): Json<PairingCompleteRequest>,
) -> Result<Json<PairingCompleteResponse>, StatusCode> {
    let res = state.complete_pairing(&req.pairing_code, &req.device_name).await?;
    Ok(Json(res))
}

async fn handle_revoke_device(
    State(state): State<Arc<HostState>>,
    headers: HeaderMap,
    AxumPath(device_id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let _ = require_device(&state, &headers).await?;
    let ok = state.revoke_device(&device_id).await;
    Ok(Json(serde_json::json!({ "revoked": ok, "device_id": device_id })))
}

async fn handle_lease_acquire(
    State(state): State<Arc<HostState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let _lease_guard = state.lease_op_lock.lock().await;
    let (dev_id, _) = require_device(&state, &headers).await?;
    let ev = state.with_db(|db| {
        let tx = db.transaction().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        tx.execute(
            "INSERT OR REPLACE INTO meta (k, v) VALUES ('controller_device_id', ?1)",
            params![dev_id],
        )
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        tx.execute(
            "INSERT INTO events (kind, controller_device_id) VALUES ('lease_changed', ?1)",
            params![dev_id],
        )
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let seq = tx.last_insert_rowid() as u64;
        tx.commit().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        Ok(HostEvent {
            seq,
            kind: "lease_changed".into(),
            role: None,
            text: None,
            approval_id: None,
            summary: None,
            decision: None,
            controller_device_id: Some(dev_id.clone()),
        })
    })?;
    let _ = state.events_tx.send(ev.clone());
    Ok(Json(serde_json::json!({ "controller_device_id": dev_id, "seq": ev.seq })))
}

async fn handle_commands(
    State(state): State<Arc<HostState>>,
    headers: HeaderMap,
    Json(req): Json<CommandRequest>,
) -> Result<Json<CommandReceipt>, StatusCode> {
    let (_dev_id, _dev_name) = require_device(&state, &headers).await?;
    // Unambiguous length-preserving JSON tuple digest (`CDX-W4R2-003`) + explicit stored kind comparison
    let payload_sha = sha256_hex(&serde_json::to_vec(&(&req.kind, &req.payload)).unwrap());

    let (receipt, pending_events) = state.with_db(|db| {
        let tx = db.transaction().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let existing: Option<(String, String, i64)> = tx
            .query_row(
                "SELECT kind, payload_sha256, seq FROM commands WHERE command_id = ?1",
                params![req.command_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        if let Some((prev_kind, prev_sha, seq)) = existing {
            if prev_kind != req.kind || prev_sha != payload_sha {
                return Err(StatusCode::CONFLICT);
            }
            return Ok((
                CommandReceipt {
                    command_id: req.command_id,
                    duplicate: true,
                    seq: seq as u64,
                    status: "deduplicated".into(),
                },
                Vec::new(),
            ));
        }

        let mut emitted = Vec::new();
        let primary_seq = match req.kind.as_str() {
            "send_message" => {
                tx.execute(
                    "INSERT INTO events (kind, role, text) VALUES ('message', 'user', ?1)",
                    params![req.payload],
                )
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                let u_seq = tx.last_insert_rowid() as u64;
                emitted.push(HostEvent {
                    seq: u_seq,
                    kind: "message".into(),
                    role: Some("user".into()),
                    text: Some(req.payload.clone()),
                    approval_id: None,
                    summary: None,
                    decision: None,
                    controller_device_id: None,
                });

                let agent_txt = format!("Ack from host: {}", req.payload);
                tx.execute(
                    "INSERT INTO events (kind, role, text) VALUES ('message', 'agent', ?1)",
                    params![agent_txt],
                )
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                let a_seq = tx.last_insert_rowid() as u64;
                emitted.push(HostEvent {
                    seq: a_seq,
                    kind: "message".into(),
                    role: Some("agent".into()),
                    text: Some(agent_txt),
                    approval_id: None,
                    summary: None,
                    decision: None,
                    controller_device_id: None,
                });
                u_seq
            }
            "request_approval" => {
                let app_id = format!("appr-{}", &Uuid::new_v4().simple().to_string()[..8]);
                tx.execute(
                    "INSERT INTO approvals (approval_id, summary, status) VALUES (?1, ?2, 'pending')",
                    params![app_id, req.payload],
                )
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                tx.execute(
                    "INSERT INTO events (kind, approval_id, summary) VALUES ('approval_requested', ?1, ?2)",
                    params![app_id, req.payload],
                )
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                let seq = tx.last_insert_rowid() as u64;
                emitted.push(HostEvent {
                    seq,
                    kind: "approval_requested".into(),
                    role: None,
                    text: None,
                    approval_id: Some(app_id),
                    summary: Some(req.payload.clone()),
                    decision: None,
                    controller_device_id: None,
                });
                seq
            }
            "approve" => {
                let updated = tx
                    .execute(
                        "UPDATE approvals SET status = 'approved' WHERE approval_id = ?1",
                        params![req.payload],
                    )
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                if updated == 0 {
                    return Err(StatusCode::NOT_FOUND);
                }
                tx.execute(
                    "INSERT INTO events (kind, approval_id, decision) VALUES ('approval_resolved', ?1, 'approved')",
                    params![req.payload],
                )
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                let seq = tx.last_insert_rowid() as u64;
                emitted.push(HostEvent {
                    seq,
                    kind: "approval_resolved".into(),
                    role: None,
                    text: None,
                    approval_id: Some(req.payload.clone()),
                    summary: None,
                    decision: Some("approved".into()),
                    controller_device_id: None,
                });
                seq
            }
            _ => return Err(StatusCode::BAD_REQUEST),
        };

        tx.execute(
            "INSERT INTO commands (command_id, kind, payload_sha256, seq) VALUES (?1, ?2, ?3, ?4)",
            params![req.command_id, req.kind, payload_sha, primary_seq as i64],
        )
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        tx.commit().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        Ok((
            CommandReceipt {
                command_id: req.command_id,
                duplicate: false,
                seq: primary_seq,
                status: "applied".into(),
            },
            emitted,
        ))
    })?;

    for ev in pending_events {
        let _ = state.events_tx.send(ev);
    }
    Ok(Json(receipt))
}

async fn handle_terminal_input(
    State(state): State<Arc<HostState>>,
    headers: HeaderMap,
    Json(req): Json<TerminalInputRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let _lease_guard = state.lease_op_lock.lock().await;
    let (dev_id, _) = require_device(&state, &headers).await?;
    let holder: Option<String> = state.with_db(|db| {
        db.query_row(
            "SELECT v FROM meta WHERE k = 'controller_device_id'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
    })?;
    if holder.as_deref() != Some(dev_id.as_str()) {
        return Err(StatusCode::FORBIDDEN);
    }

    let mut pty_guard = state.pty.lock().await;
    ensure_pty_started_locked(&mut pty_guard, &state.events_tx, &state.data_dir)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if let Some(pty) = pty_guard.as_mut() {
        pty.writer
            .write_all(req.input.as_bytes())
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        pty.writer
            .flush()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    Ok(Json(serde_json::json!({ "written": req.input.len(), "controller_device_id": dev_id })))
}

async fn handle_artifact_upload(
    State(state): State<Arc<HostState>>,
    headers: HeaderMap,
    Query(params_q): Query<HashMap<String, String>>,
    body: Bytes,
) -> Result<Json<ArtifactUploadResponse>, StatusCode> {
    let _ = require_device(&state, &headers).await?;
    if body.len() > 2 * 1024 * 1024 {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    let name = params_q
        .get("name")
        .cloned()
        .unwrap_or_else(|| "upload.bin".to_string());
    let art_id = format!("art-{}", &Uuid::new_v4().simple().to_string()[..10]);
    let sha = sha256_hex(&body);
    let rel_path = format!("artifacts/{art_id}.bin");
    std::fs::write(state.data_dir.join(&rel_path), &body)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    state.with_db(|db| {
        db.execute(
            "INSERT INTO artifacts (artifact_id, name, sha256, size, rel_path) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![art_id, name, sha, body.len() as i64, rel_path],
        )
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        Ok(())
    })?;
    Ok(Json(ArtifactUploadResponse {
        artifact_id: art_id,
        name,
        size: body.len(),
        sha256: sha,
    }))
}

async fn handle_artifact_get(
    State(state): State<Arc<HostState>>,
    headers: HeaderMap,
    AxumPath(art_id): AxumPath<String>,
) -> Result<Response, StatusCode> {
    let _ = require_device(&state, &headers).await?;
    let row: Option<(String, String)> = state.with_db(|db| {
        db.query_row(
            "SELECT sha256, rel_path FROM artifacts WHERE artifact_id = ?1",
            params![art_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
    })?;
    let Some((sha, rel)) = row else {
        return Err(StatusCode::NOT_FOUND);
    };
    let bytes = std::fs::read(state.data_dir.join(rel)).map_err(|_| StatusCode::NOT_FOUND)?;
    Ok(([(header::ETAG, sha)], bytes).into_response())
}

async fn handle_events(
    State(state): State<Arc<HostState>>,
    headers: HeaderMap,
    Query(q): Query<EventsQuery>,
) -> Result<Json<EventsResponse>, StatusCode> {
    let _ = require_device(&state, &headers).await?;
    let since = q.since.unwrap_or(0);
    let worker_status = state.background_worker_status.lock().await.clone();

    state.with_db(|db| {
        let floor: u64 = db
            .query_row(
                "SELECT COALESCE(CAST(v AS INTEGER), 1) FROM meta WHERE k = 'retained_floor_seq'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(1)
            .max(1) as u64;
        let controller: Option<String> = db
            .query_row(
                "SELECT v FROM meta WHERE k = 'controller_device_id'",
                [],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None);

        // Apply gap predicate cleanly even when since == 0 (`CDX-W4R2-004`)
        if floor > 1 && since.saturating_add(1) < floor {
            let snap = HostState::build_snapshot_from_db(db)?;
            return Ok(Json(EventsResponse {
                snapshot_required: true,
                events: Vec::new(),
                snapshot: Some(snap),
                controller_device_id: controller,
                worker_status,
            }));
        }

        let mut stmt = db
            .prepare("SELECT seq, kind, role, text, approval_id, summary, decision, controller_device_id FROM events WHERE seq > ?1 ORDER BY seq ASC")
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let events = stmt
            .query_map(params![since as i64], |r| {
                Ok(HostEvent {
                    seq: r.get::<_, i64>(0)? as u64,
                    kind: r.get(1)?,
                    role: r.get(2)?,
                    text: r.get(3)?,
                    approval_id: r.get(4)?,
                    summary: r.get(5)?,
                    decision: r.get(6)?,
                    controller_device_id: r.get(7)?,
                })
            })
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        Ok(Json(EventsResponse {
            snapshot_required: false,
            events,
            snapshot: None,
            controller_device_id: controller,
            worker_status,
        }))
    })
}

async fn handle_ws(
    State(state): State<Arc<HostState>>,
    headers: HeaderMap,
    Query(params_q): Query<HashMap<String, String>>,
    ws: WebSocketUpgrade,
) -> Result<Response, StatusCode> {
    let token = bearer_token(&headers)
        .or_else(|| params_q.get("token").cloned())
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let since: u64 = params_q
        .get("since")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);

    let (dev_id, revoke_rx) = {
        let mut map = state.revoke_watchers.lock().await;
        let (dev_id, _) = state
            .authenticate_token(&token)
            .ok_or(StatusCode::UNAUTHORIZED)?;
        let rx = map
            .entry(dev_id.clone())
            .or_insert_with(|| watch::channel(false).0)
            .subscribe();
        if *rx.borrow() || !state.is_device_active(&dev_id) {
            return Err(StatusCode::UNAUTHORIZED);
        }
        (dev_id, rx)
    };

    let (host_shutdown_rx, done_tx) = state.register_ws_session();
    Ok(ws.on_upgrade(move |socket| {
        run_ws_session(state, dev_id, since, revoke_rx, host_shutdown_rx, done_tx, socket)
    }))
}

pub const WS_OUTBOUND_QUEUE_CAP: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WsExitReason {
    Revoked,
    HostShutdown,
    QueueOverflow,
    ClientClosed,
    WriteTimeoutOrError,
}

pub trait WsSink: Send {
    fn send_text<'a>(
        &'a mut self,
        msg: String,
    ) -> Pin<Box<dyn Future<Output = Result<(), ()>> + Send + 'a>>;
    fn send_close<'a>(&'a mut self) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>>;
}

impl WsSink for futures_util::stream::SplitSink<WebSocket, Message> {
    fn send_text<'a>(
        &'a mut self,
        msg: String,
    ) -> Pin<Box<dyn Future<Output = Result<(), ()>> + Send + 'a>> {
        Box::pin(async move { self.send(Message::Text(msg.into())).await.map_err(|_| ()) })
    }

    fn send_close<'a>(&'a mut self) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            let _ = self.send(Message::Close(None)).await;
            let _ = self.close().await;
        })
    }
}

async fn bounded_close_ws_sink<S: WsSink + ?Sized>(sink: &mut S, close_timeout: Duration) {
    let _ = tokio::time::timeout(close_timeout, sink.send_close()).await;
}

async fn bounded_close_ws(ws_tx: &mut futures_util::stream::SplitSink<WebSocket, Message>) {
    bounded_close_ws_sink(ws_tx, Duration::from_millis(75)).await;
}

async fn wait_flag_true(rx: &mut watch::Receiver<bool>, pend_when_closed: bool) -> bool {
    let became_true = rx.wait_for(|v| *v).await.is_ok();
    if became_true {
        true
    } else if pend_when_closed {
        std::future::pending::<bool>().await
    } else {
        *rx.borrow()
    }
}

pub async fn drive_ws_outbound<S: WsSink>(
    sink: &mut S,
    out_rx: &mut mpsc::Receiver<String>,
    revoke_rx: &mut watch::Receiver<bool>,
    host_shutdown_rx: &mut watch::Receiver<bool>,
    overflow_rx: &mut watch::Receiver<bool>,
    write_timeout: Duration,
    close_timeout: Duration,
) -> WsExitReason {
    loop {
        if *revoke_rx.borrow() {
            bounded_close_ws_sink(sink, close_timeout).await;
            return WsExitReason::Revoked;
        }
        if *host_shutdown_rx.borrow() {
            bounded_close_ws_sink(sink, close_timeout).await;
            return WsExitReason::HostShutdown;
        }
        if *overflow_rx.borrow() {
            bounded_close_ws_sink(sink, close_timeout).await;
            return WsExitReason::QueueOverflow;
        }

        let next_msg = tokio::select! {
            biased;
            _ = wait_flag_true(revoke_rx, true) => {
                bounded_close_ws_sink(sink, close_timeout).await;
                return WsExitReason::Revoked;
            }
            _ = wait_flag_true(host_shutdown_rx, true) => {
                bounded_close_ws_sink(sink, close_timeout).await;
                return WsExitReason::HostShutdown;
            }
            ovf = wait_flag_true(overflow_rx, false) => {
                bounded_close_ws_sink(sink, close_timeout).await;
                if ovf {
                    return WsExitReason::QueueOverflow;
                }
                return WsExitReason::ClientClosed;
            }
            maybe = out_rx.recv() => {
                match maybe {
                    Some(m) => m,
                    None => {
                        bounded_close_ws_sink(sink, close_timeout).await;
                        return WsExitReason::ClientClosed;
                    }
                }
            }
        };

        let reason = {
            let send_fut = sink.send_text(next_msg);
            tokio::pin!(send_fut);

            tokio::select! {
                biased;
                _ = wait_flag_true(revoke_rx, true) => Some(WsExitReason::Revoked),
                _ = wait_flag_true(host_shutdown_rx, true) => Some(WsExitReason::HostShutdown),
                ovf = wait_flag_true(overflow_rx, false) => {
                    if ovf {
                        Some(WsExitReason::QueueOverflow)
                    } else {
                        Some(WsExitReason::ClientClosed)
                    }
                }
                res = tokio::time::timeout(write_timeout, &mut send_fut) => {
                    if !matches!(res, Ok(Ok(()))) {
                        Some(WsExitReason::WriteTimeoutOrError)
                    } else {
                        None
                    }
                }
            }
        };
        if let Some(exit_reason) = reason {
            bounded_close_ws_sink(sink, close_timeout).await;
            return exit_reason;
        }
    }
}

const MAX_WS_REPLAY_EVENTS: usize = 2000;

enum ReplayPlan {
    Snapshot { watermark_seq: u64, msg: String },
    Events(Vec<(u64, String)>),
}

async fn run_ws_session(
    state: Arc<HostState>,
    dev_id: String,
    since: u64,
    mut revoke_rx: watch::Receiver<bool>,
    mut host_shutdown_rx: watch::Receiver<bool>,
    done_tx: oneshot::Sender<()>,
    socket: WebSocket,
) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    let mut bcast_rx = state.events_tx.subscribe();

    if *revoke_rx.borrow() || *host_shutdown_rx.borrow() || !state.is_device_active(&dev_id) {
        bounded_close_ws(&mut ws_tx).await;
        let _ = done_tx.send(());
        return;
    }

    let (out_tx, mut out_rx) = mpsc::channel::<String>(WS_OUTBOUND_QUEUE_CAP);
    let (overflow_tx, mut overflow_rx) = watch::channel(false);
    let mut w_revoke = revoke_rx.clone();
    let mut w_shutdown = host_shutdown_rx.clone();

    let writer_handle = tokio::spawn(async move {
        drive_ws_outbound(
            &mut ws_tx,
            &mut out_rx,
            &mut w_revoke,
            &mut w_shutdown,
            &mut overflow_rx,
            Duration::from_millis(250),
            Duration::from_millis(75),
        )
        .await
    });
    state.register_ws_abort_handle(writer_handle.abort_handle());
    let mut writer_handle = Some(writer_handle);

    let init_payload: Result<ReplayPlan, ()> = state
        .with_db(|db| {
            let floor: u64 = db
                .query_row(
                    "SELECT COALESCE(CAST(v AS INTEGER), 1) FROM meta WHERE k = 'retained_floor_seq'",
                    [],
                    |r| r.get::<_, i64>(0),
                )
                .unwrap_or(1)
                .max(1) as u64;
            if floor > 1 && since.saturating_add(1) < floor {
                let snap = HostState::build_snapshot_from_db(db)?;
                let watermark_seq = snap.watermark_seq;
                let msg = serde_json::json!({ "kind": "snapshot_required", "snapshot": snap }).to_string();
                return Ok(ReplayPlan::Snapshot { watermark_seq, msg });
            }
            let mut stmt = db
                .prepare("SELECT seq, kind, role, text, approval_id, summary, decision, controller_device_id FROM events WHERE seq > ?1 ORDER BY seq ASC")
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            let evs: Vec<(u64, String)> = stmt
                .query_map(params![since as i64], |r| {
                    Ok(HostEvent {
                        seq: r.get::<_, i64>(0)? as u64,
                        kind: r.get(1)?,
                        role: r.get(2)?,
                        text: r.get(3)?,
                        approval_id: r.get(4)?,
                        summary: r.get(5)?,
                        decision: r.get(6)?,
                        controller_device_id: r.get(7)?,
                    })
                })
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
                .flatten()
                .map(|ev| (ev.seq, serde_json::to_string(&ev).unwrap()))
                .collect();
            if evs.len() > MAX_WS_REPLAY_EVENTS {
                let snap = HostState::build_snapshot_from_db(db)?;
                let watermark_seq = snap.watermark_seq;
                let msg = serde_json::json!({ "kind": "snapshot_required", "snapshot": snap }).to_string();
                return Ok(ReplayPlan::Snapshot { watermark_seq, msg });
            }
            Ok(ReplayPlan::Events(evs))
        })
        .map_err(|_| ());

    let mut aborted_early = false;
    let mut last_sent_seq = since;
    let replay_items: Vec<(u64, String)> = match init_payload {
        Ok(ReplayPlan::Snapshot { watermark_seq, msg }) => vec![(watermark_seq, msg)],
        Ok(ReplayPlan::Events(evs)) => evs,
        Err(()) => {
            aborted_early = true;
            Vec::new()
        }
    };

    if !aborted_early {
        'replay_outer: for (seq, msg) in replay_items {
            loop {
                tokio::select! {
                    biased;
                    _ = wait_flag_true(&mut revoke_rx, true) => {
                        aborted_early = true;
                        break 'replay_outer;
                    }
                    _ = wait_flag_true(&mut host_shutdown_rx, true) => {
                        aborted_early = true;
                        break 'replay_outer;
                    }
                    _ = writer_handle.as_mut().unwrap() => {
                        writer_handle = None;
                        aborted_early = true;
                        break 'replay_outer;
                    }
                    incoming = ws_rx.next() => {
                        match incoming {
                            Some(Ok(Message::Close(_))) | None | Some(Err(_)) => {
                                aborted_early = true;
                                break 'replay_outer;
                            }
                            Some(Ok(_)) => continue,
                        }
                    }
                    res = out_tx.reserve() => {
                        match res {
                            Ok(permit) => {
                                permit.send(msg);
                                last_sent_seq = last_sent_seq.max(seq);
                                break;
                            }
                            Err(_) => {
                                aborted_early = true;
                                break 'replay_outer;
                            }
                        }
                    }
                }
            }
        }
    }

    if !aborted_early {
        loop {
            if *revoke_rx.borrow() || *host_shutdown_rx.borrow() {
                break;
            }
            tokio::select! {
                biased;
                _ = wait_flag_true(&mut revoke_rx, true) => {
                    break;
                }
                _ = wait_flag_true(&mut host_shutdown_rx, true) => {
                    break;
                }
                _ = writer_handle.as_mut().unwrap() => {
                    writer_handle = None;
                    break;
                }
                ev_res = bcast_rx.recv() => {
                    match ev_res {
                        Ok(ev) => {
                            if ev.seq > 0 && ev.seq <= last_sent_seq {
                                continue;
                            }
                            let txt = serde_json::to_string(&ev).unwrap();
                            match out_tx.try_send(txt) {
                                Ok(()) => {}
                                Err(mpsc::error::TrySendError::Full(_)) => {
                                    state.ws_queue_overflow_drops.fetch_add(1, Ordering::Relaxed);
                                    let _ = overflow_tx.send(true);
                                    break;
                                }
                                Err(mpsc::error::TrySendError::Closed(_)) => {
                                    break;
                                }
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => {
                            bcast_rx = state.events_tx.subscribe();
                            let snap_res = state.with_db(|db| {
                                let snap = HostState::build_snapshot_from_db(db)?;
                                let wm = snap.watermark_seq;
                                let msg = serde_json::json!({ "kind": "snapshot_required", "snapshot": snap }).to_string();
                                Ok((wm, msg))
                            });
                            match snap_res {
                                Ok((wm, msg)) => {
                                    last_sent_seq = last_sent_seq.max(wm);
                                    match out_tx.try_send(msg) {
                                        Ok(()) => {}
                                        Err(mpsc::error::TrySendError::Full(_)) => {
                                            state.ws_queue_overflow_drops.fetch_add(1, Ordering::Relaxed);
                                            let _ = overflow_tx.send(true);
                                            break;
                                        }
                                        Err(mpsc::error::TrySendError::Closed(_)) => {
                                            break;
                                        }
                                    }
                                }
                                Err(_) => {
                                    break;
                                }
                            }
                        }
                        Err(broadcast::error::RecvError::Closed) => {
                            break;
                        }
                    }
                }
                incoming = ws_rx.next() => {
                    match incoming {
                        Some(Ok(Message::Close(_))) | None | Some(Err(_)) => {
                            break;
                        }
                        Some(Ok(_)) => {}
                    }
                }
            }
        }
    }

    drop(out_tx);
    if let Some(wh) = writer_handle {
        let mut wh = wh;
        if tokio::time::timeout(Duration::from_millis(200), &mut wh)
            .await
            .is_err()
        {
            wh.abort();
            let _ = wh.await;
        }
    }
    drop(overflow_tx);
    let _ = done_tx.send(());
}

pub fn build_router(state: Arc<HostState>) -> Router {
    Router::new()
        .route("/", get(handle_index))
        .route("/manifest.webmanifest", get(handle_manifest))
        .route("/sw.js", get(handle_sw))
        .route("/icon.svg", get(handle_icon))
        .route("/api/latency", get(handle_latency))
        .route("/api/pair/complete", post(handle_pair_complete))
        .route("/api/devices/{device_id}/revoke", post(handle_revoke_device))
        .route("/api/lease/acquire", post(handle_lease_acquire))
        .route("/api/commands", post(handle_commands))
        .route("/api/terminal/input", post(handle_terminal_input))
        .route("/api/artifacts", post(handle_artifact_upload))
        .route("/api/artifacts/{art_id}", get(handle_artifact_get))
        .route("/api/events", get(handle_events))
        .route("/ws", get(handle_ws))
        .layer(DefaultBodyLimit::max(4 * 1024 * 1024))
        .layer(middleware::from_fn(funnel_guard_middleware))
        .with_state(state)
}

pub struct RunningSp14Host {
    pub addr: SocketAddr,
    pub cert_der: Vec<u8>,
    pub cert_fingerprint_sha256: String,
    pub state: Arc<HostState>,
    shutdown_tx: Option<watch::Sender<bool>>,
    join: Option<tokio::task::JoinHandle<()>>,
}

impl RunningSp14Host {
    #[allow(deprecated)]
    pub async fn start(
        bind_policy: RemoteBindPolicy,
        allow_public_exposure: bool,
        port: u16,
        data_dir: &Path,
        extra_sans: Vec<String>,
    ) -> Result<Self, String> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let bind_ip = bind_policy.validate(allow_public_exposure)?;

        let mut sans = vec!["localhost".to_string(), "127.0.0.1".to_string()];
        let bind_str = bind_ip.to_string();
        if !sans.contains(&bind_str) {
            sans.push(bind_str);
        }
        for s in extra_sans {
            if !sans.contains(&s) {
                sans.push(s);
            }
        }

        let certified = generate_simple_self_signed(sans).map_err(|e| format!("rcgen failed: {e}"))?;
        let cert_der_bytes = certified.cert.der().to_vec();
        let cert_fp = sha256_hex(&cert_der_bytes);
        let key_der_bytes = certified.key_pair.serialize_der();

        let certs = vec![CertificateDer::from(cert_der_bytes.clone())];
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key_der_bytes));
        let mut tls_cfg = ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(certs, key)
            .map_err(|e| format!("rustls config failed: {e}"))?;
        tls_cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
        let acceptor = TlsAcceptor::from(Arc::new(tls_cfg));

        let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
        let state = HostState::open("skiff-sp14-host", cert_fp.clone(), data_dir, shutdown_rx.clone())?;
        let app = build_router(state.clone());

        let listener = TcpListener::bind(SocketAddr::new(bind_ip, port))
            .await
            .map_err(|e| format!("bind failed: {e}"))?;
        let local_addr = listener.local_addr().map_err(|e| e.to_string())?;

        let join = tokio::spawn(async move {
            let mut conns = tokio::task::JoinSet::new();
            loop {
                tokio::select! {
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            break;
                        }
                    }
                    accepted = listener.accept() => {
                        let Ok((stream, _peer)) = accepted else { break; };
                        let acceptor = acceptor.clone();
                        let app = app.clone();
                        let mut conn_shutdown = shutdown_rx.clone();
                        conns.spawn(async move {
                            let Ok(tls_stream) = acceptor.accept(stream).await else { return; };
                            let io = TokioIo::new(tls_stream);
                            let svc = hyper::service::service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                                let mut app = app.clone();
                                async move { app.call(req).await }
                            });
                            let builder = HyperBuilder::new(TokioExecutor::new());
                            let conn = builder.serve_connection_with_upgrades(io, svc);
                            tokio::pin!(conn);
                            tokio::select! {
                                _ = conn.as_mut() => {}
                                _ = conn_shutdown.changed() => {
                                    conn.as_mut().graceful_shutdown();
                                    let _ = tokio::time::timeout(Duration::from_millis(250), conn.as_mut()).await;
                                }
                            }
                        });
                    }
                }
            }
            let _ = tokio::time::timeout(Duration::from_millis(400), async {
                while conns.join_next().await.is_some() {}
            })
            .await;
            conns.abort_all();
            while conns.join_next().await.is_some() {}
        });

        Ok(Self {
            addr: local_addr,
            cert_der: cert_der_bytes,
            cert_fingerprint_sha256: cert_fp,
            state,
            shutdown_tx: Some(shutdown_tx),
            join: Some(join),
        })
    }

    pub async fn shutdown(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(true);
        }
        if let Some(j) = self.join.take() {
            let _ = tokio::time::timeout(Duration::from_secs(2), j).await;
        }
        self.state.cleanup_resources().await;
    }

    pub fn shutdown_sync(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(true);
        }
        if let Some(j) = self.join.take() {
            j.abort();
        }
        if let Ok(mut db_guard) = self.state.db.lock() {
            let _ = db_guard.take();
        }
    }
}

impl Drop for RunningSp14Host {
    fn drop(&mut self) {
        self.shutdown_sync();
    }
}

#[derive(Debug)]
struct PinnedCertVerifier {
    expected_sha256: String,
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl ServerCertVerifier for PinnedCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let actual = sha256_hex(end_entity.as_ref());
        if actual != self.expected_sha256 {
            return Err(rustls::Error::General(format!(
                "Pinned certificate mismatch: expected {}, got {}",
                self.expected_sha256, actual
            )));
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

#[allow(deprecated)]
pub fn build_pinned_tls_connector(expected_sha256: String) -> TlsConnector {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let verifier = Arc::new(PinnedCertVerifier {
        expected_sha256,
        provider,
    });
    let cfg = ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    TlsConnector::from(Arc::new(cfg))
}
