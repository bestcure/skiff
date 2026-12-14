# ADR-010: Host-Authoritative Remote Protocol over HTTPS/WSS with One-Time Pairing (`Proposed`)

- **Status**: Proposed (Pending M0 Wave 3 Codex Review, Claude Code Independent Verification, and Final M0 ADR Approval)
- **Milestone**: M0 (`SP-06`, Branch `spike/m0-wave3`)
- **Candidate Technology**: Host-authoritative `Axum` + `rustls`/`rcgen` TLS HTTP+WebSocket API (`protocol_version = "1"`) using full `rustls` cryptographic signature verification + SHA-256 certificate pinning, full 128-bit UUID device IDs, SHA-256 hashed Bearer tokens, one-time expiring pairing codes, command receipts, monotonic host sequence cursors, and revocation-cancellable bounded WSS streams

## Context
Skiff separates thin clients from single host authority. Remote access must stay loopback-only by default, allow opt-in binding strictly on loopback/RFC1918 LAN/Tailscale CGNAT addresses (`100.64.0.0/10` / ULA), reject global public exposure and Funnel ingress, never trust tailnet identity as Skiff authorization, prevent same-millisecond device ID collisions, preserve cryptographic handshake verification on pinned certs, and cancel slow or stalled WebSocket writers immediately upon revocation (`E2E-19`).

## Proposed Decision
1. **Strict Private/Tailnet Bind Policy & Ingress Rejection**: Default host listener binds `127.0.0.1`; explicit `--enable-remote` requires a loopback, private LAN, or Tailnet IP (globally routable & wildcard `0.0.0.0` addresses refused). Reject Funnel/public proxy headers across public discovery/pairing endpoints as well as authenticated routes.
2. **Collision-Free Pairing & Cryptographic Cert Pinning**: Issue full 128-bit UUID `device_id`s with duplicate checks, single-use expiring pairing codes (`409` replay, `410` expiry, `403` unapproved), and cross-check `rec.token_hash == presented_token_hash`. Client TLS pin verifiers MUST delegate `verify_tls12_signature` / `verify_tls13_signature` to the active crypto provider (`rustls::crypto::ring`).
3. **Cancellation-Safe Immediate Revocation (`E2E-19`)**: Every outbound WebSocket send (initial replay, slow-consumer delay, and live events) MUST race against `revoke_rx.changed()` with bounded send timeouts so slow/non-reading peers drop within `< 1s` upon device revocation.
4. **M1 Protocol Hardening Scope**: Pair payload-digest comparison with `command_id` dedup, enforce pairing attempt throttling, deliver device credentials outside WSS URL query strings (initial authenticated frame / subprotocol), and verify actual remote interface & physical Tailscale DERP behavior in Wave 4 (`SP-14`).

## Consequences & Limitations
- **Pros**: Proven end-to-end under Release integration tests (`3/3` suites), concurrent pairing uniqueness, cryptographic forged-signature denial, `< 1s` revocation under `4s` slow-writer stall, and bounded per-client queue fallback.
- **Constraints**: Verified on Windows loopback + synthetic ingress headers; actual cross-device Tailscale interface bind, DERP relay RTT, and official Funnel ingress headers require Wave 4 hardware testing.
