# Independent Claude Code Focused Verification — M0 Wave 4 Round 5 (`SP-14` Targeted Closure & Windows Package)

You are **Claude Code**, acting as the **independent functional, recovery, security, and performance verifier** for Skiff.
You are running in an **isolated Git worktree** with write tools (`Edit`, `Write`, `NotebookEdit`) disabled. **Do NOT modify any tracked repository files.**

## Mandatory Preconditions & Hygiene
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**, `git status --short` and `--ignored` are clean, and `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
2. Source `.\scripts\env-msvc.ps1` before Rust commands (`CARGO_TARGET_DIR` is external).
3. Never print literal OS usernames, workstation paths, personal emails, secrets, or MCP/skills lists.

## Focused Verification Tasks (`CDX-W4R4-001..006`, `CLD-W4R4-001..005`)

1. **Kit Sanitizer & Parent-Shell `MISSING_TOOLS` (`CDX-W4R4-006`, `CLD-W4R4-003`)**:
   - Run `"C:\Program Files\Git\bin\bash.exe" -lc "bash spikes/m0/SP-14/kit/test-kit-sanitizer.sh"` and confirm exit `0` + `SP14_KIT_SANITIZER_ALL_PASS` (including `4b` restricted-PATH verification confirming `00-summary.json` `missing_tools` matches `MISSING_TOOL=` lines).

2. **Safe Launcher & Space+Korean `-DataDir` (`CDX-W4R4-003`, `CDX-W4R4-004`, `CLD-W4R4-004`)**:
   - Run `powershell -ExecutionPolicy Bypass -File .\spikes\m0\SP-14\kit\test-windows-launcher.ps1` and confirm exit `0` + `SP14_WINDOWS_LAUNCHER_ALL_PASS` (space+Korean `-DataDir`, `user-sentinel.txt` preserved across BOTH healthy run and port-conflict error, `0` leaked `skiff-run-*` subdirs).

3. **Release Build, Determinism & 260-Event Backlog + Cancellation Proof (`CDX-W4R4-001..002`, `CLD-W4R4-001..002`)**:
   - Build Release host: `cargo build --release --bin sp14_host --manifest-path .\spikes\m0\SP-14\Cargo.toml` (`0` warnings).
   - Run `cargo test --release --manifest-path .\spikes\m0\SP-14\Cargo.toml -- --nocapture` **twice** sequentially confirming **`5/5` deterministic pass**, `0` warnings, `WS_OUTBOUND_QUEUE_CAP = 64`, `SP14_BACKLOG_REPLAY_260` (`delivered_events: 270`, `1..=270`, `overflow_drops: 0`), `overflow_drops >= 1` in live socket backpressure test, `PrePollRevokeSink` passing, and **`0` leftover `skiff-sp14-*` folders** under `$env:TEMP`.
   - Confirm `SP-14/report.md` and `MACBOOK_RUNBOOK.md` accurately reflect results and keep Physical MacBook/iPhone/Direct-DERP **`Blocked`** (`ADR-014` `Proposed`).

## Finding Classification Rule
Classify every new finding (if any) into:
`Security / Data Loss` | `Core Capability Failure` | `Invalid Technical Evidence` | `Product Hardening` | `Maintainability / Optimization`.

## Output Format
1. Verification Header (`HEAD == {{CANDIDATE_SHA}}`, clean worktree).
2. Prior Finding Closure Table (`CDX-W4R4-001..006`, `CLD-W4R4-001..005`).
3. Round 5 Execution Matrix (`test-kit-sanitizer.sh`, `test-windows-launcher.ps1`, `sp14_host` build, `2x` `5/5` Release tests, `skiff-sp14-*` = 0).
4. Residual Findings (`CLD-W4R5-xxx`, category + `BLOCKING` or `NON-BLOCKING`).
5. Independent Gate Verdict for Track B (`SP-14` Windows & Package): `PASS_WITH_CONSTRAINTS` | `FAIL_BLOCKING_FOUND` | `INCONCLUSIVE`.
