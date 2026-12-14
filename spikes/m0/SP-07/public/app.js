const DRAFT_KEY = "skiff_sp07_offline_draft_queue";
const CREDS_KEY = "skiff_sp07_device_creds";

const state = {
  creds: null,
  ws: null,
  lastSeq: 0,
  offlineForced: false,
  messages: [],
  approvals: [],
  tasks: [],
  pendingArtifact: null,
  swRegistered: false,
  reconnectCount: 0,
  dedupReplayObserved: false,
  snapshotFallbackCount: 0,
  isFlushing: false,
  flushRequested: false,
  hostNotice: "",
};

const els = {
  secureBadge: document.getElementById("secure-badge"),
  hostSelect: document.getElementById("host-select"),
  connStatus: document.getElementById("conn-status"),
  offlineBanner: document.getElementById("offline-banner"),
  bannerLabel: document.getElementById("banner-label"),
  draftCount: document.getElementById("draft-count"),
  authCard: document.getElementById("auth-card"),
  pairingInput: document.getElementById("pairing-code-input"),
  pairBtn: document.getElementById("pair-btn"),
  authError: document.getElementById("auth-error"),
  chatFeed: document.getElementById("chat-feed"),
  approvalList: document.getElementById("approval-list"),
  taskList: document.getElementById("task-list"),
  msgInput: document.getElementById("msg-input"),
  fileInput: document.getElementById("file-input"),
  attachedLabel: document.getElementById("attached-label"),
  toggleOfflineBtn: document.getElementById("toggle-offline-btn"),
  simBgBtn: document.getElementById("sim-bg-btn"),
  composerForm: document.getElementById("composer-form"),
  diagJson: document.getElementById("diag-json"),
};

function makeUuid() {
  if (crypto && crypto.randomUUID) return crypto.randomUUID();
  return "cmd-" + Date.now() + "-" + Math.random().toString(16).slice(2);
}

function loadDraftQueue() {
  try {
    return JSON.parse(localStorage.getItem(DRAFT_KEY) || "[]");
  } catch {
    return [];
  }
}

function saveDraftQueue(items) {
  localStorage.setItem(DRAFT_KEY, JSON.stringify(items));
  els.draftCount.textContent = String(items.length);
}

function setTab(tabName) {
  for (const panel of document.querySelectorAll(".tab-panel")) {
    panel.classList.toggle("hidden", panel.id !== `tab-${tabName}`);
  }
  for (const btn of document.querySelectorAll(".nav-btn")) {
    btn.classList.toggle("active", btn.dataset.tab === tabName);
  }
}

function renderAll() {
  els.secureBadge.textContent = window.isSecureContext ? "Secure TLS" : "Insecure";
  els.secureBadge.className = window.isSecureContext ? "pill pill-ok" : "pill pill-err";

  // Conversation (User RIGHT bubble, Agent LEFT open body)
  els.chatFeed.innerHTML = "";
  for (const m of state.messages) {
    const div = document.createElement("div");
    div.className = m.role === "user" ? "msg-user" : "msg-agent";
    div.dataset.msgId = m.id || "";
    div.textContent = m.artifact_id ? `${m.text} [artifact:${m.artifact_id}]` : m.text;
    els.chatFeed.appendChild(div);
  }

  // Approvals (safe textContent DOM creation; never innerHTML)
  els.approvalList.innerHTML = "";
  for (const apr of state.approvals) {
    const row = document.createElement("div");
    row.className = "approval-item";

    const header = document.createElement("div");
    const strong = document.createElement("strong");
    strong.textContent = String(apr.action || "");
    const statusSpan = document.createElement("span");
    statusSpan.className = "apr-status";
    statusSpan.textContent = String(apr.status || "");
    header.appendChild(strong);
    header.appendChild(document.createTextNode(" — "));
    header.appendChild(statusSpan);

    const summary = document.createElement("div");
    summary.className = "muted";
    summary.textContent = String(apr.summary || "");

    row.appendChild(header);
    row.appendChild(summary);

    if (apr.status === "pending") {
      const btn = document.createElement("button");
      btn.className = "btn-primary";
      btn.textContent = "Approve";
      btn.dataset.approveId = apr.approval_id;
      btn.onclick = () => submitApproval(apr.approval_id, "approved");
      row.appendChild(btn);
    }
    els.approvalList.appendChild(row);
  }

  // Tasks
  els.taskList.innerHTML = "";
  for (const t of state.tasks) {
    const div = document.createElement("div");
    div.className = "task-item";
    div.textContent = `[${t.status}] ${t.title} (${t.worker})`;
    els.taskList.appendChild(div);
  }

  els.diagJson.textContent = JSON.stringify(
    {
      isSecureContext: window.isSecureContext,
      swRegistered: state.swRegistered,
      hostId: state.creds?.host_id || null,
      deviceId: state.creds?.device_id || null,
      lastSeq: state.lastSeq,
      reconnectCount: state.reconnectCount,
      dedupReplayObserved: state.dedupReplayObserved,
      snapshotFallbackCount: state.snapshotFallbackCount,
      hostNotice: state.hostNotice,
      localCliExecution: "NOT_SUPPORTED_ON_MOBILE",
    },
    null,
    2
  );
  saveDraftQueue(loadDraftQueue());
}

