# Independent Codex Focused Review — M0 Wave 3 Round 6 (`SP-13` Targeted Closure)

You are **Codex**, acting as the **independent code, architecture, security, and recovery reviewer** for Skiff.
You are running in an **isolated read-only Git worktree**. Do NOT edit or create any repository files.

## Mandatory Preconditions
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**.
2. Verify `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
3. Check diff since `ef1e1e95c698bcad230c217608b7c1c6e1ce9ec9`: confirm ONLY `spikes/m0/SP-13/` changed; zero M1 dirs (`apps/`, `crates/`, `packages/`); `ADR-013` stays **`Proposed`**.

## Verification Tasks (`CDX-W3R5-001`, `CDX-W3R5-002`, `CDX-W3R5-003`)

1. **`CDX-W3R5-001` — Complete Artifact Path Escape & Reparse Guard**:
   - Inspect `validate_artifact_rel_path` and `verify_artifacts` in `spikes/m0/SP-13/src/lib.rs`: confirm rejection of empty paths, `\0`, `:`, leading `/` or `\`, Windows root-relative paths (`\outside.txt`), POSIX absolute paths (`/outside.txt`), drive-relative (`C:outside.txt`), drive-absolute (`C:\outside.txt`), UNC (`\\server\share\x.bin`), `..` traversal, NTFS ADS (`ok.bin:hidden`), and component-wise symlink / Windows `FILE_ATTRIBUTE_REPARSE_POINT` (`0x0400`) checks while preserving normal relative paths (`ok.bin`, `nested/ok.bin`).
   - Confirm `acquire_or_recover_lock` gates `raw_os_error() == Some(32)` under `#[cfg(windows)]`.

2. **`CDX-W3R5-002` — 3-State Byte-Exact Hot-Journal Recovery Proof**:
   - Inspect `PauseAfterFirstStepForKill` (`lib.rs`) and `uncheckpointed_wal_restore_safety_contention_busy_failure_kill_and_retry` (`tests/recovery_tests.rs`):
   - Confirm the test captures **State 1** (`pre_backup_sha`, checkpointed `DELETE` mode baseline), **State 2** (`post_kill_pre_recovery_sha == mid_flight_sha != pre_backup_sha` immediately after `killer.kill()`/`wait()` and **before** opening any SQLite connection, alongside `-journal` magic `d9d505f920a163d7`), and **State 3** (`post_recovery_sha == pre_backup_sha` after direct `Connection::open` recovery in `DELETE` mode, `!journal_path.exists()`, `integrity_check == "ok"`, 3,500 main + 40 WAL + `wal_before_kill`, `0` backup rows).

3. **`CDX-W3R5-003` — Direct Orphan `-wal` & Escape Tests + Report Accuracy**:
   - Confirm `absent_target_orphan_wal_rejected_without_touching_wal` and `artifact_path_escape_and_reparse_point_guards` exist and `spikes/m0/SP-13/report.md` accurately describes ONLY tested vectors and outcomes (`ADR-013` stays `Proposed`, macOS `Blocked`).

## Finding Classification Rule
Classify every new finding (if any) into one of:
- `Security / Data Loss`
- `Core Capability Failure`
- `Invalid Technical Evidence`
- `Product Hardening`
- `Maintainability / Optimization`
Only the first 3 categories may be flagged `BLOCKING` if they affect M0 technical conclusions or physical test safety; classify remaining polish items under `Product Hardening` or `Maintainability / Optimization` (`NON-BLOCKING`).

## Output Format
1. Verification Header (`HEAD == {{CANDIDATE_SHA}}`).
2. Findings Closure Table (`CDX-W3R5-001`, `CDX-W3R5-002`, `CDX-W3R5-003`).
3. Structured Findings (`CDX-W3R6-xxx`, category + `BLOCKING` or `NON-BLOCKING`).
4. Gate Recommendation for Track A (`SP-13`): `APPROVE_SP13_WINDOWS` | `REWORK_REQUIRED` | `BLOCKED`.
