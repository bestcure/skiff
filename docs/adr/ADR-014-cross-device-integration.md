# ADR-014: Cross-Device Remote Control, Transport & Offline Continuity (`Proposed`)

- **Status**: Proposed (Pending Windows & Physical MacBook/iPhone Verification and Final M0 ADR Approval)
- **Milestone**: M0 (`SP-14`, Branch `spike/m0-wave4`)
- **Predecessor Contracts**: `ADR-010` (Remote Protocol, `Proposed`), `ADR-011` (Mobile/PWA, `Proposed`), `ADR-012` (Performance Architecture, `Proposed`)

## Context
Wave 4 validates live Windows Host ↔ MacBook ↔ physical iPhone cross-device workflows over Tailscale/LAN without weakening loopback/auth defaults, confusing network RTT with host ADE processing overhead, or using unverified restore paths inside normal cross-device integration.

## Proposed Decision
1. **Explicit Private/Tailnet Opt-In & Zero Public Funnel**: Host binds `127.0.0.1` by default. Remote mode requires explicit `--remote-bind <IP>` restricted to RFC1918/ULA LAN or Tailscale CGNAT (`100.64.0.0/10`), rejecting `0.0.0.0`, global IPs, and Tailscale Funnel ingress headers (`403`).
2. **Host-Authoritative SQLite WAL & Independent Worker Continuity**: Conversation events, pairing devices, revocation state, command deduplication receipts, artifacts, approvals, and controller lease live in host SQLite WAL so closing Desktop/Mobile UIs preserves background worker progress and survives host restarts. Normal cross-device sessions never depend on backup-restore paths.
3. **Device Pairing, Immediate Revocation & `Tailnet != Auth`**: Each client pairs with a single-use expiring ticket to receive a SHA-256-hashed bearer token bound to a `device_id`. Revocation closes active WSS connections immediately via per-device watch channels and rejects subsequent HTTP/WSS requests (`401`) even inside the same Tailnet.
4. **Exclusive Remote Terminal Lease & RTT/ADE Separation**: Remote `portable-pty` terminal writes require holding `controller_device_id` (`403` to observe-only peers) with explicit lease handoff across devices. Telemetry `/api/latency` reports host `ade_proc_us` separately from client-measured RTT.
5. **Preserved Performance & Long-Soak Boundaries**: Initial targets (**Runtime Idle 50MB**, **Desktop Idle 200MB**, **Cold Startup 1.5s**, **Warm Startup 500ms**) and **24h / 72h stability soak** requirements remain unchanged (short spike tests never substitute for long-soak acceptance).

## Consequences & Limitations
- **Windows Harness Verified**: Multi-client pairing, WSS streaming, artifact SHA-256 sync, approval sync, live `portable-pty` controller lease handoff, UI disconnect + worker completion, immediate revocation, cursor snapshot fallback, and host restart persistence execute in `SP-14/tests/cross_device_tests.rs`.
- **Blocked Pending Physical Hardware**: Real Apple Silicon macOS spikes (`SP-01..SP-13` POSIX), physical iPhone Safari TLS/PWA Standalone/keyboard/background suspend behavior, Tailscale Direct vs DERP behavior, and physical host reboot remain **`Blocked`** until executed on physical MacBook & iPhone using `spikes/m0/SP-14/kit/`.
