# ADR-010: Host-Authoritative Remote Protocol over HTTPS/WSS with One-Time Pairing (`Proposed`)

- **Status**: Proposed (Pending M0 Wave 3 Codex Review, Claude Code Independent Verification, and Final M0 ADR Approval)
- **Milestone**: M0 (`SP-06`, Branch `spike/m0-wave3`)
- **Candidate Technology**: Host-authoritative `Axum` + `rustls`/`rcgen` TLS HTTP+WebSocket API (`protocol_version = "1"`) using SHA-256 certificate fingerprint pinning, SHA-256 hashed Bearer device tokens, one-time expiring pairing codes, command idempotency receipts, monotonic host sequence cursors, and bounded per-client WSS queues

## Context
Skiff separates thin clients from the single host authority. Remote access from secondary laptops or mobile PWA clients must work strictly over Tailscale/LAN only when explicitly opted in, reject public internet / Tailscale Funnel ingress, never treat tailnet membership as Skiff authentication, survive disconnections without stopping active host work, enforce single-writer controller leases while allowing multi-client observation, and immediately terminate compromised devices (`E2E-19`).

## Proposed Decision
1. **Default Loopback + Explicit Opt-In Remote**: Default host listener binds `127.0.0.1`; remote interfaces require explicit `--enable-remote` opt-in bound to a specific non-wildcard address; public Funnel headers (`Tailscale-Funnel-Ingress`) and `0.0.0.0` exposure are denied by host policy.
2. **Host Identity & Expiring One-Time Pairing**: Each host generates a persistent `host_id` and TLS certificate SHA-256 fingerprint. Pairing codes are short-lived, single-use (`409` on replay, `410` on expiry), require host approval (`403` otherwise), and exchange into role-scoped (`read-only`, `bot-task`, `development`, `full`) device Bearer tokens stored hashed on host.
3. **Tailnet Never Replaces Auth + Immediate Revocation**: Transport headers (`Tailscale-User-Login`, `X-Forwarded-For`) are ignored for authentication. Revoking a device drops its token index, releases any held `controller_lease`, and signals open WebSocket streams via a watch channel to close immediately (`E2E-19`).
4. **Idempotent Command Envelopes, Cursors & Bounded Backpressure**: Commands require `{ command_id, host_id, protocol_version, actor_device_id, target_id, kind }` and deduplicate replays cleanly. WebSocket subscribers resume from host `seq` cursors, fall back to explicit `snapshot_required` when cursors expire behind the retained window, and use bounded outbound queues reserving one final slot for `backpressure_snapshot_required` under slow consumers.

## Consequences & Limitations
- **Pros**: Proven end-to-end under Release integration tests (`3/3` suites), deterministic idempotency and immediate WSS revocation, bounded memory per subscriber, safe raw-byte artifact upload rejecting client paths.
- **Constraints**: Self-signed cert fingerprint trust in browser PWAs requires either user-installed local CA or Tailscale HTTPS certs (physical iPhone Safari behavior deferred to Wave 4 / `SP-07` & `SP-14`); cross-device Tailscale DERP relay timing remains unmeasured on Windows alone.
