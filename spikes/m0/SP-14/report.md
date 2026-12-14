# SP-14: Cross-Device Integration & Physical Verification Kit

- **Spike ID**: `SP-14`
- **Current Verdict**:
  - **Windows Host & Loopback Multi-Client Harness**: **`PASS_WITH_CONSTRAINTS`** (`5/5` Release tests passed, `0` compiler warnings, `0` leftover temp folders; kit sanitizer `SP14_KIT_SANITIZER_ALL_PASS`; Windows launcher `SP14_WINDOWS_LAUNCHER_ALL_PASS`)
  - **Physical MacBook / Real iPhone Safari-PWA / Live Tailscale Direct-DERP / Reboot**: **`Blocked — Pending Physical Hardware`** (execution automation kit ready under [`kit/`](kit/))
- **SP-13 Containment Boundary**: `SP-14` uses host-authoritative SQLite WAL persistence directly and **does not use or depend on `SP-13` backup-restore paths**.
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
| **Immediate Device Revocation & `lease_changed` Cleanup** | Revocation terminated `ws_phone` under backlog burst (`<1s`, strict Close/EOF), cleared `controller_device_id` (`None`), emitted explicit `lease_changed` with `controller_device_id: null` (`CLD-W4R3-004`), and returned `401` before and after host restart. |
| **Race-Free `wait_for()` Cancellation & Bounded Queue (`CDX-W4R4-001`)** | `BlockingTestSink` (`Arc<Notify>`, zero sleeps) proved `WS_OUTBOUND_QUEUE_CAP = 64` saturation (`TrySendError::Full`) and `<250ms` cancellation on `Revoked`, `HostShutdown`, and `QueueOverflow`; `PrePollRevokeSink` deterministically proved signal arrival between dequeue and polling `send_text` cancels immediately (`Revoked`, `close_called=true`, `send_polled=false`). |
| **>64 Historical Backlog Replay & Live Continuity (`CDX-W4R4-002` / `CLD-W4R4-001`)** | Retained `WS_OUTBOUND_QUEUE_CAP = 64`; cancellation-aware `out_tx.reserve().await` replay replayed `260` DB events (`since=0`) + `10` concurrent live events in strict `1..=270` sequence order with `0` duplicates, `0` gaps, and `ws_queue_overflow_drops = 0` (`MAX_WS_REPLAY_EVENTS = 2000` snapshot fallback above limit). |
| **Real TCP/WSS Socket Backpressure Isolation (`CDX-W4R4-005`)** | Flooded `256 x 16 KiB` (~4 MiB) across `ws_healthy` + unread `ws_stalled`: `ws_healthy` received all `257` events (`SKIFF_HEALTHY_SENTINEL` `<1s`), asserted `ws_queue_overflow_drops >= 1` (`1` observed), stalled revocation completed in `6 ms` (`401` post-revoke), and shutdown completed inside `<1.5s` while `ws_stalled` stayed open until post-shutdown. |
| **Cursor Expiry (`SnapshotRequired`) & WSS Gap Recovery** | Both HTTP `/api/events` and WSS `/ws` emitted `snapshot_required` carrying `messages` + `approvals` for `since=0` & `since=2` below floor AND under forced `RecvError::Lagged` (`>512` broadcast flood with clean tail resubscribe). |
| **Clean Async Host Shutdown & Restart Continuity** | Combined `host.shutdown().await` + open upgraded WSS `Close/EOF` enforced inside a single `<1.5s` deadline (`CDX-W4R3-003`); `cleanup_resources()` waits concurrently under `800ms` via `join_all` and aborts lingering `ws_abort_handles` before killing PTY and checkpointing WAL; restarted host preserved state cleanly with `0` leftover temp folders. |
| **Keep-Alive RTT vs ADE Latency Separation** | Measured warm Keep-Alive HTTP loopback `keepalive_rtt_ms = 0.118 ms` separately from server-side `ade_proc_us = 22 us` (`0.022 ms`). |

---

## 2. Blocked Physical Hardware Scope & Verified Automation Kit

Windows harness results do **NOT** prove macOS, physical iPhone, or live Tailscale behavior. Physical hardware execution must follow:
- [`kit/start-windows-host.ps1`](kit/start-windows-host.ps1) & [`kit/test-windows-launcher.ps1`](kit/test-windows-launcher.ps1) — Explicit Tailnet/LAN IP Windows Host launcher (`Public Funnel` disabled, TCP port conflict guard, Release build + TCP endpoint healthcheck, `Quote-Win32Arg` space/Korean path escaping, and owned `skiff-run-*` subdirectory cleanup preserving caller `-DataDir` & user files across normal/error exits; verified by `sp14-launcher-tests.log`).
- [`kit/sanitize_log.py`](kit/sanitize_log.py) & [`kit/test-kit-sanitizer.sh`](kit/test-kit-sanitizer.sh) — Standalone UTF-8 stdin log sanitizer verified for Korean UTF-8, delimiter-safe literal path replacement, Tailnet/LAN/IPv6 redaction, `--fail-on-empty` exit `2`, parent-shell `missing_tools` JSON parity under restricted PATH, and exit code `42` preservation (`sp14-kit-tests.log`).
- [`kit/run-macbook-wave4.sh`](kit/run-macbook-wave4.sh) — Automated MacBook verification using standalone `sanitize_log.py`, parent-shell `MISSING_TOOLS` collection + Apple Silicon/Intel `00-summary.json`, `PinnedHTTPSConnection` (`/api/pair/complete`, SHA-256 cert pin enforced in `connect()`), temporary detached worktrees for Wave 1/2/3 branches (`sp13-recovery-posix` run strictly as an independent POSIX compile/test probe, never wired into `SP-14`), output stored outside repo in `${TMPDIR:-/tmp}`.
- [`kit/MACBOOK_RUNBOOK.md`](kit/MACBOOK_RUNBOOK.md) — Step-by-step Windows + MacBook guide (`~55–75 min` total; `~20–25 min` active hands-on)
- [`kit/IPHONE_CHECKLIST.md`](kit/IPHONE_CHECKLIST.md) — Real iPhone Safari/PWA TLS trust (with consent/cleanup warning & restart cert-regeneration note), Standalone, keyboard, backgrounding, draft, upload, approval, and revocation checklist

---

## 3. Commands & Evidence Paths

```powershell
. .\scripts\env-msvc.ps1
cargo build --release --bin sp14_host --manifest-path .\spikes\m0\SP-14\Cargo.toml
cargo test --release --manifest-path .\spikes\m0\SP-14\Cargo.toml -- --nocapture
powershell -ExecutionPolicy Bypass -File .\spikes\m0\SP-14\kit\test-windows-launcher.ps1
```

```bash
bash spikes/m0/SP-14/kit/test-kit-sanitizer.sh
```

- Raw Windows test log: [`raw/sp14-windows-tests.log`](raw/sp14-windows-tests.log)
- Raw Windows metrics JSON: [`raw/sp14-windows-metrics.json`](raw/sp14-windows-metrics.json)
- Raw Kit sanitizer test log: [`raw/sp14-kit-tests.log`](raw/sp14-kit-tests.log)
- Raw Windows launcher test log: [`raw/sp14-launcher-tests.log`](raw/sp14-launcher-tests.log)
- Related ADR: [`ADR-014`](../../../docs/adr/ADR-014-cross-device-integration.md) (`Proposed`)
