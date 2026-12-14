# M0 Wave 4 Round 3 Verification Summary (`SP-14` & MacBook/iPhone Kit)

- **Target Branch / Final Candidate SHA**: `spike/m0-wave4` @ **`3ee7740903cc21a3ded53c5f3c43197d063a40d1`**
- **Rounds Executed**: **3 of 3** (bounded auto-rework cap reached cleanly: Round 1 `10aa3af` -> Round 2 `e51b220` -> Round 3 `3ee7740`)
- **Independent Original Gate Verdicts (`3ee7740`)**:
  - **Codex CLI (`-s read-only`)**: **`REWORK_REQUIRED`** (`2` Blocking: `CDX-W4R3-001`, `CDX-W4R3-002`; `1` Non-Blocking: `CDX-W4R3-003`) — [`codex/raw-report.md`](codex/raw-report.md)
  - **Claude Code CLI (`dontAsk`)**: **`FAIL_BLOCKING_FOUND`** (`1` Blocking: `CLD-W4R3-001`; `5` Non-Blocking: `CLD-W4R3-002`..`006`; Rust `sp14_host` build & `2/2` Release tests passed 3x with `0` warnings and `0` leftover temp folders) — [`claude/raw-report.md`](claude/raw-report.md)
- **Policy Enforcement**: Auto-rework **STOPPED** at Round 3 cap. `ADR-014` remains **`Proposed`**. Initial performance targets (`50MB`/`200MB`/`1.5s`/`500ms`) and `24h`/`72h` soak requirements remain unchanged. Physical MacBook, real iPhone Safari/PWA, live Tailscale Direct/DERP, and OS reboot stay **`Blocked`**. `SP-13` remains **`REWORK_REQUIRED`** and excluded from `SP-14` normal dependencies.

---

## 1. Remaining Blocking Findings & Exact Fix Plan (Awaiting User Authorization)

1. **`CDX-W4R3-001` / `CLD-W4R3-001` — `kit/run-macbook-wave4.sh:35` (`sanitize_stream` Heredoc Stdin Override)**:
   - **Root Cause**: `python3 - ... <<'PY'` sets Python's stdin to the heredoc script source, so piped tool output (`sys.stdin.read()`) sees EOF (`0` bytes) and breaks Section 1 prerequisite / `run_logged` collection. (Claude independently verified the Python regex logic itself passes every IPv4/IPv6/`.ts.net`/`110.2.3.4`/`var/folders` fixture once stdin is fed via `-c`.)
   - **Required Fix (Before Running `run-macbook-wave4.sh` on MacBook)**: Pass the sanitizer script via `python3 -c "..."` (or an argument/temp script file cleanly) so piped log data stays on stdin, and run Section 1 + regex smoke test directly via `bash`.
2. **`CDX-W4R3-002` — `cross_device_tests.rs:636` (Deterministic Backpressure Cancellation Proof)**:
   - **Root Cause**: Sending `8` small sequential events against an already-connected socket can sit inside kernel/TCP buffers rather than stalling `ws_tx.send`, so `send_ws_cancellable`'s biased revocation during a blocked socket write is verified by inspection rather than forced socket stall.
   - **Required Fix**: Force an actual blocked send (e.g., non-reading raw TCP/WSS socket + large backlog/slow-sink pause) while calling `revoke_device`, proving cancellation + `bounded_close_ws` completes within a single end-to-end deadline (`CDX-W4R3-003` shutdown deadline too).

---

## 2. Verified Windows Harness Baseline (`sp14-windows-metrics.json`)
- **Build & Test**: `sp14_host` Release + `cross_device_tests` (`2/2` passed, `0` compiler warnings, `0` leaked `skiff-sp14-*` temp folders).
- **Separated Loopback Telemetry**: `keepalive_rtt_ms = 0.129 ms`, `ade_proc_us = 24 us` (`0.024 ms`).
- **Functional Controls Verified**: Router-wide Funnel header `403`, 1-time pairing + reuse/expiry `401`, concurrent `tokio::join!` transaction dedup + `"x:y"` conflict `409`, `>2 MiB` upload `413`, live `portable-pty` + `lease_op_lock` Phone handoff (`403` to displaced MacBook), strict WSS `Close/EOF` revocation, `since=0`/`since=2`/forced `Lagged` `snapshot_required` w/ `approvals`, and clean host shutdown (`host.shutdown().await`) + restart continuity.
