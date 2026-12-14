# SP-13: Recovery & Resilience (Windows Multi-Process + SQLite WAL Baseline)

- **Spike ID**: `SP-13`
- **Round 5 Closure Scope (`CLD-W3R4-001`, `CLD-W3R4-002`, `CDX-W3R4-001`, `CLD-W3R4-004`/`005`/`006`)**:
  1. Multi-page (3,500 rows / ~14 MB, `pages_per_step = 600`) hot rollback-journal regression proving authentic `SQLITE_HOT_JOURNAL_MAGIC` (`d9d505f920a163d7`) header spill AND partial on-disk target file mutation before injected failure and process hard-kill (`--crash-mid-restore`), plus full WAL + main data SQL & `integrity_check` verification.
  2. Cross-platform `std::io::Error::last_os_error()` in `#[cfg(unix)] query_process_state` replacing Linux-only `libc::__errno_location()`, cleanly separating Windows & macOS paths (macOS remains untested until physical Wave 4 run).
  3. Direct pre-abort tests for `MissingArtifact`, corrupt non-SQLite backup bytes with valid SHA-256, `InvalidArtifactPath` (`../escape`), absent-target orphan `-wal` rejection, and explicit temp dir deletion assertion (`0` leftover folders).
- **Verdict (Pending Round 5 Independent Verification)**: Windows Release suite (`3/3` tests, `0` warnings, `0` temp leaks) verified; POSIX/macOS `flock` + `sysctl`/reboot recovery remain **`Blocked`** until executed on physical MacBook hardware.
- **Environment**: Windows 11 (`x86_64`), Rust `1.100.1` (`--release`), `rusqlite 0.34.0` (`bundled` SQLite WAL + `backup`), `sha2 0.10.9`, `windows-sys 0.59.0` (`libc 0.2` target-gated on Unix).

---

## 1. Empirically Verified Resilience & Restore Safety Matrix

| Scenario | Verification Result | Raw Evidence |
|---|---|---|
| **Kernel-Exclusive Lock & 6-Way Race (`CDX-W3-006`)** | `6` concurrent `sp13_worker.exe` launches racing on `runtime.lock` (`share_mode(0)`): strictly **`1` acquired lock**, **`5` exited `LOCK_CONFLICT` (`3`)** | `multi_process_ui_close_exclusive_lock_contention_and_pid_reuse_defense` |
| **Separate UI Process Close -> Runtime Survival (`CDX-W3-008`)** | Separate `--ui-client` read heartbeat & exited while `sp13_worker.exe` stayed alive & incremented ticks | `multi_process_ui_close_exclusive_lock_contention_and_pid_reuse_defense` |
| **Hard-Kill + `GetProcessTimes` PID-Reuse Defense** | Hard-killed worker recovered cleanly; live process with mismatched `create_time_100ns` rejected as recycled PID *(Note: `ERROR_ACCESS_DENIED` fail-closed branch inspected by code review)* | `multi_process_ui_close_exclusive_lock_contention_and_pid_reuse_defense` |
| **Real Mid-TX (`BEGIN IMMEDIATE`) Hard-Kill & `UnknownOutcome`** | Hard-killed `--crash-mid-tx` worker uncommitted TX rolled back; `run-1` became `interrupted`; external command reset `auto_retry_eligible = 1 -> 0` under `UnknownOutcome`; missed routine flagged `Missed` | `real_crash_mid_tx_wal_rollback_single_read_restore_and_reboot` |
| **Unified `runtime.lock` Mutual Exclusion vs Active DB Writer** | Active `sp13_worker` holding `runtime.lock` caused `restore_from_backup` to fail closed (`ActiveRuntimeLockConflict`), preserving 3,500 main + 40 WAL rows | `uncheckpointed_wal_restore_safety_contention_busy_failure_kill_and_retry` |
| **Checkpoint Busy / Stray Reader Protection** | Stray reader holding `BEGIN DEFERRED` over uncheckpointed `<target>-wal` caused `PRAGMA wal_checkpoint(TRUNCATE)` (`CheckpointBusy`) abort, preserving all rows | `uncheckpointed_wal_restore_safety_contention_busy_failure_kill_and_retry` |
| **Pre-Flight SHA-256, Staging `integrity_check`, Missing/Corrupt/Traversal Artifacts** | Corrupt artifact (`ArtifactIntegrityFailure`), missing artifact (`MissingArtifact`), non-SQLite backup w/ valid SHA-256, and `../outside.txt` (`InvalidArtifactPath`) all rejected **before** opening/mutating target | `uncheckpointed_wal_restore_safety_contention_busy_failure_kill_and_retry` |
| **Mid-Backup Failure & Read-Only Target After Hot Journal Spill (`CLD-W3R4-001`)** | Read-only target aborted cleanly; `FailAfterFirstStep` (`pages_per_step=600` over 3,500-row DB) proved `hot_journal_magic=d9d505f920a163d7` + `target_mutated=true` while `remaining > 0`, then rolled back 100% of 3,500 main + 40 WAL rows (`integrity_check == "ok"`) | `uncheckpointed_wal_restore_safety_contention_busy_failure_kill_and_retry` |
| **Mid-Restore Hard-Kill Hot-Journal Rollback & Retry Staging Cleanup** | `--crash-mid-restore` printed `journal_magic=d9d505f920a163d7 target_mutated=true remaining=...`; test process independently verified `-journal` magic header AND target DB SHA-256 mutation **before** `child.kill()` AND `-journal` persistence immediately post-kill; reopen recovered 100% of 3,500 main + 40 WAL + `wal_before_kill` rows (`0` backup leaks); retry restore succeeded (`routines.enabled=0`, 3,500 backup rows, `integrity_check=ok`) and swept all `.restore-staging.*` & temp folders (`0` leftover) | `uncheckpointed_wal_restore_safety_contention_busy_failure_kill_and_retry` |

---

## 2. Commands, Durability Boundaries & Artifacts

```powershell
. .\scripts\env-msvc.ps1
cargo build --release --bin sp13_worker --manifest-path .\spikes\m0\SP-13\Cargo.toml
cargo test --release --manifest-path .\spikes\m0\SP-13\Cargo.toml -- --nocapture
```

- **Durability Boundary**: Tests empirically prove **process-crash / mid-backup hot-journal atomicity** under Windows NTFS + SQLite `PRAGMA synchronous = FULL` + `<target>-journal`. Physical **power-loss hardware durability** additionally depends on storage controller / disk write-cache (`FUA`) behavior outside process-kill scope.
- **Platform Separation**: Windows `share_mode(0)` + `GetProcessTimes` vs Unix `flock` + `std::io::Error::last_os_error()` are cleanly separated via `#[cfg]`; POSIX/macOS execution remains **`Blocked`** until run on real MacBook hardware.
- Raw summary JSON: [`raw/sp13-report.json`](raw/sp13-report.json)
- Raw test log: [`raw/sp13-tests.log`](raw/sp13-tests.log)
- Related ADR: [`ADR-013`](../../../docs/adr/ADR-013-recovery-resilience.md) (`Proposed`)
