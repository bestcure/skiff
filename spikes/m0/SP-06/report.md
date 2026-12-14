# SP-06: Remote Protocol (`HTTPS/WSS`, One-Time Pairing, Deduplication & Revocation)

- **Spike ID**: `SP-06`
- **Status / Verdict**: **Validated with Constraints** (Desktop loopback TLS+WSS protocol, concurrent pairing uniqueness, cryptographic cert signature + fingerprint pinning, private/Tailnet IP bind policy, and cancellation-safe `E2E-19` revocation verified in Release; real remote interface ingress & Tailscale direct/DERP cross-device testing remain **`Blocked`** pending Wave 4 physical devices)
- **Environment**: Windows 11 (`x86_64`), Rust `1.100.1`, `axum 0.8.9`, `tokio-rustls 0.26.6`, `rustls 0.23.49`, `rcgen 0.13.2`, `tokio-tungstenite 0.29.0`

---

## 1. Verified Protocol & Security Contracts

| Requirement | Verification Result | Raw Evidence |
|---|---|---|
| Loopback-only default + explicit remote opt-in + Public IP / Funnel denial | Loopback (`127.0.0.1`) default enforced; `allow_public_exposure=true`, `0.0.0.0`, globally routable IPs (`8.8.8.8`), and `Tailscale-Funnel-Ingress` headers on `/api/host-info`, `/api/pairing/complete`, and `/api/snapshot` rejected; RFC6598 Tailnet (`100.64.10.2`) policy accepted. *(Note: tested with synthetic policy/headers on loopback; real Tailscale interface + real Tailscale Funnel ingress verified in Wave 4 / M3)* | `bind_policy_and_tailnet_auth_isolation` |
| Cryptographic TLS Signature + Pinning & Tailnet Non-Auth | `PinnedCertVerifier` delegates TLS 1.2/1.3 handshake signatures to `rustls::crypto::ring` (forged signature with matching cert fails cryptographically) alongside SHA-256 pinning; `Tailscale-User-Login` + `100.64.0.12` without Bearer token rejected `401` | `bind_policy_and_tailnet_auth_isolation` |
| Collision-Free One-Time Pairing (`host_id`, expiry, replay, concurrent) | Full 128-bit UUID `device_id` + duplicate check + cross-verified `token_hash`; `8` concurrent mixed-role pairings produce `8` distinct IDs; unapproved (`403`), expired (`410`), replayed (`409`) tickets rejected | `one_time_pairing_expiry_replay_rbac_and_revocation_e2e_19` |
| Scoped RBAC, Envelope Validation & Cancellation-Safe Revocation (`E2E-19`) | `ReadOnly` denied mutating command (`403`); mismatched `protocol_version` (`400`), `host_id` (`409`), and spoofed `actor_device_id` (`403`) rejected; revoking device interrupts BOTH active and slow/blocked (`4000ms` stalled) WSS writers within `< 1s` and rejects subsequent HTTP/WSS (`401`) | `one_time_pairing_expiry_replay_rbac_and_revocation_e2e_19` |
| Command Idempotency, Cursor/Snapshot, Artifacts, Leases & Backpressure | Identical `command_id` replay deduplicated (`side_effect_count=1`); `?cursor=2` replays deltas; stale cursor emits `snapshot_required`; bounded queue (`16`, reserved tail slot) emits `backpressure_snapshot_required`; artifact traversal rejected (`400`), oversize (`413`), SHA-256 download verified; exclusive `controller_lease` (`409` on second client) | `deduplication_cursor_snapshot_lease_artifacts_and_backpressure` |

- **Loopback HTTPS TLS command RTT**: See [`raw/sp06-metrics.json`](raw/sp06-metrics.json).

---

## 2. Commands & M1 Carryover Design Notes

```powershell
. .\scripts\env-msvc.ps1
cargo test --release --manifest-path .\spikes\m0\SP-06\Cargo.toml -- --nocapture
```

- **Verified Scope vs Carryover Constraints**:
  1. Actual Tailscale Direct vs DERP Relay latency, multi-device network interface binding, and official Tailscale Funnel header validation remain pending Wave 4 (`SP-14`).
  2. M1 protocol hardening items captured from independent verification: compare canonical payload hash on `command_id` dedup hits (conflict on divergent payload), return initial `snapshot_required` when `cursor=0` after compaction, handle `broadcast::RecvError::Lagged` without silently failing `try_send`, avoid WS Bearer tokens in URL query params (prefer initial signed WSS auth frame or `Sec-WebSocket-Protocol`), enforce pairing brute-force rate limits, and bind OS peer IP/socket checks alongside proxy headers.
- Raw test log: [`raw/sp06-tests.log`](raw/sp06-tests.log)
- Related ADR: [`ADR-010`](../../../docs/adr/ADR-010-remote-protocol-pairing.md) (`Proposed`)
