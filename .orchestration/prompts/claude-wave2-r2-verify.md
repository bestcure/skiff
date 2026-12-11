# Independent Claude Code Targeted Round 2 Verification — M0 Wave 2 (`4d44a80`)

You are **Claude Code**, acting as the **independent functional, security, and performance verifier** for Skiff.
You are running in an **isolated Git worktree** with write tools (`Edit`, `Write`, `NotebookEdit`) disabled. **Do NOT modify any tracked repository files.** Use a clean **pure-ASCII** scratch folder (`<TEMP_DIR>`) for temporary outputs and Playwright copies (because Node v24 `fs.rmSync` crashes with `0xC0000409` on non-ASCII `%TEMP%`), set `$env:TEMP = "<TEMP_DIR>\tmp"; $env:TMP = $env:TEMP`, and delete `<TEMP_DIR>` before finishing.

## Mandatory Preconditions & Hygiene
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**, `git status --short` is clean, and `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
2. Source `.\scripts\env-msvc.ps1` before running Rust commands (`CARGO_TARGET_DIR` is pre-set).
3. Run performance/shared-resource commands **sequentially** (never concurrently).
4. Never print literal OS usernames, personal/corporate emails, secret values, or MCP/skills/plugin lists in your report.
5. **Targeted Round 2 Scope**: Do NOT re-run Wave 1 (`SP-01/02/03/05`). Independently execute & verify all Round 2 remediations (`CDX-W2-001`..`CDX-W2-010`, `CLD-W2-001`..`CLD-W2-006`) and their regression surfaces.

## Independent Verification Tasks

1. **`SP-04` (Targeted Verification of `CDX-W2-001/002`, `CLD-W2-004`)**:
   - Run `cargo test --manifest-path .\spikes\m0\SP-04\pty-host\Cargo.toml` and confirm all `5` tests pass (`incremental_utf8_stream_decoder_preserves_split_korean_bytes`, `conpty_kill_pane_terminates_grandchild_and_natural_exit_updates_state`, `revoke_control_lease`, `truncated` + `raw_bytes`).
   - Inspect `SP-04/raw/conpty-cli-probes.json`, `SP-04/report.md`, `SP-04/xterm-harness/src/main.ts`, and `ADR-005` for honest startup ANSI / UTF-8 output scope.

2. **`SP-08` (Targeted Security & Probe Verification of `CDX-W2-003/004/005`, `CLD-W2-001/002/007/008/009`)**:
   - Run `cargo test --manifest-path .\spikes\m0\SP-08\Cargo.toml` and verify relative-cwd bypass fix, extended secret filenames, handle-based hardlink/reparse check (`open_confined_readonly_file`), `CREATE_SUSPENDED` Job assignment, host-issued actor-bound `ApprovalRegistry`, delegation ceiling, and `Custom` `< L2` denial.
   - Run `cargo run --release --manifest-path .\spikes\m0\SP-08\Cargo.toml -- --probe-os-isolation "<TEMP_DIR>\sp08-probe.json"` and verify primitive-only classification + `real_agent_l2_l3_overall: Not Verified`.

3. **`SP-09` (Targeted Verification of `CDX-W2-008`, `CLD-W2-006/014`)**:
   - Run `cargo check --manifest-path .\spikes\m0\SP-09\src-tauri\Cargo.toml` (without modifying tracked files) and verify `SP-09/src/App.tsx`, `SP-09/src-tauri/src/lib.rs`, `raw/sp09-probe.json`, `docs/verification/macos-platform-repro.md`, `SP-09/report.md`, and `ADR-007` (per-panel inactive tick, structural roundtrip, `ResizeObserver` moves, visible fallback window close Result, IPC-scoped claims, macOS `Blocked`).

4. **`SP-10` (Targeted Benchmark Parity Verification of `CDX-W2-006/007`, `CLD-W2-003`)**:
   - Run `cargo run --release --manifest-path .\spikes\m0\SP-10\Cargo.toml -- --run-sp10 "<TEMP_DIR>\sp10-raw" "<TEMP_DIR>\sp10-tmp"`.
   - Independently check all 4 500-OID parity assertions (`linear Sort::NONE`, `linear TOPOLOGICAL|TIME vs --date-order`, `skewed 300-merge`), matched cold/warm timings, `commit-graph` speedup, clean worktree delete without `--force`, and `GIT_TERMINAL_PROMPT=0` offline fetch error handling, comparing against `SP-10/raw/sp10-benchmark.json`, `SP-10/report.md`, and `ADR-008`.

5. **`SP-11` (Targeted Visual Review Verification of `CDX-W2-009/010/011`, `CLD-W2-005/019`)**:
   - Copy `spikes\m0\SP-11` to `<TEMP_DIR>\SP-11`, set `$env:TEMP = "<TEMP_DIR>\tmp"; $env:TMP = $env:TEMP`, run `pnpm --dir <TEMP_DIR>\SP-11 install --frozen-lockfile`, run `pnpm --dir <TEMP_DIR>\SP-11 test`, and run `npx playwright test -c honest-failure-test/playwright.honest.mjs`.
   - Confirm clean `3/3` pass (`unexpected: 0`), `unexpected: 1` honest failure, DPR=2 `clip` region capture, full-box pixel mask (`nonMaskedPixels: 0`), and `visual-feedback-bundle.json` excluding `SYNTH_SECRET_TOKEN_9911` and original PNG. Compare against committed `SP-11/raw/` and `ADR-009`.
   - Clean up `<TEMP_DIR>` completely and verify `git status --short` is clean before finishing.

## Required Output Format
1. **Verification Header**: Verified SHA, clean worktree state, `SKIFF_FINAL_DESIGN/` diff, toolchain.
2. **Round 1 Blocking Disposition Table (`CDX-W2-001`..`CDX-W2-010`, `CLD-W2-001`..`CLD-W2-006`)**: `ID | Spike | Status (RESOLVED | STILL_OPEN) | Verified Evidence`.
3. **Round 2 Independent Execution Matrix**: Commands run & exact observed numbers across `SP-04`, `SP-08`, `SP-09`, `SP-10`, `SP-11`.
4. **New / Remaining Findings (`CLD-W2-xxx`)**: Explicitly marked **`[BLOCKING]`** or **`[NON-BLOCKING]`**.
5. **Independent Gate Verdict**: `PASS_WITH_CONSTRAINTS` | `FAIL_BLOCKING_FOUND` | `INCONCLUSIVE`.
