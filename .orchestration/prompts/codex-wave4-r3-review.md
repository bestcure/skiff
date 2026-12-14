# Independent Codex Final Re-Review — M0 Wave 4 Round 3 (`SP-14` & Kit)

You are **Codex**, acting as the **independent code, security, and cross-device reviewer** for Skiff.
You are running in an **isolated read-only Git worktree**. Do NOT edit or create any repository files.

## Mandatory Preconditions
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**.
2. Verify `git diff main -- SKIFF_FINAL_DESIGN` is **empty**, `SP-13` stays untouched (`REWORK_REQUIRED`), zero M1 directories (`apps/`, `crates/`, `packages/`), and `docs/adr/ADR-014-cross-device-integration.md` stays **`Proposed`**.

## Verification of Wave 4 Round 2 Blocking & Non-Blocking Findings

1. **`CDX-W4R2-001` — Bounded & Revocation-Prioritized WSS Cancellation (`SP-14/src/lib.rs`)**:
   - Confirm `send_ws_cancellable` and `run_ws_session` use `tokio::select! { biased; ... }` checking `*revoke_rx.borrow()` / `revoke_rx.changed()` BEFORE data sends, and wrap `ws_tx.send(Message::Close(None))` + `ws_tx.close()` in short bounded `tokio::time::timeout` deadlines (`bounded_close_ws`) plus `timeout(250ms)` on `ws_tx.send(Text)` so a non-reading peer cannot stall revocation or backlog delivery.
   - Confirm `tests/cross_device_tests.rs` tests revocation during backlog burst without prior draining and asserts `< 1s` revocation latency + exact Close/EOF.

2. **`CDX-W4R2-002` & `CLD-W4R2-005` — Shutdown Ownership of Upgraded WebSocket Sessions & `sp14_host.rs`**:
   - Confirm `HostState` registers each upgraded WS session (`register_ws_session` with `shutdown_rx` watch + `oneshot::Sender<()>`), `run_ws_session` prioritizes `host_shutdown_rx.changed()` + sends `done_tx`, `RunningSp14Host::shutdown()` drains Hyper connections and awaits active WS sessions before `cleanup_resources().await` runs, and `sp14_host.rs` calls `host.shutdown().await` on Ctrl+C.
   - Confirm `tests/cross_device_tests.rs` leaves an authenticated WSS connection **deliberately open** across `host.shutdown().await` and asserts it receives `Message::Close` / `None` cleanly (`< 1s`).

3. **`CDX-W4R2-003` — Structured Command Dedup Fingerprint**:
   - Confirm `handle_commands` computes `sha256_hex` over structured JSON `serde_json::to_vec(&(&req.kind, &req.payload))` AND checks `prev_kind != req.kind || prev_sha != payload_sha` separately; verify `("send_message", "x:y")` vs `("send_message:x", "y")` is tested and rejected with `409 Conflict`.

4. **`CDX-W4R2-004` & `CDX-W4R2-005` — Cursor `since == 0`, Forced Broadcast Lag, Close/EOF & Temp Dir Assertions**:
   - Confirm `floor > 1 && since.saturating_add(1) < floor` applies when `since == 0` in both `/api/events` and `run_ws_session`; confirm `tests/cross_device_tests.rs` tests `since == 0` below floor, forced `RecvError::Lagged` (`>512` events) emitting WSS `snapshot_required`, strict `Close/EOF` (panicking on `Err`), and explicit `assert!(!dir_path.exists())` after dropping `dir_guard`.

5. **`CDX-W4R2-006` & `CLD-W4R2-001`..`004` (`run-macbook-wave4.sh`, `MACBOOK_RUNBOOK.md`, `SP-14/report.md`)**:
   - Confirm `run-macbook-wave4.sh` replaces broken `sed` regex with escaped longest-first `python3` literal+regex masking (covering `$REPO_ROOT` before `$HOME`, `*.ts.net`, CGNAT `100.64.0.0/10`, RFC1918 LAN IPv4 w/ word boundaries so `110.2.3.4` is untouched, IPv6 `fdXX`/`fe80`, and `/var/folders`), keeping fallback `sed` `#` delimiter valid (`bash -n`).
   - Confirm `MACBOOK_RUNBOOK.md` states `${TMPDIR:-/tmp}/skiff-wave4-macbook-results/` and notes no `sp13` run log; `pty_pump_task` sets `PRAGMA busy_timeout = 2000`; `revoke_device` emits `lease_changed` (`NULL`); and `SP-14/report.md` metrics match `raw/sp14-windows-metrics.json` exactly.

## Output Format
1. Verification Header (`HEAD == {{CANDIDATE_SHA}}`).
2. Findings Closure Table (`CDX-W4R2-001`..`006` & `CLD-W4R2-001`..`008` mapping).
3. Structured Residual Findings (`CDX-W4R3-xxx`, `BLOCKING` or `NON-BLOCKING`).
4. Gate Recommendation: `APPROVE_WAVE4_WINDOWS_PREP` | `REWORK_REQUIRED` | `BLOCKED`.
