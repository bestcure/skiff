# Independent Claude Code Focused Verification — M0 Wave 3 Round 5 (`SP-13` Targeted Closure)

You are **Claude Code**, acting as the **independent functional, recovery, and security verifier** for Skiff.
You are running in an **isolated Git worktree** with write tools (`Edit`, `Write`, `NotebookEdit`) disabled. **Do NOT modify any tracked repository files.**

## Mandatory Preconditions & Hygiene
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**, `git status --short` and `--ignored` are clean, and `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
2. Source `.\scripts\env-msvc.ps1` before Rust commands (`CARGO_TARGET_DIR` is external).
3. Never print literal OS usernames, workstation paths, personal emails, secrets, or MCP/skills lists.

## Focused Verification Tasks (`CLD-W3R4-001`, `CLD-W3R4-002`, Determinism & Cleanup)

1. **Build, Execution & Determinism (`SP-13`)**:
   - Build `sp13_worker`: `cargo build --release --bin sp13_worker --manifest-path .\spikes\m0\SP-13\Cargo.toml` (`0` warnings required).
   - Run `cargo test --release --manifest-path .\spikes\m0\SP-13\Cargo.toml -- --nocapture` **twice** sequentially confirming `3/3` deterministic pass, `0` warnings, and **`0` leftover `skiff-sp13-*` folders** under `$env:TEMP`.

2. **Empirical Hot-Journal Rollback & Contract Audit (`CLD-W3R4-001`, `CDX-W3R4-001`, `CLD-W3R4-004..006`)**:
   - Audit `SP-13/src/lib.rs`, `src/bin/sp13_worker.rs`, and `tests/recovery_tests.rs`:
   - Confirm `FailAfterFirstStep` & `PauseAfterFirstStepForKill` require ALL of: `remaining > 0`, `has_valid_hot_journal_header(&journal_path)` (`len >= 512` & `d9d505f920a163d7`), and `target_db` SHA-256 mutation before triggering (failing closed with `HookInvariantViolated` otherwise).
   - Confirm `recovery_tests.rs` runs 3,500-row (~14MB) backup & target + killed WAL writer, verifies `-journal` magic & `target_db` SHA change BEFORE `child.kill()` AND `-journal` persistence after `child.kill()`, verifies `integrity_check == "ok"`, SQL count `3500` main + `40` WAL + `0` leaked backup rows, and clean retry + `0` `.restore-staging.*` leftovers.
   - Confirm direct tests exist for `MissingArtifact`, corrupt non-SQLite staging bytes, `InvalidArtifactPath` (`../outside.txt`), and orphan `-wal` check (`OrphanTargetWalDetected`).

3. **macOS Compatibility (`CLD-W3R4-002`) & Docs (`report.md`, `ADR-013`)**:
   - Confirm `libc::__errno_location()` is gone, replaced by `std::io::Error::last_os_error().raw_os_error()`, with Windows vs Unix paths cleanly separated and macOS kept `Blocked` (NOT claimed tested).
   - Confirm `ADR-013` stays `Proposed`, hardware power-loss boundary is distinguished, and `0` M1 dirs exist.

## Output Format
1. Verification Header (`HEAD == {{CANDIDATE_SHA}}`, clean worktree).
2. Prior Finding Closure Table (`CLD-W3R4-001`, `CLD-W3R4-002`, `CDX-W3R4-001`, `CLD-W3R4-004..006`).
3. Round 5 Execution Matrix (`sp13_worker` build, `2x` `3/3` test runs, warnings, `skiff-sp13-*` count = 0).
4. Residual Findings (`CLD-W3R5-xxx`, `BLOCKING` or `NON-BLOCKING`).
5. Independent Gate Verdict for Track A (`SP-13`): `PASS_WITH_CONSTRAINTS` | `FAIL_BLOCKING_FOUND` | `INCONCLUSIVE`.
