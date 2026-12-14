use axum::{
    body::Bytes,
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path as AxumPath, Query, State,
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use futures_util::{SinkExt, StreamExt};
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder as HyperBuilder;
use rcgen::generate_simple_self_signed;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::ServerConfig;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::net::TcpListener;
use tokio::sync::{broadcast, mpsc, watch, Mutex};
use tokio_rustls::TlsAcceptor;
use tower::Service;
use uuid::Uuid;

pub const PROTOCOL_VERSION: &str = "1";
pub const DEFAULT_MAX_ARTIFACT_BYTES: usize = 1024 * 1024; // 1 MiB for spike tests

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DeviceRole {
    ReadOnly,
    BotTask,
    Development,
    Full,
}

impl DeviceRole {
    pub fn can_execute_command(&self, kind: &str) -> bool {
        match self {
            DeviceRole::ReadOnly => matches!(kind, "ping" | "query_snapshot"),
            DeviceRole::BotTask => matches!(kind, "ping" | "query_snapshot" | "send_message" | "approve" | "cancel_run"),
            DeviceRole::Development | DeviceRole::Full => true,
        }
    }

    pub fn requires_controller_lease(kind: &str) -> bool {
        matches!(kind, "send_message" | "approve" | "terminal_input" | "cancel_run")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RemoteBindPolicy {
    LocalLoopbackOnly,
    ExplicitRemoteOptIn { bind_ip: IpAddr },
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
        || headers.contains_key("x-skiff-public-funnel")
    {
        return Err((
            StatusCode::FORBIDDEN,
            "Public internet / Tailscale Funnel ingress refused by host policy",
        ));
    }
    Ok(())
}

impl RemoteBindPolicy {
    pub fn validate(&self, allow_public_exposure: bool) -> Result<IpAddr, String> {
        if allow_public_exposure {
            return Err("Public internet / Tailscale Funnel exposure is forbidden by default policy".into());
        }
        match self {
            RemoteBindPolicy::LocalLoopbackOnly => Ok(IpAddr::from([127, 0, 0, 1])),
            RemoteBindPolicy::ExplicitRemoteOptIn { bind_ip } => {
                if bind_ip.is_unspecified() {
                    return Err("Wildcard 0.0.0.0/:: public interface bind refused; bind explicit Tailscale/LAN/loopback IP".into());
                }
                if !is_private_lan_or_tailnet(bind_ip) {
                    return Err("Globally routable public IP bind refused; only loopback, RFC1918/ULA LAN, or 100.64.0.0/10 Tailnet allowed".into());
                }
                Ok(*bind_ip)
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PairingCreateRequest {
    pub device_name: String,
    pub requested_role: DeviceRole,
    pub ttl_ms: Option<u64>,
    pub host_approved: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PairingCompleteRequest {
    pub pairing_code: String,
    pub device_name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PairingTicketInfo {
    pub pairing_code: String,
    pub host_id: String,
    pub cert_fingerprint_sha256: String,
    pub expires_at_ms: u64,
    pub role: DeviceRole,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PairingCompleteResponse {
    pub host_id: String,
    pub device_id: String,
    pub role: DeviceRole,
    pub token: String,
    pub cert_fingerprint_sha256: String,
    pub protocol_version: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CommandEnvelope {
    pub command_id: String,
    pub host_id: String,
    pub protocol_version: String,
    pub actor_device_id: String,
    pub target_id: String,
    pub kind: String,
    pub payload: serde_json::Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CommandReceipt {
    pub command_id: String,
    pub host_id: String,
    pub host_seq: u64,
    pub status: String,
    pub side_effect_count: u64,
    pub deduplicated: bool,
    pub result_payload: serde_json::Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HostEvent {
    pub seq: u64,
    pub restore_epoch: u64,
    pub kind: String,
    pub conversation_id: String,
    pub payload: serde_json::Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ControllerLease {
    pub holder_device_id: String,
    pub lease_epoch: u64,
    pub acquired_at_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SnapshotPayload {
    pub host_id: String,
    pub restore_epoch: u64,
    pub watermark_seq: u64,
    pub messages: Vec<serde_json::Value>,
    pub pending_approvals: Vec<serde_json::Value>,
    pub active_lease: Option<ControllerLease>,
    pub active_tasks: Vec<serde_json::Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ArtifactUploadResponse {
    pub artifact_id: String,
    pub sha256: String,
    pub byte_len: usize,
    pub sanitized_name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ServerWsFrame {
    pub frame_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<HostEvent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<SnapshotPayload>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

struct PairingTicket {
    role: DeviceRole,
    expires_at_ms: u64,
    used: bool,
    host_approved: bool,
}

struct DeviceRecord {
    device_id: String,
    name: String,
    role: DeviceRole,
    token_hash: String,
    revoked: bool,
    last_seen_ms: u64,
    revoke_tx: watch::Sender<bool>,
}

struct HostInner {
    pairing_tickets: HashMap<String, PairingTicket>,
    devices: HashMap<String, DeviceRecord>,
    token_index: HashMap<String, String>,
    command_receipts: HashMap<String, CommandReceipt>,
    side_effect_counts: HashMap<String, u64>,
    events: VecDeque<HostEvent>,
    retained_floor_seq: u64,
    next_seq: u64,
    restore_epoch: u64,
    messages: Vec<serde_json::Value>,
    pending_approvals: Vec<serde_json::Value>,
    active_tasks: Vec<serde_json::Value>,
    controller_lease: Option<ControllerLease>,
    lease_epoch: u64,
    artifacts: BTreeMap<String, Vec<u8>>,
}

pub struct HostState {
    pub host_id: String,
    pub host_name: String,
    pub cert_fingerprint_sha256: String,
    pub remote_enabled: bool,
    pub max_artifact_bytes: usize,
    pub max_retained_events: usize,
    inner: Mutex<HostInner>,
    broadcaster: broadcast::Sender<HostEvent>,
    pub outbound_queue_capacity: usize,
    pub slow_consumer_delay_ms: AtomicU64,
    pub static_files: Option<HashMap<String, (String, Vec<u8>)>>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

fn sanitize_artifact_name(raw: Option<&str>) -> Result<String, &'static str> {
    let name = raw.unwrap_or("attachment.bin").trim();
    if name.contains("..") || name.contains('/') || name.contains('\\') || name.contains(':') {
        return Err("Client filesystem path components are rejected; provide basename only");
    }
    if name.is_empty() {
        return Ok("attachment.bin".to_string());
    }
    Ok(name.to_string())
}

impl HostState {
    pub fn new(host_name: &str, cert_fingerprint_sha256: String, remote_enabled: bool) -> Arc<Self> {
        let (tx, _) = broadcast::channel(512);
        Arc::new(Self {
            host_id: format!("host-{}", Uuid::now_v7()),
            host_name: host_name.to_string(),
            cert_fingerprint_sha256,
            remote_enabled,
            max_artifact_bytes: DEFAULT_MAX_ARTIFACT_BYTES,
            max_retained_events: 256,
            outbound_queue_capacity: 16,
            slow_consumer_delay_ms: AtomicU64::new(0),
            static_files: None,
            broadcaster: tx,
            inner: Mutex::new(HostInner {
                pairing_tickets: HashMap::new(),
                devices: HashMap::new(),
                token_index: HashMap::new(),
                command_receipts: HashMap::new(),
                side_effect_counts: HashMap::new(),
                events: VecDeque::new(),
                retained_floor_seq: 1,
                next_seq: 1,
                restore_epoch: 1,
                messages: Vec::new(),
                pending_approvals: vec![serde_json::json!({
                    "approval_id": "apr-initial-1",
                    "action": "git_commit",
                    "summary": "Commit verified patch on feature worktree",
                    "status": "pending"
                })],
                active_tasks: vec![serde_json::json!({
                    "task_id": "task-worker-1",
                    "title": "Analyze repository status",
                    "status": "running",
                    "worker": "main-bot"
                })],
                controller_lease: None,
                lease_epoch: 0,
                artifacts: BTreeMap::new(),
            }),
        })
    }

    pub fn with_static_files(mut self, files: HashMap<String, (String, Vec<u8>)>) -> Self {
        self.static_files = Some(files);
        self
    }

    /// Host-local IPC/owner call to create an expiring one-time pairing ticket.
    pub async fn issue_pairing_ticket(
        &self,
        role: DeviceRole,
        ttl_ms: u64,
        host_approved: bool,
    ) -> PairingTicketInfo {
        let code = format!("PAIR-{}", &Uuid::new_v4().simple().to_string()[..10].to_uppercase());
        let expires_at_ms = now_ms().saturating_add(ttl_ms);
        let mut inner = self.inner.lock().await;
        inner.pairing_tickets.insert(
            code.clone(),
            PairingTicket {
                role: role.clone(),
                expires_at_ms,
                used: false,
                host_approved,
            },
        );
        PairingTicketInfo {
            pairing_code: code,
            host_id: self.host_id.clone(),
            cert_fingerprint_sha256: self.cert_fingerprint_sha256.clone(),
            expires_at_ms,
            role,
        }
    }

    /// Host-local owner revocation: rejects token and shuts down active WSS connections immediately.
    pub async fn revoke_device(&self, device_id: &str) -> Result<(), StatusCode> {
        let mut inner = self.inner.lock().await;
        let rec = inner.devices.get_mut(device_id).ok_or(StatusCode::NOT_FOUND)?;
        rec.revoked = true;
        let token_hash = rec.token_hash.clone();
        let _ = rec.revoke_tx.send(true);
        inner.token_index.remove(&token_hash);
        if let Some(lease) = &inner.controller_lease {
            if lease.holder_device_id == device_id {
                inner.controller_lease = None;
            }
        }
        drop(inner);
        self.emit_event(
            "device_revoked",
            "system",
            serde_json::json!({ "device_id": device_id }),
        )
        .await;
        Ok(())
    }

    pub async fn prune_events_before(&self, new_floor_seq: u64) {
        let mut inner = self.inner.lock().await;
        inner.retained_floor_seq = new_floor_seq.max(inner.retained_floor_seq);
        while let Some(front) = inner.events.front() {
            if front.seq < inner.retained_floor_seq {
                inner.events.pop_front();
            } else {
                break;
            }
        }
    }

    pub async fn emit_event(
        &self,
        kind: &str,
        conversation_id: &str,
        payload: serde_json::Value,
    ) -> HostEvent {
        let mut inner = self.inner.lock().await;
        let seq = inner.next_seq;
        inner.next_seq += 1;
        let event = HostEvent {
            seq,
            restore_epoch: inner.restore_epoch,
            kind: kind.to_string(),
            conversation_id: conversation_id.to_string(),
            payload,
        };
        inner.events.push_back(event.clone());
        while inner.events.len() > self.max_retained_events {
            inner.events.pop_front();
            if let Some(front) = inner.events.front() {
                inner.retained_floor_seq = front.seq;
            }
        }
        let _ = self.broadcaster.send(event.clone());
        event
    }

    pub async fn total_side_effects(&self, kind: &str) -> u64 {
        let inner = self.inner.lock().await;
        *inner.side_effect_counts.get(kind).unwrap_or(&0)
    }

    async fn snapshot_locked(&self, inner: &HostInner) -> SnapshotPayload {
        SnapshotPayload {
            host_id: self.host_id.clone(),
            restore_epoch: inner.restore_epoch,
            watermark_seq: inner.next_seq.saturating_sub(1),
            messages: inner.messages.clone(),
            pending_approvals: inner.pending_approvals.clone(),
            active_lease: inner.controller_lease.clone(),
            active_tasks: inner.active_tasks.clone(),
        }
    }

    async fn authenticate(
        &self,
        headers: &HeaderMap,
        query_token: Option<&str>,
    ) -> Result<(String, String, DeviceRole, watch::Receiver<bool>), (StatusCode, &'static str)> {
        reject_if_public_funnel(headers)?;

        // Security contract: Tailscale identity headers / tailnet source never grant Skiff authorization
        let bearer = headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
            .map(str::trim)
            .or(query_token);

        let raw_token = bearer.ok_or((
            StatusCode::UNAUTHORIZED,
            "Skiff device credential required; tailnet presence does not authorize",
        ))?;
        let token_hash = sha256_hex(raw_token.as_bytes());
        let mut inner = self.inner.lock().await;
        let device_id = inner
            .token_index
            .get(&token_hash)
            .cloned()
            .ok_or((StatusCode::UNAUTHORIZED, "Invalid or revoked device credential"))?;
        let rec = inner
            .devices
            .get_mut(&device_id)
            .ok_or((StatusCode::UNAUTHORIZED, "Unknown device"))?;
        if rec.revoked || rec.token_hash != token_hash {
            return Err((StatusCode::UNAUTHORIZED, "Device credential revoked or mismatched"));
        }
        rec.last_seen_ms = now_ms();
        Ok((
            rec.device_id.clone(),
            rec.name.clone(),
            rec.role.clone(),
            rec.revoke_tx.subscribe(),
        ))
    }
}

async fn funnel_guard_middleware(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    if let Err((code, msg)) = reject_if_public_funnel(req.headers()) {
        return (code, msg).into_response();
    }
    next.run(req).await
}

pub fn build_router(state: Arc<HostState>) -> Router {
    let mut router = Router::new()
        .route("/api/host-info", get(get_host_info))
        .route("/api/pairing/complete", post(complete_pairing))
        .route("/api/devices/{device_id}/revoke", post(revoke_device_http))
        .route("/api/snapshot", get(get_snapshot))
        .route("/api/lease/acquire", post(acquire_lease))
        .route("/api/lease/release", post(release_lease))
        .route("/api/commands", post(submit_command))
        .route("/api/artifacts", post(upload_artifact))
        .route("/api/artifacts/{sha256}", get(download_artifact))
        .route("/ws", get(ws_handler));

    if state.static_files.is_some() {
        router = router
            .route("/", get(serve_static_index))
            .route("/{*path}", get(serve_static_path));
    }
    router
        .layer(axum::middleware::from_fn(funnel_guard_middleware))
        .with_state(state)
}

async fn serve_static_index(State(state): State<Arc<HostState>>) -> Response {
    serve_static_lookup(&state, "index.html")
}

async fn serve_static_path(
    State(state): State<Arc<HostState>>,
    AxumPath(path): AxumPath<String>,
) -> Response {
    serve_static_lookup(&state, path.trim_start_matches('/'))
}

fn serve_static_lookup(state: &HostState, key: &str) -> Response {
    if let Some(files) = &state.static_files {
        if let Some((ct, bytes)) = files.get(key) {
            return (
                StatusCode::OK,
                [(axum::http::header::CONTENT_TYPE, ct.as_str())],
                bytes.clone(),
            )
                .into_response();
        }
    }
    StatusCode::NOT_FOUND.into_response()
}

async fn get_host_info(State(state): State<Arc<HostState>>, headers: HeaderMap) -> Response {
    if let Err((code, msg)) = reject_if_public_funnel(&headers) {
        return (code, msg).into_response();
    }
    Json(serde_json::json!({
        "host_id": state.host_id,
        "host_name": state.host_name,
        "protocol_version": PROTOCOL_VERSION,
        "cert_fingerprint_sha256": state.cert_fingerprint_sha256,
        "remote_enabled": state.remote_enabled,
        "tailnet_is_auth": false
    }))
    .into_response()
}

async fn complete_pairing(
    State(state): State<Arc<HostState>>,
    headers: HeaderMap,
    Json(req): Json<PairingCompleteRequest>,
) -> Response {
    if let Err((code, msg)) = reject_if_public_funnel(&headers) {
        return (code, msg).into_response();
    }
    let now = now_ms();
    let mut inner = state.inner.lock().await;
    let ticket = match inner.pairing_tickets.get_mut(&req.pairing_code) {
        Some(t) => t,
        None => return (StatusCode::UNAUTHORIZED, "Unknown pairing code").into_response(),
    };
    if !ticket.host_approved {
        return (StatusCode::FORBIDDEN, "Host approval pending or denied").into_response();
    }
    if ticket.used {
        return (StatusCode::CONFLICT, "Pairing code already consumed").into_response();
    }
    if now > ticket.expires_at_ms {
        return (StatusCode::GONE, "Pairing code expired").into_response();
    }
    ticket.used = true;
    let role = ticket.role.clone();

    // Full 128-bit UUID prevents same-millisecond device_id collisions (CDX-W3-001)
    let device_id = format!("dev-{}", Uuid::new_v4().simple());
    if inner.devices.contains_key(&device_id) {
        return (StatusCode::CONFLICT, "Generated device_id collision; retry pairing").into_response();
    }
    let raw_token = format!("skf_{}", Uuid::new_v4().simple());
    let token_hash = sha256_hex(raw_token.as_bytes());
    let (revoke_tx, _) = watch::channel(false);

    inner.token_index.insert(token_hash.clone(), device_id.clone());
    inner.devices.insert(
        device_id.clone(),
        DeviceRecord {
            device_id: device_id.clone(),
            name: req.device_name,
            role: role.clone(),
            token_hash,
            revoked: false,
            last_seen_ms: now,
            revoke_tx,
        },
    );

    (
        StatusCode::OK,
        Json(PairingCompleteResponse {
            host_id: state.host_id.clone(),
            device_id,
            role,
            token: raw_token,
            cert_fingerprint_sha256: state.cert_fingerprint_sha256.clone(),
            protocol_version: PROTOCOL_VERSION.to_string(),
        }),
    )
        .into_response()
}

async fn revoke_device_http(
    State(state): State<Arc<HostState>>,
    headers: HeaderMap,
    AxumPath(device_id): AxumPath<String>,
) -> Response {
    let (_actor_id, _, role, _) = match state.authenticate(&headers, None).await {
        Ok(v) => v,
        Err((code, msg)) => return (code, msg).into_response(),
    };
    if role != DeviceRole::Full {
        return (StatusCode::FORBIDDEN, "Full role required to revoke devices").into_response();
    }
    match state.revoke_device(&device_id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(code) => code.into_response(),
    }
}

async fn get_snapshot(State(state): State<Arc<HostState>>, headers: HeaderMap) -> Response {
    if let Err((code, msg)) = state.authenticate(&headers, None).await {
        return (code, msg).into_response();
    }
    let inner = state.inner.lock().await;
    let snap = state.snapshot_locked(&inner).await;
    Json(snap).into_response()
}

async fn acquire_lease(State(state): State<Arc<HostState>>, headers: HeaderMap) -> Response {
    let (device_id, _, role, _) = match state.authenticate(&headers, None).await {
        Ok(v) => v,
        Err((code, msg)) => return (code, msg).into_response(),
    };
    if role == DeviceRole::ReadOnly {
        return (StatusCode::FORBIDDEN, "Read-only device cannot acquire controller lease").into_response();
    }
    let mut inner = state.inner.lock().await;
    if let Some(current) = &inner.controller_lease {
        if current.holder_device_id != device_id {
            return (
                StatusCode::CONFLICT,
                Json(serde_json::json!({
                    "error": "lease_held_by_other",
                    "holder_device_id": current.holder_device_id,
                    "lease_epoch": current.lease_epoch
                })),
            )
                .into_response();
        }
        return Json(current.clone()).into_response();
    }
    inner.lease_epoch += 1;
    let lease = ControllerLease {
        holder_device_id: device_id,
        lease_epoch: inner.lease_epoch,
        acquired_at_ms: now_ms(),
    };
    inner.controller_lease = Some(lease.clone());
    drop(inner);
    state
        .emit_event("lease_changed", "system", serde_json::json!(lease))
        .await;
    Json(lease).into_response()
}

async fn release_lease(State(state): State<Arc<HostState>>, headers: HeaderMap) -> Response {
    let (device_id, _, _, _) = match state.authenticate(&headers, None).await {
        Ok(v) => v,
        Err((code, msg)) => return (code, msg).into_response(),
    };
    let mut inner = state.inner.lock().await;
    if let Some(current) = &inner.controller_lease {
        if current.holder_device_id != device_id {
            return (StatusCode::CONFLICT, "Only lease holder may release lease").into_response();
        }
        inner.controller_lease = None;
    }
    drop(inner);
    state
        .emit_event("lease_changed", "system", serde_json::json!(null))
        .await;
    StatusCode::NO_CONTENT.into_response()
}

async fn submit_command(
    State(state): State<Arc<HostState>>,
    headers: HeaderMap,
    Json(env): Json<CommandEnvelope>,
) -> Response {
    let (auth_device_id, _, role, _) = match state.authenticate(&headers, None).await {
        Ok(v) => v,
        Err((code, msg)) => return (code, msg).into_response(),
    };
    if env.protocol_version != PROTOCOL_VERSION {
        return (StatusCode::BAD_REQUEST, "Unsupported protocol_version").into_response();
    }
    if env.host_id != state.host_id {
        return (StatusCode::CONFLICT, "Mismatched host_id").into_response();
    }
    if env.actor_device_id != auth_device_id {
        return (StatusCode::FORBIDDEN, "Envelope actor_device_id mismatches credential").into_response();
    }
    if !role.can_execute_command(&env.kind) {
        return (StatusCode::FORBIDDEN, "Device role not permitted for command").into_response();
    }

    let mut inner = state.inner.lock().await;
    // Check command deduplication BEFORE lease or execution check on replay
    if let Some(existing) = inner.command_receipts.get(&env.command_id) {
        let mut replay = existing.clone();
        replay.deduplicated = true;
        return (StatusCode::OK, Json(replay)).into_response();
    }

    if DeviceRole::requires_controller_lease(&env.kind) {
        match &inner.controller_lease {
            Some(lease) if lease.holder_device_id == auth_device_id => {}
            Some(lease) => {
                return (
                    StatusCode::CONFLICT,
                    Json(serde_json::json!({
                        "error": "lease_held_by_other",
                        "holder_device_id": lease.holder_device_id
                    })),
                )
                    .into_response();
            }
            None => {
                // Auto-grant exclusive controller lease if currently unowned
                inner.lease_epoch += 1;
                inner.controller_lease = Some(ControllerLease {
                    holder_device_id: auth_device_id.clone(),
                    lease_epoch: inner.lease_epoch,
                    acquired_at_ms: now_ms(),
                });
            }
        }
    }

    let count_entry = inner.side_effect_counts.entry(env.kind.clone()).or_insert(0);
    *count_entry += 1;
    let count_val = *count_entry;

    let mut events_to_emit: Vec<(String, String, serde_json::Value)> = Vec::new();
    let result_payload = match env.kind.as_str() {
        "send_message" => {
            let text = env
                .payload
                .get("text")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let attachment_id = env.payload.get("artifact_id").cloned();
            let user_msg = serde_json::json!({
                "id": format!("msg-u-{}", count_val),
                "role": "user",
                "text": text,
                "artifact_id": attachment_id,
                "command_id": env.command_id,
                "author_device_id": auth_device_id
            });
            inner.messages.push(user_msg.clone());
            events_to_emit.push((
                "message_created".into(),
                env.target_id.clone(),
                user_msg.clone(),
            ));

            let assistant_msg = serde_json::json!({
                "id": format!("msg-a-{}", count_val),
                "role": "assistant",
                "text": format!("Host processed: {}", text),
                "streamed": true
            });
            inner.messages.push(assistant_msg.clone());
            events_to_emit.push((
                "agent_delta".into(),
                env.target_id.clone(),
                serde_json::json!({
                    "message_id": assistant_msg["id"],
                    "delta": format!("Host processed: "),
                }),
            ));
            events_to_emit.push((
                "agent_complete".into(),
                env.target_id.clone(),
                assistant_msg,
            ));
            serde_json::json!({ "accepted": true, "message_id": user_msg["id"] })
        }
        "approve" => {
            let approval_id = env
                .payload
                .get("approval_id")
                .and_then(|v| v.as_str())
                .unwrap_or("apr-initial-1")
                .to_string();
            let decision = env
                .payload
                .get("decision")
                .and_then(|v| v.as_str())
                .unwrap_or("approved")
                .to_string();
            for apr in &mut inner.pending_approvals {
                if apr.get("approval_id").and_then(|v| v.as_str()) == Some(approval_id.as_str()) {
                    apr["status"] = serde_json::json!(decision);
                }
            }
            events_to_emit.push((
                "approval_resolved".into(),
                env.target_id.clone(),
                serde_json::json!({ "approval_id": approval_id, "decision": decision }),
            ));
            serde_json::json!({ "approval_id": approval_id, "decision": decision })
        }
        _ => serde_json::json!({ "ok": true }),
    };

    let receipt = CommandReceipt {
        command_id: env.command_id.clone(),
        host_id: state.host_id.clone(),
        host_seq: inner.next_seq,
        status: "applied".to_string(),
        side_effect_count: count_val,
        deduplicated: false,
        result_payload,
    };
    inner.command_receipts.insert(env.command_id.clone(), receipt.clone());
    drop(inner);

    for (k, cid, pl) in events_to_emit {
        state.emit_event(&k, &cid, pl).await;
    }

    (StatusCode::OK, Json(receipt)).into_response()
}

#[derive(Deserialize)]
struct ArtifactQuery {
    name: Option<String>,
}

async fn upload_artifact(
    State(state): State<Arc<HostState>>,
    headers: HeaderMap,
    Query(q): Query<ArtifactQuery>,
    body: Bytes,
) -> Response {
    let (_, _, role, _) = match state.authenticate(&headers, None).await {
        Ok(v) => v,
        Err((code, msg)) => return (code, msg).into_response(),
    };
    if role == DeviceRole::ReadOnly {
        return (StatusCode::FORBIDDEN, "Read-only role cannot upload artifacts").into_response();
    }
    if body.len() > state.max_artifact_bytes {
        return (StatusCode::PAYLOAD_TOO_LARGE, "Artifact exceeds host limit").into_response();
    }
    let sanitized_name = match sanitize_artifact_name(q.name.as_deref()) {
        Ok(n) => n,
        Err(msg) => return (StatusCode::BAD_REQUEST, msg).into_response(),
    };
    let digest = sha256_hex(&body);
    let mut inner = state.inner.lock().await;
    inner.artifacts.insert(digest.clone(), body.to_vec());
    let resp = ArtifactUploadResponse {
        artifact_id: format!("art-{}", &digest[..12]),
        sha256: digest,
        byte_len: body.len(),
        sanitized_name,
    };
    (StatusCode::OK, Json(resp)).into_response()
}

async fn download_artifact(
    State(state): State<Arc<HostState>>,
    headers: HeaderMap,
    AxumPath(sha256): AxumPath<String>,
) -> Response {
    if let Err((code, msg)) = state.authenticate(&headers, None).await {
        return (code, msg).into_response();
    }
    let inner = state.inner.lock().await;
    match inner.artifacts.get(&sha256) {
        Some(data) => (
            StatusCode::OK,
            [(axum::http::header::CONTENT_TYPE, "application/octet-stream")],
            data.clone(),
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[derive(Deserialize)]
struct WsQuery {
    cursor: Option<u64>,
    token: Option<String>,
    filter_kind: Option<String>,
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<HostState>>,
    headers: HeaderMap,
    Query(q): Query<WsQuery>,
) -> Response {
    let (device_id, _name, _role, revoke_rx) =
        match state.authenticate(&headers, q.token.as_deref()).await {
            Ok(v) => v,
            Err((code, msg)) => return (code, msg).into_response(),
        };

    ws.on_upgrade(move |socket| {
        handle_ws_connection(socket, state, device_id, q.cursor, q.filter_kind, revoke_rx)
    })
}

async fn handle_ws_connection(
    socket: WebSocket,
    state: Arc<HostState>,
    _device_id: String,
    cursor: Option<u64>,
    filter_kind: Option<String>,
    mut revoke_rx: watch::Receiver<bool>,
) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    let mut rx = state.broadcaster.subscribe();

    // Check cursor / replay or snapshot_required
    let mut initial_frames: Vec<ServerWsFrame> = Vec::new();
    let mut last_sent_seq = 0u64;
    {
        let inner = state.inner.lock().await;
        let requested_cursor = cursor.unwrap_or(0);
        if requested_cursor > 0 && requested_cursor.saturating_add(1) < inner.retained_floor_seq {
            let snap = state.snapshot_locked(&inner).await;
            last_sent_seq = snap.watermark_seq;
            initial_frames.push(ServerWsFrame {
                frame_type: "snapshot_required".to_string(),
                event: None,
                snapshot: Some(snap),
                reason: Some(format!(
                    "requested cursor {} older than retained floor {}",
                    requested_cursor, inner.retained_floor_seq
                )),
            });
        } else {
            for ev in &inner.events {
                if ev.seq > requested_cursor {
                    if filter_kind.as_deref().is_none_or(|k| k == ev.kind) {
                        initial_frames.push(ServerWsFrame {
                            frame_type: "event".to_string(),
                            event: Some(ev.clone()),
                            snapshot: None,
                            reason: None,
                        });
                    }
                    last_sent_seq = ev.seq;
                }
            }
        }
    }

    for frame in initial_frames {
        let json = serde_json::to_string(&frame).unwrap();
        let send_fut = tokio::time::timeout(
            std::time::Duration::from_millis(500),
            ws_tx.send(Message::Text(json.into())),
        );
        tokio::select! {
            biased;
            changed = revoke_rx.changed() => {
                if changed.is_ok() && *revoke_rx.borrow() {
                    let _ = tokio::time::timeout(std::time::Duration::from_millis(50), ws_tx.send(Message::Close(None))).await;
                    return;
                }
            }
            res = send_fut => {
                if !matches!(res, Ok(Ok(()))) {
                    return;
                }
            }
        }
    }

    // Bounded per-client queue to test backpressure instead of unbounded memory growth
    let (q_tx, mut q_rx) = mpsc::channel::<ServerWsFrame>(state.outbound_queue_capacity);
    let forward_state = state.clone();
    let forwarder = tokio::spawn(async move {
        let mut seen_seq = last_sent_seq;
        loop {
            match rx.recv().await {
                Ok(ev) => {
                    if ev.seq <= seen_seq {
                        continue;
                    }
                    seen_seq = ev.seq;
                    if let Some(ref fk) = filter_kind {
                        if &ev.kind != fk {
                            continue;
                        }
                    }
                    let frame = ServerWsFrame {
                        frame_type: "event".to_string(),
                        event: Some(ev),
                        snapshot: None,
                        reason: None,
                    };
                    // Reserve final slot for backpressure_snapshot_required so slow clients always receive explicit snapshot fallback
                    if q_tx.capacity() <= 1 {
                        let inner = forward_state.inner.lock().await;
                        let snap = forward_state.snapshot_locked(&inner).await;
                        let _ = q_tx.try_send(ServerWsFrame {
                            frame_type: "backpressure_snapshot_required".to_string(),
                            event: None,
                            snapshot: Some(snap),
                            reason: Some("bounded outbound queue full".to_string()),
                        });
                        break;
                    }
                    let _ = q_tx.try_send(frame);
                }
                Err(broadcast::error::RecvError::Lagged(_)) => {
                    let inner = forward_state.inner.lock().await;
                    let snap = forward_state.snapshot_locked(&inner).await;
                    let _ = q_tx.try_send(ServerWsFrame {
                        frame_type: "snapshot_required".to_string(),
                        event: None,
                        snapshot: Some(snap),
                        reason: Some("broadcast lagged".to_string()),
                    });
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    loop {
        tokio::select! {
            biased;
            changed = revoke_rx.changed() => {
                if changed.is_ok() && *revoke_rx.borrow() {
                    let _ = tokio::time::timeout(std::time::Duration::from_millis(50), ws_tx.send(Message::Close(None))).await;
                    break;
                }
            }
            maybe_frame = q_rx.recv() => {
                let Some(frame) = maybe_frame else { break; };
                let delay = state.slow_consumer_delay_ms.load(Ordering::Relaxed);
                if delay > 0 {
                    tokio::select! {
                        biased;
                        changed = revoke_rx.changed() => {
                            if changed.is_ok() && *revoke_rx.borrow() {
                                let _ = tokio::time::timeout(std::time::Duration::from_millis(50), ws_tx.send(Message::Close(None))).await;
                                break;
                            }
                        }
                        _ = tokio::time::sleep(std::time::Duration::from_millis(delay)) => {}
                    }
                }
                let json = serde_json::to_string(&frame).unwrap();
                let write_fut = tokio::time::timeout(
                    std::time::Duration::from_millis(500),
                    ws_tx.send(Message::Text(json.into())),
                );
                tokio::select! {
                    biased;
                    changed = revoke_rx.changed() => {
                        if changed.is_ok() && *revoke_rx.borrow() {
                            let _ = tokio::time::timeout(std::time::Duration::from_millis(50), ws_tx.send(Message::Close(None))).await;
                            break;
                        }
                    }
                    res = write_fut => {
                        if !matches!(res, Ok(Ok(()))) {
                            break;
                        }
                    }
                }
            }
            incoming = ws_rx.next() => {
                match incoming {
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {}
                    Some(Err(_)) => break,
                }
            }
        }
    }

    forwarder.abort();
}

pub struct RunningHttpsServer {
    pub addr: SocketAddr,
    pub cert_der: Vec<u8>,
    pub cert_fingerprint_sha256: String,
    pub state: Arc<HostState>,
    shutdown_tx: Option<watch::Sender<bool>>,
    join: Option<tokio::task::JoinHandle<()>>,
}

impl RunningHttpsServer {
    #[allow(deprecated)]
    pub async fn start(
        bind_policy: RemoteBindPolicy,
        allow_public_exposure: bool,
        port: u16,
        static_files: Option<HashMap<String, (String, Vec<u8>)>>,
    ) -> Result<Self, String> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let bind_ip = bind_policy.validate(allow_public_exposure)?;
        let remote_enabled = matches!(bind_policy, RemoteBindPolicy::ExplicitRemoteOptIn { .. });

        let certified = generate_simple_self_signed(vec![
            "localhost".to_string(),
            "127.0.0.1".to_string(),
        ])
        .map_err(|e| format!("rcgen failed: {e}"))?;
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

        let mut raw_state = HostState::new("skiff-host-spike", cert_fp.clone(), remote_enabled);
        if let Some(files) = static_files {
            raw_state = Arc::new(
                Arc::try_unwrap(raw_state)
                    .ok()
                    .expect("single ref")
                    .with_static_files(files),
            );
        }
        let app = build_router(raw_state.clone());

        let listener = TcpListener::bind(SocketAddr::new(bind_ip, port))
            .await
            .map_err(|e| format!("bind failed: {e}"))?;
        let local_addr = listener.local_addr().map_err(|e| e.to_string())?;
        let (shutdown_tx, mut shutdown_rx) = watch::channel(false);

        let join = tokio::spawn(async move {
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
                        tokio::spawn(async move {
                            let Ok(tls_stream) = acceptor.accept(stream).await else { return; };
                            let io = TokioIo::new(tls_stream);
                            let svc = hyper::service::service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                                let mut app = app.clone();
                                async move { app.call(req).await }
                            });
                            let _ = HyperBuilder::new(TokioExecutor::new())
                                .serve_connection_with_upgrades(io, svc)
                                .await;
                        });
                    }
                }
            }
        });

        Ok(Self {
            addr: local_addr,
            cert_der: cert_der_bytes,
            cert_fingerprint_sha256: cert_fp,
            state: raw_state,
            shutdown_tx: Some(shutdown_tx),
            join: Some(join),
        })
    }
}

impl Drop for RunningHttpsServer {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(true);
        }
        if let Some(j) = self.join.take() {
            j.abort();
        }
    }
}