async function apiFetch(path, opts = {}) {
  const headers = new Headers(opts.headers || {});
  if (state.creds?.token) {
    headers.set("Authorization", `Bearer ${state.creds.token}`);
  }
  return fetch(path, { ...opts, headers });
}

async function refreshSnapshot() {
  if (!state.creds) return;
  const resp = await apiFetch("/api/snapshot");
  if (!resp.ok) throw new Error(`Snapshot HTTP ${resp.status}`);
  const snap = await resp.json();
  state.lastSeq = Math.max(state.lastSeq, snap.watermark_seq || 0);
  state.messages = snap.messages || [];
  state.approvals = snap.pending_approvals || [];
  state.tasks = snap.active_tasks || [];
  renderAll();
}

function connectWs() {
  if (!state.creds || state.offlineForced) return;
  if (state.ws) {
    try { state.ws.close(); } catch {}
  }
  const proto = location.protocol === "https:" ? "wss:" : "ws:";
  const url = `${proto}//${location.host}/ws?cursor=${state.lastSeq}&token=${encodeURIComponent(state.creds.token)}`;
  const ws = new WebSocket(url);
  state.ws = ws;

  ws.onopen = async () => {
    els.connStatus.textContent = "Connected";
    els.connStatus.className = "pill pill-ok";
    els.offlineBanner.classList.add("hidden");
    await flushOfflineDrafts();
  };

  ws.onmessage = (ev) => {
    const frame = JSON.parse(ev.data);
    if (
      (frame.frame_type === "snapshot_required" || frame.frame_type === "backpressure_snapshot_required") &&
      frame.snapshot
    ) {
      state.snapshotFallbackCount += 1;
      state.lastSeq = frame.snapshot.watermark_seq;
      state.messages = frame.snapshot.messages || [];
      state.approvals = frame.snapshot.pending_approvals || [];
      state.tasks = frame.snapshot.active_tasks || [];
      renderAll();
      if (frame.frame_type === "backpressure_snapshot_required") {
        setTimeout(() => connectWs(), 150);
      }
      return;
    }
    if (frame.frame_type === "event" && frame.event) {
      const e = frame.event;
      state.lastSeq = Math.max(state.lastSeq, e.seq);
      if (e.kind === "message_created" || e.kind === "agent_complete") {
        if (!state.messages.some((m) => m.id === e.payload.id)) {
          state.messages.push(e.payload);
        }
      } else if (e.kind === "approval_resolved") {
        state.approvals = state.approvals.map((a) =>
          a.approval_id === e.payload.approval_id ? { ...a, status: e.payload.decision } : a
        );
      }
      renderAll();
    }
  };

  ws.onclose = () => {
    els.connStatus.textContent = "Offline";
    els.connStatus.className = "pill pill-err";
    els.offlineBanner.classList.remove("hidden");
  };
}

async function sendCommand(commandId, kind, payload) {
  const env = {
    command_id: commandId,
    host_id: state.creds.host_id,
    protocol_version: "1",
    actor_device_id: state.creds.device_id,
    target_id: "bot-main",
    kind,
    payload,
  };
  const resp = await apiFetch("/api/commands", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(env),
  });
  if (!resp.ok) {
    throw new Error(`Command failed HTTP ${resp.status}`);
  }
  const receipt = await resp.json();
  if (receipt.deduplicated) {
    state.dedupReplayObserved = true;
  }
  return receipt;
}

async function submitApproval(approvalId, decision) {
  await sendCommand(makeUuid(), "approve", { approval_id: approvalId, decision });
  await refreshSnapshot();
}

async function flushOfflineDrafts() {
  if (state.offlineForced || !state.creds) return;
  if (state.isFlushing) {
    state.flushRequested = true;
    return;
  }
  state.isFlushing = true;
  try {
    do {
      state.flushRequested = false;
      const snapshot = loadDraftQueue();
      if (snapshot.length === 0) break;
      for (const item of snapshot) {
        if (state.offlineForced) break;
        try {
          await sendCommand(item.command_id, "send_message", item.payload);
          if (item.verifyDedupRetry) {
            await sendCommand(item.command_id, "send_message", item.payload);
          }
          // Remove ONLY acknowledged command_id from the LATEST queue so concurrent adds are preserved (CDX-W3R2-001)
          saveDraftQueue(loadDraftQueue().filter((x) => x.command_id !== item.command_id));
        } catch {
          // Leave unacknowledged draft persisted; continue/retry on next reconnect
        }
      }
    } while (state.flushRequested && !state.offlineForced);
    await refreshSnapshot();
  } finally {
    state.isFlushing = false;
  }
}

