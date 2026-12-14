# M0 Wave 3 Round 6 Summary — `SP-13` Targeted Closure (`99f01f2`)

- **Branch**: `spike/m0-wave3`
- **Candidate SHA**: `99f01f2ed8fd25229c63debfb5a2f7962540d652`
- **Prior Baseline**: `ef1e1e95c698bcad230c217608b7c1c6e1ce9ec9` (R5)
- **AGY Self-Check**: `cargo build --release --bin sp13_worker` (`0` warnings) + `cargo test --release` (`5 passed; 0 failed`, `4.26s`, `0` leftover `skiff-sp13-*` dirs)

## 1. Independent Verdicts (Verbatim)

- **Codex (`codex-99f01f2`)**: **`APPROVE_SP13_WINDOWS`** (`0` Blocking; `CDX-W3R6-001` Non-Blocking doc note) — [codex/raw-report.md](codex/raw-report.md)
- **Claude Code (`claude-99f01f2`)**: **`FAIL_BLOCKING_FOUND`** (`CLD-W3R6-001` `Security / Data Loss` Blocking; `CLD-W3R6-002..004` Non-Blocking; `2x` `5/5` Release pass, `0` warnings, `0` temp leaks) — [claude/raw-report.md](claude/raw-report.md)
- **Overall Track A Disposition (per Section 3 Single-Pass Cap)**: **`REWORK_REQUIRED`** *(Single remediation + independent verification pass completed; no extra auto-patch loop started; `SP-13` stays excluded from Wave 4 `SP-14` runtime paths)*

## 2. Prior Findings (`ef1e1e9`) Closure

All three Round 5 findings were verified **CLOSED** by both Codex and Claude Code:
- **`CDX-W3R5-001` (CLOSED)**: `validate_artifact_rel_path` + component-wise `symlink_metadata` / Windows `FILE_ATTRIBUTE_REPARSE_POINT` (`0x0400`) rejects empty, `\0`, `:`, leading `/` or `\`, `\outside.txt`, `/outside.txt`, `C:\outside.txt`, `C:outside.txt`, UNC `\\server\share\...`, `..`, `ok.bin:hidden`, and real `mklink /J` junctions (`InvalidArtifactPath`), while preserving `ok.bin` and `nested/ok.bin`.
- **`CDX-W3R5-002` (CLOSED)**: Empirical 3-state SHA proof verified (`State 1: pre_backup_sha` -> `State 2: post_kill_pre_recovery_sha == mid_flight_sha != pre_backup_sha` before opening SQLite, with `-journal` magic `d9d505f920a163d7` -> `State 3: post_recovery_sha == pre_backup_sha` after direct `Connection::open` recovery in `DELETE` mode, `integrity_check == "ok"`, `3500` main + `40` WAL + `wal_before_kill`, `0` backup rows).
- **`CDX-W3R5-003` (CLOSED for Tests)**: `absent_target_orphan_wal_rejected_without_touching_wal` & `artifact_path_escape_and_reparse_point_guards` pass deterministically (`OrphanTargetWalDetected`, untouched `-wal`, `0` staging leftovers).

## 3. Residual Findings & Classification (Section 3 Taxonomy)

| Finding ID | Category | Severity | M0 / Physical Impact & Disposition |
|---|---|---|---|
| **`CLD-W3R6-001`** | **`Security / Data Loss`** | **BLOCKING** | **Orphan `-journal` replay on absent `<target>`**: When `<target>` does not exist, `lib.rs:862-869` checks sibling `<target>-wal` (`OrphanTargetWalDetected`) but not sibling `<target>-journal`. Claude empirically showed an orphan `-journal` next to a missing DB path replays into the newly restored DB (silently contaminating backup content with `Ok(())` in Scenario B, or leaving a corrupt DB on disk in Scenario A). Does **not** block Wave 4 `SP-14` physical tests (isolated); must add sibling `-journal` & `-shm` guard + regression before M0 Gate or carry as mandatory M1 Persistence Broker blocker. |
| **`CDX-W3R6-001` / `CLD-W3R6-002`** | `Invalid Technical Evidence` / `Maintainability` | Non-Blocking | `SP-13/report.md:25` table row conflates `MissingArtifact`/`ArtifactIntegrityFailure`/staging failure wording under `InvalidArtifactPath` and cites `artifact_path_escape_and_reparse_point_guards` instead of WAL test steps 3a/3b. Correct in next doc sync (`M1` / Wave 5). |
| **`CLD-W3R6-003`** | `Maintainability / Optimization` | Non-Blocking | `ADR-013` body references R4/R5 text (`3/3` instead of R6 `5/5`); `Proposed` status & macOS `Blocked` are accurate. |
| **`CLD-W3R6-004`** | `Product Hardening` | Non-Blocking | TOCTOU window between `path_has_reparse_or_symlink` & `std::fs::read` (addressed by M1 Broker handle-relative reads); failed post-checkpoint restore leaves `DELETE` journal mode. Tracked for **M1 Persistence & Security Broker**. |

## 4. Platform Boundary
- Windows Release suite (`5/5` x2) verified; POSIX/macOS (`flock`, `last_os_error()`, `is_symlink()`) remains **`Blocked`** pending MacBook execution. `ADR-013` stays **`Proposed`**.
