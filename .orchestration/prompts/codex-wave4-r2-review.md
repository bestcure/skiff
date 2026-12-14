# Independent Codex Re-Review — M0 Wave 4 Round 2 (`SP-14` & MacBook/iPhone Kit)

You are **Codex**, acting as the **independent code, security, and cross-device reviewer** for Skiff.
You are running in an **isolated read-only Git worktree**. Do NOT edit or create any repository files.

## Mandatory Preconditions
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**.
2. Verify `git diff main -- SKIFF_FINAL_DESIGN` is **empty**, `SP-13` stays untouched (`REWORK_REQUIRED`), zero M1 directories (`apps/`, `crates/`, `packages/`), and `docs/adr/ADR-014-cross-device-integration.md` stays **`Proposed`**.

## Targeted Verification of Round 1 Blocking & Non-Blocking Findings

1. **`CDX-W4-001` & `CLD-W4-002`/`011` (`spikes/m0/SP-14/kit/run-macbook-wave4.sh`)**:
   - Confirm `PinnedHTTPSConnection` verifies leaf cert SHA-256 against `SKIFF_CERT_SHA256` inside `connect()` BEFORE transmitting ANY pairing/bearer credentials, and reuses HTTP/1.1 Keep-Alive over the pinned TLS socket (measuring `keepalive_rtt_ms` cleanly separated from `ade_proc_us`).
   - Confirm `OUT_DIR` defaults outside the repo (`${TMPDIR:-/tmp}/skiff-wave4-macbook-results`), `sanitize_stream` redacts home/hostname/user/Tailnet/LAN IPs, and Wave 1/Wave 2 spike manifests resolve cleanly via temporary detached worktrees (`CLD-W4-003`/`010`), while `sp13-recovery-posix` stays explicitly `SKIPPED (BLOCKED)`.

2. **`CDX-W4-002` (`SP-14/src/lib.rs` WSS Immediate Revocation)**:
   - Confirm `/ws` authenticates, subscribes to `revoke_watchers`, and re-checks `is_device_active` under the `revoke_watchers` mutex before upgrading, AND `run_ws_session` wraps both backlog delivery and live broadcast frames in `send_ws_cancellable` selecting on `revoke_rx.changed()`, while `revoke_device` updates DB + clears `controller_device_id` + signals watcher atomically under lock.

3. **`CDX-W4-003` & `CLD-W4-008` (Atomic Command Deduplication)**:
   - Confirm `handle_commands` executes `commands` lookup + message/approval mutations + `commands` insert in **one DB transaction**, returns `409 Conflict` if same `command_id` carries a different `kind`/`payload`, and broadcasts `events_tx` only after `tx.commit()`.

4. **`CDX-W4-004` & `CLD-W4-005` (Atomic Lease & Terminal Boundary)**:
   - Confirm `lease_op_lock` serializes `handle_lease_acquire`, `handle_revoke_device`, and `handle_terminal_input` (re-checking revocation & `controller_device_id` alongside PTY write).

5. **`CDX-W4-005` (WSS Snapshot Gap/Lag & Approvals State)**:
   - Confirm `SnapshotPayload` includes `approvals`, `run_ws_session` emits `snapshot_required` both when `since` < `retained_floor_seq - 1` AND on `RecvError::Lagged(_)`, and `public/index.html` handles WSS `snapshot_required`.

6. **`CDX-W4-006`..`008` & `CLD-W4-001`/`004`/`007`/`009` (`SP-14/tests/cross_device_tests.rs`, `report.md`)**:
   - Confirm router-wide `funnel_guard_middleware` returns `403` on `/manifest.webmanifest`, `/sw.js`, `/icon.svg`, AND `tailscale-funnel-request`.
   - Confirm `RunningSp14Host::shutdown().await` cleans HTTP connections, PTY child/pump, worker task, and DB handles cleanly; tests assert concurrent `tokio::join!` dedup + `409` conflict, Phone lease handoff (`MacBook` `403`, `Phone` `200`), real WSS Close/EOF on revocation, WSS `snapshot_required`, and full post-restart continuity (`worker`, `lease`, `approval`, `dedup`, `artifact`, `revocation`).
   - Confirm `report.md` metrics match committed `raw/sp14-windows-metrics.json` exactly, `50MB`/`200MB`/`1.5s`/`500ms` & `24h`/`72h` remain unchanged, and physical MacBook/iPhone/Direct-DERP/reboot stay `Blocked`.

## Output Format
1. Verification Header (`HEAD == {{CANDIDATE_SHA}}`).
2. Findings Closure Table (`CDX-W4-001`..`008` & `CLD-W4-001`..`011`).
3. Structured New/Residual Findings (`CDX-W4R2-xxx`, `BLOCKING` or `NON-BLOCKING`).
4. Gate Recommendation: `APPROVE_WAVE4_WINDOWS_PREP` | `REWORK_REQUIRED` | `BLOCKED`.
