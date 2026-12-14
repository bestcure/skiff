# Independent Claude Code Focused Verification — M0 Wave 3 Round 6 (`SP-13` Targeted Closure)

You are **Claude Code**, acting as the **independent functional, recovery, and security verifier** for Skiff.
You are running in an **isolated Git worktree** with write tools (`Edit`, `Write`, `NotebookEdit`) disabled. **Do NOT modify any tracked repository files.**

## Mandatory Preconditions & Hygiene
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**, `git status --short` and `--ignored` are clean, and `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
2. Source `.\scripts\env-msvc.ps1` before Rust commands (`CARGO_TARGET_DIR` is external).
3. Never print literal OS usernames, workstation paths, personal emails, secrets, or MCP/skills lists.

## Focused Verification Tasks (`CDX-W3R5-001`, `CDX-W3R5-002`, `CDX-W3R5-003`)

1. **Build, Execution & Determinism**:
   - Build `sp13_worker`: `cargo build --release --bin sp13_worker --manifest-path .\spikes\m0\SP-13\Cargo.toml` (`0` warnings).
   - Run `cargo test --release --manifest-path .\spikes\m0\SP-13\Cargo.toml -- --nocapture` **twice** sequentially confirming **`5/5` pass**, `0` warnings, and **`0` leftover `skiff-sp13-*` folders** under `$env:TEMP`.

2. **Empirical Audit of Fixes**:
   - Verify `artifact_path_escape_and_reparse_point_guards` exercises valid relative paths, Windows root-relative (`\outside.txt`), drive-relative (`C:outside.txt`), drive-absolute, UNC, parent traversal, NTFS ADS, AND real Windows directory junction (`mklink /J`), cleanly removing temp dirs afterward.
   - Verify `uncheckpointed_wal_restore_safety_contention_busy_failure_kill_and_retry` measures `post_kill_pre_recovery_sha` **between** `killer.wait()` and opening SQLite, confirms `post_kill_pre_recovery_sha == mid_flight_sha != pre_backup_sha`, and confirms byte-exact `post_recovery_sha == pre_backup_sha` after direct SQLite recovery.
   - Verify `absent_target_orphan_wal_rejected_without_touching_wal` directly tests `OrphanTargetWalDetected` with untouched `-wal` bytes and `0` `.restore-staging.*` leftovers, and `spikes/m0/SP-13/report.md` accurately matches tests (`ADR-013` stays `Proposed`, macOS stays `Blocked`).

## Finding Classification Rule
Classify every new finding (if any) into one of:
`Security / Data Loss` | `Core Capability Failure` | `Invalid Technical Evidence` | `Product Hardening` | `Maintainability / Optimization`.

## Output Format
1. Verification Header (`HEAD == {{CANDIDATE_SHA}}`, clean worktree).
2. Prior Finding Closure Table (`CDX-W3R5-001`, `CDX-W3R5-002`, `CDX-W3R5-003`).
3. Round 6 Execution Matrix (`sp13_worker` build, `2x` `5/5` tests, `0` warnings, `0` leftover temp folders).
4. Residual Findings (`CLD-W3R6-xxx`, category + `BLOCKING` or `NON-BLOCKING`).
5. Independent Gate Verdict for Track A (`SP-13`): `PASS_WITH_CONSTRAINTS` | `FAIL_BLOCKING_FOUND` | `INCONCLUSIVE`.
