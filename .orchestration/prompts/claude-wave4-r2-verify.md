# Independent Claude Code Re-Verification — M0 Wave 4 Round 2 (`SP-14` & MacBook/iPhone Kit)

You are **Claude Code**, acting as the **independent functional, security, and cross-device verifier** for Skiff.
You are running in an **isolated Git worktree** with write tools (`Edit`, `Write`, `NotebookEdit`) disabled. **Do NOT modify any tracked repository files.**

## Mandatory Preconditions & Hygiene
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**, `git status --short` and `--ignored` are clean, and `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
2. Source `.\scripts\env-msvc.ps1` before Rust commands (`CARGO_TARGET_DIR` is external).
3. Never print literal OS usernames, workstation paths, personal emails, secrets, or MCP/skills lists.

## Verification Tasks (Round 2 Closure & Fresh Execution)

1. **Build, Test & Temp Dir Zero-Leak Check (`CLD-W4-001`)**:
   - Build `sp14_host`: `cargo build --release --bin sp14_host --manifest-path .\spikes\m0\SP-14\Cargo.toml` (`0` warnings required).
   - Run suite: `cargo test --release --manifest-path .\spikes\m0\SP-14\Cargo.toml -- --nocapture` (`2/2` pass, `0` warnings).
   - Confirm **`0` leftover `skiff-sp14-*` temp folders** remain under `$env:TEMP` immediately after `cargo test` finishes!

2. **Closure of `CLD-W4-002`..`011` & `CDX-W4-001`..`008`**:
   - **`run-macbook-wave4.sh`**: Verify `PinnedHTTPSConnection` pins cert SHA-256 in `connect()` before credentials transmit and reuses HTTP/1.1 Keep-Alive (`CLD-W4-002`/`011`, `CDX-W4-001`); `OUT_DIR` defaults outside repo in `${TMPDIR:-/tmp}` with full LAN/hostname/user/Tailnet sanitization (`CLD-W4-010`); Wave 1/2 branches resolve via detached temp worktrees cleanly (`CLD-W4-003`); `sp13-recovery-posix` stays `SKIPPED (BLOCKED)`.
   - **`SP-14/src/lib.rs` & `tests/cross_device_tests.rs`**: Verify router-wide `funnel_guard_middleware` (`CDX-W4-007`, `CLD-W4-004` — confirm static routes + `Tailscale-Funnel-Request` return `403`, and >2MB payload hits handler cleanly returning `413`); atomic `db.transaction()` dedup + `409 Conflict` + `tokio::join!` concurrency test; `lease_op_lock` + Phone lease handoff; WSS revocation lock + asserted WSS close; WSS `snapshot_required` + `approvals`; dynamic test booleans; `report.md` matching `raw/sp14-windows-metrics.json` exactly.
   - Verify `ADR-014` (`Proposed`), `50MB`/`200MB`/`1.5s`/`500ms` targets, `24h`/`72h` soak requirements, `SP-13` non-dependency, and physical MacBook/iPhone `Blocked` remain accurate.

## Output Format
1. Verification Header (`HEAD == {{CANDIDATE_SHA}}`, clean worktree).
2. Prior Finding Closure Table (`CDX-W4-001`..`008` + `CLD-W4-001`..`011`).
3. Round 2 Execution Matrix (`sp14_host` build, `2/2` tests, warnings, `skiff-sp14-*` count = 0).
4. Residual Findings (`CLD-W4R2-xxx`, `BLOCKING` or `NON-BLOCKING`).
5. Independent Gate Verdict: `PASS_WITH_CONSTRAINTS` | `FAIL_BLOCKING_FOUND` | `INCONCLUSIVE`.
