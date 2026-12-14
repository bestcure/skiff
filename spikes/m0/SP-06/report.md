# SP-06: Remote Protocol (`HTTPS/WSS`, One-Time Pairing, Deduplication & Revocation)

- **Spike ID**: `SP-06`
- **Status / Verdict**: **Validated with Constraints** (Desktop/Loopback TLS + WSS verified in Release; Tailscale relay/direct cross-device integration with MacBook/iPhone remains **`Blocked`** pending Wave 4 physical devices)
- **Environment**: Windows 11 (`x86_64`), Rust `1.100.1`, `axum 0.8.9`, `tokio-rustls 0.26.6`, `rustls 0.23.49`, `rcgen 0.13.2`, `tokio-tungstenite 0.29.0`

---

## 1. Verified Protocol & Security Contracts

| Requirement | Verification Result | Raw Evidence |
|---|---|---|
| Loopback-only default + explicit remote opt-in + Funnel/0.0.0.0 denial | Loopback (`127.0.0.1`) default enforced; `0.0.0.0` wildcard, `allow_public_exposure=true`, and `Tailscale-Funnel-Ingress` headers rejected (`Err` / `403`) | `bind_policy_and_tailnet_auth_isolation` |
| Tailnet identity never substitutes for Skiff auth | Requests carrying `Tailscale-User-Login` + `100.64.0.12` without Skiff Bearer credential rejected `401 Unauthorized`; cert fingerprint mismatch rejected TLS handshake | `bind_policy_and_tailnet_auth_isolation` |
| One-time expiring pairing + host approval (`Host Identity`) | Unapproved ticket (`403`), expired ticket (`410`), replayed ticket (`409`) all rejected; valid ticket issues SHA-256-hashed device Bearer credential + cert fingerprint + `host_id` | `one_time_pairing_expiry_replay_rbac_and_revocation_e2e_19` |
| Scoped RBAC & immediate revocation (`E2E-19`) | `read-only` denied mutating command (`403`); revoking device immediately emits WSS Close frame on active socket and denies subsequent HTTP/WSS (`401`) | `one_time_pairing_expiry_replay_rbac_and_revocation_e2e_19` |
| Command Envelope, Idempotency & Receipt | Identical `command_id` replay returns `deduplicated: true` with `side_effect_count == 1`; mismatched `host_id` or `protocol_version` rejected | `deduplication_cursor_snapshot_lease_artifacts_and_backpressure` |
| Authoritative Events, Filtered Cursor & Snapshot Recovery | Missed seqs replayed via `?cursor=N`; compacted/expired cursor returns `snapshot_required` with `restore_epoch`, `watermark_seq`, and full snapshot | `deduplication_cursor_snapshot_lease_artifacts_and_backpressure` |
| Bounded Outbound Backpressure | Slow WSS consumer hitting bounded per-client queue capacity (`16`, reserved tail slot) receives `backpressure_snapshot_required` and cleanly closes stream | `deduplication_cursor_snapshot_lease_artifacts_and_backpressure` |
| Artifact Upload / Download | Client path traversal (`../`) rejected (`400`), oversize (`>1 MiB`) rejected (`413`), content-addressed SHA-256 download verified byte-for-byte | `deduplication_cursor_snapshot_lease_artifacts_and_backpressure` |
| Multi-Client Observe + Exclusive `controller_lease` | Two concurrent WSS clients observe live events; second client denied `acquire_lease` and mutating commands (`409`) until holder releases lease | `deduplication_cursor_snapshot_lease_artifacts_and_backpressure` |

- **Loopback HTTPS TLS command RTT**: See [`raw/sp06-metrics.json`](raw/sp06-metrics.json).

---

## 2. Commands & Constraints

```powershell
. .\scripts\env-msvc.ps1
cargo test --release --manifest-path .\spikes\m0\SP-06\Cargo.toml -- --nocapture
```

- **Constraints**: Verified against pinned-certificate self-signed TLS on loopback Windows (`rcgen` + `rustls`). Real cross-device Tailscale Direct vs DERP Relay latency and iOS Safari self-signed trust UX (`CA` vs OS trust) remain pending Wave 4 (`SP-14`).
- Raw test log: [`raw/sp06-tests.log`](raw/sp06-tests.log)
- Related ADR: [`ADR-010`](../../../docs/adr/ADR-010-remote-protocol-pairing.md) (`Proposed`)
