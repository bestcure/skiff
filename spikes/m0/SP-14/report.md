# SP-14: Cross-Device Integration & Physical Verification Kit

- **Spike ID**: `SP-14`
- **Current Verdict**:
  - **Windows Host & Loopback Multi-Client Harness**: **`PASS_WITH_CONSTRAINTS`** (`2/2` Release tests passed, `0` compiler warnings, `0` leftover temp folders)
  - **Physical MacBook / Real iPhone Safari-PWA / Live Tailscale Direct-DERP / Reboot**: **`Blocked — Pending Physical Hardware`** (execution automation kit ready under [`kit/`](kit/))
- **SP-13 Containment Boundary**: `SP-14` uses host-authoritative SQLite WAL persistence directly and **does not use or depend on unresolved `SP-13` backup-restore paths** (`SP-13` remains `REWORK_REQUIRED` per Wave 3 R4).
- **Performance Targets Boundary**: Existing initial targets (**Runtime Idle 50MB**, **Desktop Idle 200MB**, **Cold Startup 1.5s**, **Warm Startup 500ms**) and **24h / 72h stability soak** requirements remain unchanged.

---

## 1. Windows Harness Verified Coverage (`cross_device_tests.rs`, Release)

| Scenario | Verified Outcome |
|---|---|
| **Explicit Bind & Zero Public Funnel Policy** | Default `127.0.0.1` loopback; wildcard `0.0.0.0`, global IP (`8.8.8.8`), and `allow_public_exposure=true` refused; router-wide `funnel_guard_middleware` returns `403 Forbidden` across `/`, `/manifest.webmanifest`, `/sw.js`, `/icon.svg`, `/api/*`, and `tailscale-funnel-request`. |
| **1-Time Pairing & `Tailnet != Auth`** | Unauthenticated `/api/events` returned `401`; 1-time pairing code issued bearer token for `MacBook-Client` & `iPhone-PWA`; code reuse and expired codes rejected with `401`. |
| **Host-Authoritative Conversation & WSS Streaming** | Paired clients received real-time user + agent events over TLS-pinned WSS (`rustls` cert SHA-256 verification). |
| **Concurrent Atomic `command_id` Deduplication** | Single DB transaction deduplicated `4` simultaneous `tokio::join!` retries (`1` applied, `3` `duplicate=true`); payload mismatch under same `command_id` returned `409 Conflict`. |
| **Image / Artifact Upload & Cross-Client SHA-256 Sync** | Payloads `> 2 MiB` cleanly returned `413 Payload Too Large`; valid PNG upload/download verified byte-for-byte & SHA-256 equality across devices. |
| **Approval Request & Sync** | `request_approval` + `approve` synchronized `approval_resolved` visibility across clients cleanly. |
| **Live `portable-pty` Terminal & Exclusive `Controller Lease` Handoff** | Observe-only client terminal write rejected `403`; `MacBook-Client` acquired lease and executed real `cmd.exe` PTY (`SKIFF_W4_PTY_OK` streamed over WSS); handoff to `iPhone-PWA` blocked `MacBook-Client` (`403`) while `iPhone-PWA` succeeded (`200`) under shared `lease_op_lock`. |
| **Client UI Disconnect + Background Worker Continuity** | Closed `ws_mac`; background worker finished `bg-task-wave4` cleanly inside host SQLite WAL. |
| **Immediate Device Revocation** | Lock-coordinated WSS subscription + `send_ws_cancellable` (`biased;` select + bounded `50ms`/`25ms` close) terminated `ws_phone` under backlog burst (`<1s`, strict Close/EOF), cleared controller lease (`lease_changed`), and returned `401` before and after host restart. |
| **Cursor Expiry (`SnapshotRequired`) & WSS Gap Recovery** | Both HTTP `/api/events` and WSS `/ws` emitted `snapshot_required` carrying `messages` + `approvals` for `since=0` & `since=2` below floor AND under forced `RecvError::Lagged` (`>512` broadcast flood). |
| **Clean Async Host Shutdown & Restart Continuity** | Graceful async shutdown drained active HTTP connections, terminated deliberately open upgraded WSS sessions cleanly (`Close/EOF` asserted), killed/waited PTY child, and checkpointed WAL; restarted host preserved worker output, `MacBook` lease, approval resolution, structured dedup receipt (`duplicate=true`, `"x:y"` conflict `409`), artifact bytes, and `iPhone` `401` revocation; explicit temp folder removal asserted (`0` leftover folders). |
| **Keep-Alive RTT vs ADE Latency Separation** | Measured warm Keep-Alive HTTP loopback `keepalive_rtt_ms = 0.129 ms` separately from server-side `ade_proc_us = 24 us` (`0.024 ms`). |

---

## 2. Blocked Physical Hardware Scope & Provided Automation Kit

Windows harness results do **NOT** prove macOS, physical iPhone, or live Tailscale behavior. Physical hardware execution must follow:
- [`kit/start-windows-host.ps1`](kit/start-windows-host.ps1) — Explicit Tailnet/LAN IP Windows Host launcher (`Public Funnel` disabled, disposable temp TLS cert + SHA-256 pin)
- [`kit/run-macbook-wave4.sh`](kit/run-macbook-wave4.sh) — Automated MacBook verification using `PinnedHTTPSConnection` (SHA-256 cert pin enforced in `connect()` before credentials transmit, Keep-Alive RTT measurement, temporary detached worktrees for Wave 1/2 branches, output stored outside repo in `${TMPDIR:-/tmp}`, full IP/hostname/user masking, `sp13-recovery-posix` marked `SKIPPED (BLOCKED)`)
- [`kit/MACBOOK_RUNBOOK.md`](kit/MACBOOK_RUNBOOK.md) — Step-by-step Windows + MacBook guide (`~55–75 min`)
- [`kit/IPHONE_CHECKLIST.md`](kit/IPHONE_CHECKLIST.md) — Real iPhone Safari/PWA TLS trust (with consent/cleanup warning & restart cert-regeneration note), Standalone, keyboard, backgrounding, draft, upload, approval, and revocation checklist

---

## 3. Commands & Evidence Paths

```powershell
. .\scripts\env-msvc.ps1
cargo build --release --bin sp14_host --manifest-path .\spikes\m0\SP-14\Cargo.toml
cargo test --release --manifest-path .\spikes\m0\SP-14\Cargo.toml -- --nocapture
```

- Raw Windows test log: [`raw/sp14-windows-tests.log`](raw/sp14-windows-tests.log)
- Raw Windows metrics JSON: [`raw/sp14-windows-metrics.json`](raw/sp14-windows-metrics.json)
- Related ADR: [`ADR-014`](../../../docs/adr/ADR-014-cross-device-integration.md) (`Proposed`)
