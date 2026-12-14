# Independent Codex Focused Review — M0 Wave 3 Round 5 (`SP-13` Targeted Closure)

You are **Codex**, acting as the **independent code, architecture, security, and recovery reviewer** for Skiff.
You are running in an **isolated read-only Git worktree**. Do NOT edit or create any repository files.

## Mandatory Preconditions
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**.
2. Verify `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
3. Check diff since `ff1e44b385619502b04d866e36b9708bc972da9e`: confirm ONLY `spikes/m0/SP-13/` and `docs/adr/ADR-013-recovery-resilience.md` changed; zero M1 dirs (`apps/`, `crates/`, `packages/`); `ADR-013` stays **`Proposed`**.

## Verification Tasks (`CLD-W3R4-001`, `CLD-W3R4-002`, `CDX-W3R4-001`, `CLD-W3R4-004`/`005`/`006`)

1. **SQLite Hot-Journal Empirical Proof (`CLD-W3R4-001`)**:
   - Inspect `SP-13/src/lib.rs`, `src/bin/sp13_worker.rs`, and `tests/recovery_tests.rs`:
   - Confirm hooks (`FailAfterFirstStep`, `PauseAfterFirstStepForKill`) do NOT fire until **all three invariants hold simultaneously**: `prog.remaining > 0`, `has_valid_hot_journal_header(&journal_path)` (`len >= 512` & `SQLITE_HOT_JOURNAL_MAGIC = [0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7]`), AND `sha256_hex(target_db) != pre_backup_target_sha` (returning `HookInvariantViolated` if `StepResult::Done` finishes first).
   - Confirm tests seed multi-page DBs (~3,500 rows / ~14 MB > SQLite pager cache) + uncheckpointed WAL rows, verify `has_valid_hot_journal_header` AND `target_db` byte mutation in the test process before `child.kill()` AND immediately after kill, verify `PRAGMA integrity_check == "ok"` + SQL retention of all 3,500 main + 40 WAL + marker rows + `0` backup rows, and verify post-kill retry + staging/temp dir cleanup (`assert!(!dir.exists())`).

2. **macOS / POSIX Compatibility (`CLD-W3R4-002`)**:
   - Confirm `query_process_state` replaces Linux-specific `*libc::__errno_location()` with `std::io::Error::last_os_error().raw_os_error()`, cleanly separates Windows vs Unix branches, and does **not** claim macOS passed without hardware execution (`report.md` / `ADR-013`).

3. **Targeted Hardening (`CDX-W3R4-001`, `CLD-W3R4-004`/`005`/`006`)**:
   - Confirm absent target branch checks orphan `-wal` (`OrphanTargetWalDetected`), `verify_artifacts` rejects absolute/`..` traversal (`InvalidArtifactPath`), and tests directly exercise `MissingArtifact`, corrupt non-SQLite bytes w/ valid SHA-256, and `TempDirGuard` (`assert!(!dir.exists())`).
   - Confirm `report.md` and `ADR-013` accurately separate software crash/hot-journal atomicity from hardware power-loss durability.

## Output Format
1. Verification Header (`HEAD == {{CANDIDATE_SHA}}`).
2. Findings Closure Table (`CLD-W3R4-001`, `CLD-W3R4-002`, `CDX-W3R4-001`, `CLD-W3R4-004..006`).
3. Structured Findings (`CDX-W3R5-xxx`, `BLOCKING` or `NON-BLOCKING`).
4. Gate Recommendation for Track A (`SP-13`): `APPROVE_SP13_WINDOWS` | `REWORK_REQUIRED` | `BLOCKED`.
