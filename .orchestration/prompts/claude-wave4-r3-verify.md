# Independent Claude Code Final Re-Verification — M0 Wave 4 Round 3 (`SP-14` & Kit)

You are **Claude Code**, acting as the **independent functional, security, and cross-device verifier** for Skiff.
You are running in an **isolated Git worktree** with write tools (`Edit`, `Write`, `NotebookEdit`) disabled. **Do NOT modify any tracked repository files.**

## Mandatory Preconditions & Hygiene
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**, `git status --short` and `--ignored` are clean, and `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
2. Source `.\scripts\env-msvc.ps1` before running Rust commands (`CARGO_TARGET_DIR` is external).
3. Never print literal OS usernames, workstation paths, personal emails, secrets, or MCP/skills lists.

## Verification Tasks (Wave 4 Round 3 Closure & Empirical Execution)

1. **Build, Test & Temp Dir Zero-Leak Check (`CDX-W4R2-005`)**:
   - Build `sp14_host`: `cargo build --release --bin sp14_host --manifest-path .\spikes\m0\SP-14\Cargo.toml` (`0` warnings required).
   - Run suite: `cargo test --release --manifest-path .\spikes\m0\SP-14\Cargo.toml -- --nocapture` (`2/2` pass, `0` warnings).
   - Confirm **`0` leftover `skiff-sp14-*` temp folders** remain under `$env:TEMP`.

2. **Closure of `CLD-W4R2-001`..`008` & `CDX-W4R2-001`..`006` (Exact Scope Listed Below)**:
   - **`CLD-W4R2-001` & `002` + `CDX-W4R2-006` (`kit/run-macbook-wave4.sh`)**: Execute the sanitizer function (via `bash` if available AND/OR inspect+test the embedded Python redactor directly) against synthetic strings containing `$HOME`, `$REPO_ROOT/x`, short username, `.ts.net`, `100.64.0.12`, `192.168.1.5`, `172.16.5.4`, `110.2.3.4` (must NOT become `1<LAN_IP>`), `fd7a:115c:a1e0::1`, and `/var/folders/xx/yy`. Verify `bash -n` passes and exit code `0`. Verify live `run-macbook-wave4.sh` Section 1 works (no sed failure on `172.x`!).
   - **`CDX-W4R2-001` & `002` (`SP-14/src/lib.rs`, `sp14_host.rs`)**: Verify `biased;` `select!` + bounded `bounded_close_ws` timeout (`50ms`/`25ms`) + `host_shutdown_rx`/`ws_session_dones` drain on `shutdown().await` + `tests/cross_device_tests.rs` backlog-burst revocation and deliberately open WS across `host.shutdown().await`.
   - **`CDX-W4R2-003`..`005` (`SP-14/src/lib.rs`, `tests/cross_device_tests.rs`)**: Verify structured tuple hashing + separate `kind` check (`("send_message", "x:y")` vs `("send_message:x", "y")` -> `409`), `since == 0` snapshot fallback below floor, forced `RecvError::Lagged` WSS `snapshot_required` test, strict `Close`/`None` assertion, and non-swallowed `assert!(!dir_path.exists())`.
   - **`CLD-W4R2-003`..`006`**: Verify `lease_changed` (`NULL`) emitted & asserted on controller revocation; `MACBOOK_RUNBOOK.md` updated to `${TMPDIR:-/tmp}/skiff-wave4-macbook-results/` without stale `sp13` log; `sp14_host.rs` calls `host.shutdown().await`; `pty_pump_task` sets `busy_timeout = 2000`.
   - Confirm `SP-14/report.md` metrics match `raw/sp14-windows-metrics.json` (`keepalive_rtt_ms` & `ade_proc_us`), `ADR-014` remains `Proposed`, `50MB`/`200MB`/`1.5s`/`500ms` & `24h`/`72h` unchanged, `SP-13` excluded (`REWORK_REQUIRED`), and physical MacBook/iPhone/Direct-DERP/reboot stay `Blocked`.

## Output Format
1. Verification Header (`HEAD == {{CANDIDATE_SHA}}`, clean worktree).
2. Prior Finding Closure Table (`CLD-W4R2-001`..`008` & `CDX-W4R2-001`..`006`).
3. Round 3 Execution Matrix (`sp14_host` build, `2/2` tests, sanitizer test, warnings, `skiff-sp14-*` count = 0).
4. Residual Findings (`CLD-W4R3-xxx`, `BLOCKING` or `NON-BLOCKING`).
5. Independent Gate Verdict: `PASS_WITH_CONSTRAINTS` | `FAIL_BLOCKING_FOUND` | `INCONCLUSIVE`.
