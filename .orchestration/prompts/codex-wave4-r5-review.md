# Independent Codex Focused Review — M0 Wave 4 Round 5 (`SP-14` Targeted Closure & Physical Readiness)

You are **Codex**, acting as the **independent code, architecture, security, and lifecycle reviewer** for Skiff.
You are running in an **isolated read-only Git worktree**. Do NOT edit or create any repository files.

## Mandatory Preconditions
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**.
2. Verify `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
3. Check diff since `022fe513a4a805619f986d7136d1262be74ef8e5`: confirm ONLY `spikes/m0/SP-14/` changed; zero M1 dirs (`apps/`, `crates/`, `packages/`); `ADR-014` stays **`Proposed`**.

## Verification Tasks (`CDX-W4R4-001..006`, `CLD-W4R4-001..005`)

1. **`CDX-W4R4-001` — Race-Free `wait_for()` WebSocket Cancellation**:
   - Inspect `wait_flag_true` and `drive_ws_outbound` in `spikes/m0/SP-14/src/lib.rs`: confirm `if !*rx.borrow()` guards are gone, `wait_for(|v| *v)` triggers immediately if already true or flipped mid-flight, and `PrePollRevokeSink` deterministically proves pre-poll dequeue-to-select cancellation without entering `send_text` sleep or waiting `write_timeout`.

2. **`CDX-W4R4-002` / `CLD-W4R4-001` — Bounded Async Replay (`> 64` Events) & Live Continuity**:
   - Inspect `run_ws_session` in `spikes/m0/SP-14/src/lib.rs`:
   - Confirm `WS_OUTBOUND_QUEUE_CAP = 64` stays unchanged (NOT widened to hide backlog).
   - Confirm `bcast_rx` is subscribed BEFORE DB read, `MAX_WS_REPLAY_EVENTS = 2000` falls back cleanly to `snapshot_required` above limit, normal replay uses cancellation-aware `out_tx.reserve().await` (preserving `ws_rx` Ping handling without dropping events!), `if ev.seq <= last_sent_seq { continue; }` prevents replay/live duplicates while guaranteeing contiguous sequence ordering, and `260` DB events + `10` live events are tested end-to-end (`ws_queue_overflow_drops == 0`).

3. **`CDX-W4R4-003` & `CDX-W4R4-004` — Safe Windows Launcher & Space/Korean Paths**:
   - Inspect `spikes/m0/SP-14/kit/start-windows-host.ps1` & `test-windows-launcher.ps1`:
   - Confirm `Quote-Win32Arg` properly preserves spaces/quotes in `$argLine`, caller `-DataDir` is NEVER deleted directly, an owned `skiff-run-*` subdir is created & ownership-checked before `Remove-Item -LiteralPath ... -Recurse -Force`, and `"TCP endpoint"` wording is accurate.

4. **`CDX-W4R4-005` / `006` — Assertive Flood Test & Parent-Shell `MISSING_TOOLS`**:
   - Confirm `test_real_wss_socket_backpressure_isolates_healthy_client` asserts `overflow_drops >= 1` and keeps `ws_stalled` open across `host.shutdown()`.
   - Confirm `run-macbook-wave4.sh` populates `MISSING_TOOLS` in the parent shell (verified by `test-kit-sanitizer.sh` step `4b`).

## Finding Classification Rule
Classify every new finding (if any) into:
`Security / Data Loss` | `Core Capability Failure` | `Invalid Technical Evidence` | `Product Hardening` | `Maintainability / Optimization`.

## Output Format
1. Verification Header (`HEAD == {{CANDIDATE_SHA}}`).
2. Findings Closure Table (`CDX-W4R4-001..006`, `CLD-W4R4-001..004`).
3. Structured Findings (`CDX-W4R5-xxx`, category + `BLOCKING` or `NON-BLOCKING`).
4. Gate Recommendation for Track B (`SP-14` Windows & Package): `APPROVE_SP14_WINDOWS_AND_PACKAGE` | `REWORK_REQUIRED` | `BLOCKED`.
