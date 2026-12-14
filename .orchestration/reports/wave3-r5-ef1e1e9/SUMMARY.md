# M0 Wave 3 Round 5 Summary — `SP-13` Targeted Closure (`ef1e1e9`)

- **Branch**: `spike/m0-wave3`
- **Candidate SHA**: `ef1e1e95c698bcad230c217608b7c1c6e1ce9ec9`
- **Prior Baseline**: `ff1e44b385619502b04d866e36b9708bc972da9e` (R4)
- **AGY Self-Check**: `cargo build --release --bin sp13_worker` (`0` warnings) + `cargo test --release` (`3 passed; 0 failed`, `4.17s`, `0` leftover `skiff-sp13-*` dirs)

## 1. Independent Verdicts (Verbatim)

- **Codex (`codex-ef1e1e9`)**: **`REWORK_REQUIRED`** — [codex/raw-report.md](codex/raw-report.md)
- **Claude Code (`claude-ef1e1e9`)**: **`PASS_WITH_CONSTRAINTS`** — [claude/raw-report.md](claude/raw-report.md)
- **Overall Track A Disposition (per Section 4 Single-Pass Rule)**: **`REWORK_REQUIRED`** (maximum 1 focused remediation + verification pass reached; **no second automatic patch loop started** pending user approval).

## 2. Finding Disposition Summary

| Finding ID | Origin vs New Cause | Product Risk vs Evidence Gap | Summary |
|---|---|---|---|
| **`CDX-W3R5-001`** (`BLOCKING`) | **New** (introduced in R5 `validate_rel_path`) | **Real product boundary risk** | Windows root-relative paths like `\outside.txt` lack `Prefix`/`ParentDir` and are not `is_absolute()`, bypassing validation (`has_root()` not checked) and joining onto drive root (`C:\outside.txt`). |
| **`CDX-W3R5-002`** (`BLOCKING`) | **Original** (`CLD-W3R4-001` test proof) | **Test evidence gap** | `recovery_tests.rs` verifies hot-journal magic & size after `kill()`/`wait()` and SQLite recovery afterward, plus lib hooks require post-checkpoint mutation before kill, but test does not hash `target_db` directly between `kill()` and reopening SQLite. (Claude R5 independently verified this externally in Experiment B.) |
| **`CDX-W3R5-003` / `CLD-W3R5-001`** (`NON-BLOCKING`) | **New** (`report.md` wording mismatch) | **Documentation / test gap** | `OrphanTargetWalDetected` guard exists (`lib.rs:800-807`) and passed Claude's external Experiment A, but `tests/` has no in-repo test despite `report.md:7` claiming one. |
| **`CLD-W3R4-002` / `CLD-W3R5-004`** | Closed w/ constraint (`NON-BLOCKING`) | **Cross-platform gap** | `libc::__errno_location()` replaced by `std::io::Error::last_os_error().raw_os_error()`; remaining minor POSIX leakage in `raw_os_error() == Some(32)` without `#[cfg(windows)]` and `cmd.exe` test helper without `#[cfg(windows)]`. macOS remains **`Blocked`**. |
| **`CLD-W3R5-002..006`** (`NON-BLOCKING`) | Minor test hardening | **Test evidence polish** | Pre-checkpoint SHA baseline in test assertion, `HookInvariantViolated` test-only post-commit order, doc typo (`../escape` vs `../outside.txt`), corrupt staging error-kind check. |

## 3. Structural Architecture Assessment & User Options

- **Structural Design Defect?**: **No.** Both reviewers confirmed the core SQLite Online Backup + exclusive lock + hot rollback-journal crash-atomicity design, uncheckpointed WAL retention, and `last_os_error()` cleanup are sound (`CLD-W3R4-002`, `CLD-W3R4-004`/`005` closed; Claude Experiment A/B/C verified orphan `-wal` fail-closed and exact byte-level rollback).
- **Recommended Options for User Decision**:
  - **Option A (Recommended before M0 Gate)**: Authorize a single tightly scoped R6 micro-patch on `spike/m0-wave3`: add `!p.has_root()` in `SP-13/src/lib.rs`, add post-kill pre-open target SHA comparison + orphan `-wal` regression + `#[cfg(windows)]` guards in `SP-13`, then run 1 final Codex/Claude check.
  - **Option B**: Proceed with Wave 4 physical verification immediately (already isolated: `SP-14` does not invoke `SP-13` restore), and register `CDX-W3R5-001` (`has_root()`) and `CLD-W3R5-001`/`004` as mandatory M1 persistence broker requirements.
