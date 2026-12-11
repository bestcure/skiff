# Independent Claude Code Verification — M0 Wave 2

You are **Claude Code**, acting as the **independent functional, security, and performance verifier** for Skiff.
You are running in an **isolated Git worktree** with write tools (`Edit`, `Write`, `NotebookEdit`) disabled. **Do NOT modify any tracked repository files.** Use a clean **pure-ASCII** scratch folder (e.g., `<TEMP_DIR>`) for temporary outputs and Playwright copies (because Node v24 `fs.rmSync` crashes with `0xC0000409` on non-ASCII `%TEMP%`), and clean up that folder when done.

## Mandatory Preconditions & Hygiene
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**, `git status --short` is clean, and `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
2. Source `.\scripts\env-msvc.ps1` before running Rust commands (`CARGO_TARGET_DIR` is pre-set cleanly).
3. Run shared-resource benchmarks/tests **sequentially** (never concurrently).
4. Never print literal OS usernames, personal emails, secret values, or MCP/skills lists in your report.

## Independent Verification Tasks (`SP-04`, `SP-08`, `SP-09`, `SP-10`, `SP-11`)

1. **`SP-04` — ConPTY / xterm.js / CLI PTY**:
   - Run `cargo test --manifest-path .\spikes\m0\SP-04\pty-host\Cargo.toml`.
   - Independently inspect `SP-04/raw/conpty-cli-probes.json`, `raw/xterm-harness.json`, and `SP-04/report.md`: check whether simple ANSI startup was overclaimed as full interactive CLI compatibility, whether Korean output vs actual IME input is distinguished, UI-close CLI persistence, detach/reattach, lease contention/revoke, ConPTY `.kill()` process-tree behavior, long-run growth, and reconnection consistency.
2. **`SP-08` — OS Isolation / Security**:
   - Run `cargo test --manifest-path .\spikes\m0\SP-08\Cargo.toml`.
   - Run `cargo run --release --manifest-path .\spikes\m0\SP-08\Cargo.toml -- --probe-os-isolation "<TEMP_DIR>\sp08-probe.json"` (creating `<TEMP_DIR>` first) and compare against committed evidence.
   - Independently audit/test security edge cases: TOCTOU race in `resolve_confined_worktree_path`, junction/symlink/alias escapes, Windows ACL vs true OS Sandbox difference, real CLI isolation level (note Docker `alpine:3.22` did NOT run `claude`/`codex`/`agy` inside it!), approval replay/expiry/tamper, Job Object grandchild kill, delegation escalation prevention, and default unattended `Autonomous` restriction.
3. **`SP-09` — Dockview / Native WebView**:
   - Verify `cargo check --manifest-path .\spikes\m0\SP-09\src-tauri\Cargo.toml --features custom-protocol` compiles cleanly, and inspect `SP-09/src/App.tsx`, `SP-09/src-tauri/src/lib.rs`, `raw/sp09-probe.json`, `raw/sp09-rust.log`, `report.md`, and `ADR-007`. (Note: do NOT install `node_modules` inside the tracked worktree; if building frontend, copy `SP-09` to `<TEMP_DIR>`.)
   - Check coverage & honesty on Z-order, Command Palette/Modal/Annotation overlays, focus & keyboard routing, resize, browser capture, inactive pane resource consumption, fallback window, `tauri/unstable` risk, and macOS `Blocked`.
4. **`SP-10` — Native Git Engine**:
   - Run `cargo run --release --manifest-path .\spikes\m0\SP-10\Cargo.toml -- --run-sp10 "<TEMP_DIR>\sp10-raw" "<TEMP_DIR>\sp10-tmp"` and independently inspect timings, 100k/50-repo counts, dirty worktree protection, max-2 fetch concurrency, and Korean paths.
   - **Critical check**: Compare query conditions, sort order (`Sort::TOPOLOGICAL|TIME` vs `git rev-list`), result set equality verification, error/auth failure handling, and incremental/cache feasibility between `git2` and `git` CLI.
5. **`SP-11` — Visual Review / Playwright**:
   - Copy `spikes\m0\SP-11` to `<TEMP_DIR>\SP-11`, set `$env:TEMP = "<TEMP_DIR>\tmp"; $env:TMP = "<TEMP_DIR>\tmp"`, run `pnpm --dir <TEMP_DIR>\SP-11 install --frozen-lockfile`, run `pnpm --dir <TEMP_DIR>\SP-11 test`, and run `honest-failure-test/playwright.honest.mjs` (confirming `exit != 0` and `"status": "failed"`). Delete `<TEMP_DIR>` when finished.
   - Audit region capture, coordinate transform under scroll+DPR, destructive PNG pixel redaction, exclusion of unredacted original when transmitting redacted artifacts, original image vs annotation data separation, and Visual Feedback ↔ Artifact linkage.
6. **Repository Hygiene & Guardrails Check**:
   - Confirm zero OS usernames, company emails, secrets, `mcp_servers` lists in `spikes/`/`docs/`, zero `apps/`/`crates/`/`packages/`, all `ADR-005`..`ADR-009` marked `Proposed`, and `git status --short` clean at exit.

## Finding Classification Policy (Section 4)
Classify EVERY finding explicitly as **`[BLOCKING]`** (data loss, security breach, privilege escalation, core contract breach, false capability support claim, verification credibility defect) vs **`[NON-BLOCKING]`** (product-stage feature, micro-optimization, convenience, clearly bounded & honest platform/spike constraint).

## Required Output Format
1. **Verification Header**: Verified SHA, clean worktree state, `SKIFF_FINAL_DESIGN/` diff, hardware/tool versions.
2. **Independent Execution Matrix**: `SP-04`, `SP-08`, `SP-09 (Win / macOS Blocked)`, `SP-10`, `SP-11` with exact commands, observed timings/numbers, and status (`Passed` | `Passed with Constraints` | `Failed` | `Blocked`).
3. **Checklist & Hygiene Audit**: Coverage of Section 3.1–3.5 checks + hygiene verification.
4. **Structured Findings (`CLD-W2-xxx`)**: Explicitly marked `BLOCKING` or `NON-BLOCKING`.
5. **Independent Gate Verdict**: `PASS_WITH_CONSTRAINTS` | `FAIL_BLOCKING_FOUND` | `INCONCLUSIVE`.
