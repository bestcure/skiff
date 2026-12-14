# SP-14: Cross-Device Integration & Physical Verification Kit

- **Spike ID**: `SP-14`
- **Current Verdict**:
  - **Windows Host & Loopback Multi-Client Harness**: **`PASS_WITH_CONSTRAINTS`** (`2/2` Release tests passed, `0` compiler warnings)
  - **Physical MacBook / Real iPhone Safari-PWA / Live Tailscale Direct-DERP / Reboot**: **`Blocked — Pending Physical Hardware`** (execution automation kit ready under [`kit/`](kit/))
- **SP-13 Containment Boundary**: `SP-14` uses host-authoritative SQLite WAL persistence directly and **does not use or depend on unresolved `SP-13` backup-restore paths** (`SP-13` remains `REWORK_REQUIRED` per Wave 3 R4).
- **Performance Targets Boundary**: Existing initial targets (**Runtime Idle 50MB**, **Desktop Idle 200MB**, **Cold Startup 1.5s**, **Warm Startup 500ms**) and **24h / 72h stability soak** requirements remain unchanged.

---

## 1. Windows Harness Verified Coverage (`cross_device_tests.rs`, Release)

| Scenario | Verified Outcome |
|---|---|
| **Explicit Bind & Zero Public Funnel Policy** | Default `127.0.0.1` loopback; wildcard `0.0.0.0`, global IP (`8.8.8.8`), and `allow_public_exposure=true` refused; `tailscale-funnel-ingress` header returned `403 Forbidden`. |
| **1-Time Pairing & `Tailnet != Auth`** | Unauthenticated `/api/events` returned `401`; 1-time pairing code issued bearer token for `MacBook-Client` & `iPhone-PWA`; code reuse and expired codes rejected with `401`. |
| **Host-Authoritative Conversation & WSS Streaming** | Paired clients received real-time user + agent events over TLS-pinned WSS (`rustls` cert SHA-256 verification). |
| **Offline Draft & `command_id` Deduplication** | Resending `cmd-msg-1` returned `duplicate=true` on the same `seq` without duplicating conversation rows. |
| **Image / Artifact Upload & Cross-Client SHA-256 Sync** | Uploaded binary fixture from mobile client, downloaded from desktop client, asserted byte-for-byte & SHA-256 equality. |
| **Approval Request & Sync** | `request_approval` + `approve` synchronized across clients cleanly. |
| **Live `portable-pty` Terminal & Exclusive `Controller Lease`** | Observe-only client terminal write rejected `403`; controller lease acquired -> real `cmd.exe` PTY output (`SKIFF_W4_PTY_OK`) streamed over WSS while peer write stayed blocked (`403`). |
| **Client UI Disconnect + Background Worker Continuity** | Closed `ws_mac`; background worker finished `bg-task-wave4` cleanly inside host SQLite WAL. |
| **Immediate Device Revocation** | Revoking `iPhone-PWA` terminated live WSS and returned `401` before and after host restart. |
| **Cursor Expiry (`SnapshotRequired`) & Host Restart Continuity** | Stale cursor below `retained_floor_seq` returned `SnapshotRequired`; stopping & restarting `RunningSp14Host` over the same SQLite WAL directory preserved conversation history and revoked device state. |
| **RTT vs ADE Latency Separation** | Measured loopback `loopback_rtt_ms = 2.44 ms` separately from server-side `ade_proc_us = 59 us` (`0.059 ms`). |

---

## 2. Blocked Physical Hardware Scope & Provided Automation Kit

Windows harness results do **NOT** prove macOS, physical iPhone, or live Tailscale behavior. Physical hardware execution must follow:
- [`kit/start-windows-host.ps1`](kit/start-windows-host.ps1) — Explicit Tailnet/LAN IP Windows Host launcher (`Public Funnel` disabled, disposable temp TLS cert + SHA-256 pin)
- [`kit/run-macbook-wave4.sh`](kit/run-macbook-wave4.sh) — Automated MacBook verification + sanitized artifact collection (marks `sp13-recovery-posix` `SKIPPED (BLOCKED)`)
- [`kit/MACBOOK_RUNBOOK.md`](kit/MACBOOK_RUNBOOK.md) — Step-by-step Windows + MacBook guide (`~55–75 min`)
- [`kit/IPHONE_CHECKLIST.md`](kit/IPHONE_CHECKLIST.md) — Real iPhone Safari/PWA TLS trust (with consent/cleanup warning), Standalone, keyboard, backgrounding, draft, upload, approval, and revocation checklist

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
