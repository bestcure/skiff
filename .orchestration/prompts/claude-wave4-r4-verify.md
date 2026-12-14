# Independent Claude Code Focused Verification — M0 Wave 4 Round 4 (`SP-14` Kit, Backpressure & Windows Package)

You are **Claude Code**, acting as the **independent functional, recovery, security, and performance verifier** for Skiff.
You are running in an **isolated Git worktree** with write tools (`Edit`, `Write`, `NotebookEdit`) disabled. **Do NOT modify any tracked repository files.**

## Mandatory Preconditions & Hygiene
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**, `git status --short` and `--ignored` are clean, and `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
2. Source `.\scripts\env-msvc.ps1` before Rust commands (`CARGO_TARGET_DIR` is external).
3. Never print literal OS usernames, workstation paths, personal emails, secrets, or MCP/skills lists.

## Focused Verification Tasks (`CDX-W4R3-001..003`, `CLD-W4R3-001..005`, Windows Kit)

1. **Kit Sanitizer Execution (`CDX-W4R3-001`, `CLD-W4R3-001`)**:
   - Run `"C:\Program Files\Git\bin\bash.exe" -lc "bash spikes/m0/SP-14/kit/test-kit-sanitizer.sh"` and confirm exit `0` + `SP14_KIT_SANITIZER_ALL_PASS` (all 8 Section 3.1 requirements: piped multi-line + Korean UTF-8, path/Tailnet/LAN/IPv6 redaction, `--fail-on-empty` exit `2`, `--prereqs-only` JSON summary, non-zero exit `42` preservation).

2. **Build, Execution & Determinism (`SP-14` Windows Suite)**:
   - Build Release host: `cargo build --release --bin sp14_host --manifest-path .\spikes\m0\SP-14\Cargo.toml` (`0` warnings required).
   - Run `cargo test --release --manifest-path .\spikes\m0\SP-14\Cargo.toml -- --nocapture` **twice** sequentially confirming all tests pass deterministically (`test_ws_slow_sink_bounded_queue_and_cancellation`, `test_real_wss_socket_backpressure_isolates_healthy_client`, `test_cross_device_protocol_and_failover`), `0` warnings, and **`0` leftover `skiff-sp14-*` temp folders** under `$env:TEMP`.

3. **Backpressure, Revocation, Lease & Lifecycle Contract Audit**:
   - Inspect `SP-14/src/lib.rs` and `tests/cross_device_tests.rs` to verify:
     - `BlockingTestSink` (`Arc<Notify>`, zero sleeps) proves bounded cap `64` and immediate `Revoked` / `HostShutdown` / `QueueOverflow` cancellation inside blocked `send_text`.
     - Real TCP/WSS flood test isolates `ws_healthy` from `ws_stalled` and cleans up under `<1s` revocation and `<1.5s` combined shutdown+Close/EOF deadline.
     - Latest `lease_changed` event explicitly carries `controller_device_id: None` after controller revocation.
   - Verify `start-windows-host.ps1` includes port conflict + TCP healthcheck, `MACBOOK_RUNBOOK.md` and `IPHONE_CHECKLIST.md` paths match `spikes/m0/SP-14/kit/...`, and `SP-14/report.md` does **not** claim macOS/iPhone physical hardware or Direct/DERP WAN verification passed.

## Output Format
1. Verification Header (`HEAD == {{CANDIDATE_SHA}}`, clean worktree).
2. Prior Finding Closure Table (`CDX-W4R3-001..003`, `CLD-W4R3-001..005`).
3. Round 4 Execution Matrix (`test-kit-sanitizer.sh`, `sp14_host` build, `2x` Release test runs, `skiff-sp14-*` count = 0).
4. Residual Findings (`CLD-W4R4-xxx`, `BLOCKING` or `NON-BLOCKING`).
5. Independent Gate Verdict for Track B (`SP-14` Windows & Package): `PASS_WITH_CONSTRAINTS` | `FAIL_BLOCKING_FOUND` | `INCONCLUSIVE`.