els.hostSelect.addEventListener("change", () => {
  if (els.hostSelect.value === "backup") {
    state.hostNotice = "Demo fixture host unavailable (primary remains active)";
    els.bannerLabel.textContent = state.hostNotice;
    els.offlineBanner.classList.remove("hidden");
  } else {
    state.hostNotice = "";
    els.bannerLabel.textContent = "Disconnected";
    els.offlineBanner.classList.add("hidden");
  }
  renderAll();
});

els.pairBtn.addEventListener("click", async () => {
  els.authError.textContent = "";
  try {
    const resp = await fetch("/api/pairing/complete", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        pairing_code: els.pairingInput.value.trim(),
        device_name: "mobile-pwa-client",
      }),
    });
    if (!resp.ok) {
      els.authError.textContent = `Pairing denied (${resp.status})`;
      return;
    }
    state.creds = await resp.json();
    localStorage.setItem(CREDS_KEY, JSON.stringify(state.creds));
    els.authCard.classList.add("hidden");
    setTab("bots");
    await refreshSnapshot();
    connectWs();
  } catch (err) {
    els.authError.textContent = String(err);
  }
});

els.fileInput.addEventListener("change", async (e) => {
  const file = e.target.files && e.target.files[0];
  if (!file || !state.creds) return;
  const bytes = await file.arrayBuffer();
  const resp = await apiFetch(`/api/artifacts?name=${encodeURIComponent(file.name)}`, {
    method: "POST",
    body: bytes,
  });
  if (resp.ok) {
    state.pendingArtifact = await resp.json();
    els.attachedLabel.textContent = `Attached: ${state.pendingArtifact.sanitized_name} (${state.pendingArtifact.artifact_id})`;
  }
});

els.composerForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  const text = els.msgInput.value.trim();
  if (!text || !state.creds) return;
  const cmdId = makeUuid();
  const payload = {
    text,
    artifact_id: state.pendingArtifact ? state.pendingArtifact.artifact_id : null,
  };

  // Persist submission BEFORE network attempt so real transport loss NEVER drops drafts (CDX-W3-005)
  const q = loadDraftQueue();
  q.push({ command_id: cmdId, payload, verifyDedupRetry: true });
  saveDraftQueue(q);

  els.msgInput.value = "";
  state.pendingArtifact = null;
  els.attachedLabel.textContent = "";

  if (state.offlineForced) {
    renderAll();
    return;
  }

  try {
    await sendCommand(cmdId, "send_message", payload);
    // Remove ONLY acknowledged command_id from persistent queue
    saveDraftQueue(loadDraftQueue().filter((x) => x.command_id !== cmdId));
    await refreshSnapshot();
  } catch {
    els.connStatus.textContent = "Offline";
    els.connStatus.className = "pill pill-err";
    els.offlineBanner.classList.remove("hidden");
    renderAll();
  }
});

els.toggleOfflineBtn.addEventListener("click", async () => {
  state.offlineForced = !state.offlineForced;
  els.toggleOfflineBtn.textContent = state.offlineForced ? "Reconnect" : "Go Offline";
  if (state.offlineForced) {
    if (state.ws) state.ws.close();
    els.connStatus.textContent = "Offline";
    els.connStatus.className = "pill pill-err";
    els.offlineBanner.classList.remove("hidden");
  } else {
    state.reconnectCount += 1;
    await refreshSnapshot();
    connectWs();
  }
});

els.simBgBtn.addEventListener("click", async () => {
  state.reconnectCount += 1;
  await refreshSnapshot();
  connectWs();
});

window.addEventListener("online", () => {
  if (state.creds && !state.offlineForced) {
    state.reconnectCount += 1;
    flushOfflineDrafts().then(connectWs).catch(() => {});
  }
});

document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible" && state.creds && !state.offlineForced) {
    state.reconnectCount += 1;
    refreshSnapshot().then(connectWs).catch(() => {});
  }
});

for (const btn of document.querySelectorAll(".nav-btn")) {
  btn.addEventListener("click", () => setTab(btn.dataset.tab));
}

if ("serviceWorker" in navigator) {
  navigator.serviceWorker
    .register("/sw.js")
    .then(() => {
      state.swRegistered = true;
      renderAll();
    })
    .catch(() => {
      state.swRegistered = false;
      renderAll();
    });
}

window.__skiffMobileState = state;
renderAll();
