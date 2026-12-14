# SP-13: Recovery & Resilience (Windows Multi-Process + SQLite WAL Baseline)

- **Spike ID**: `SP-13`
- **Round 4 Scope (`CDX-W3R3-001` Focused Remediation)**: Unified exclusive `runtime.lock` ownership across Runtime/DB Writers and Restore, verified `PRAGMA wal_checkpoint(TRUNCATE)` (`busy == 0`), pre-flight backup & artifact SHA-256 verification, SQLite Online Backup API (`Backup::step`) under hot rollback-journal crash atomicity (zero manual pre-deletion of target `-wal`/`-shm`), and post-commit staging cleanup.
- **Verdict (Pending Round 4 Independent Verification)**: Windows Release suite (`3/3` tests, `0` warnings) verified; POSIX/macOS `flock` + `sysctl`/reboot recovery remain **`Blocked`** pending Wave 4.
- **Environment**: Windows 11 (`x86_64`), Rust `1.100.1` (`--release`), `rusqlite 0.34.0` (`bundled` SQLite WAL + `backup`), `sha2 0.10.9`, `windows-sys 0.59.0`, Win32 `share_mode(0)` exclusive file lock (`libc::flock` `#[cfg(unix)]` compiled target-ready, untested until Wave 4)

---

## 1. Empirically Verified Resilience & Restore Safety Matrix

| Scenario | Verification Result | Raw Evidence |
|---|---|---|
| **Kernel-Exclusive Lock & 6-Way Race (`CDX-W3-006`)** | `6` concurrent `sp13_worker.exe` launches racing on `runtime.lock` (`share_mode(0)`): strictly **`1` acquired lock**, all **`5` contenders exited `LOCK_CONFLICT` (`3`)** | `multi_process_ui_close_exclusive_lock_contention_and_pid_reuse_defense` |
| **Separate UI Process Close -> Runtime Survival (`CDX-W3-008`)** | Separate OS child `--ui-client` read heartbeat and exited cleanly while `sp13_worker.exe` stayed alive (`try_wait() == None`) and incremented ticks cleanly | `multi_process_ui_close_exclusive_lock_contention_and_pid_reuse_defense` |
| **Hard-Kill + `GetProcessTimes` PID-Reuse Defense** | Hard-killing worker released `share_mode(0)` kernel handle cleanly; unrelated live process with mismatched `create_time_100ns` recovered as recycled PID. *(`ERROR_ACCESS_DENIED` branch inspected rather than triggered against elevated OS PID)* | `multi_process_ui_close_exclusive_lock_contention_and_pid_reuse_defense` |
| **Real Mid-TX (`BEGIN IMMEDIATE`) Hard-Kill Recovery & `UnknownOutcome`** | Separate OS child `--crash-mid-tx` was hard-killed (`child.kill()`); fresh connection proved uncommitted TX rolled back, `run-1` transitioned to `interrupted`, external `cmd-ext-push-1` reset `auto_retry_eligible = 1 -> 0` under `UnknownOutcome`, missed routine flagged `Missed` | `real_crash_mid_tx_wal_rollback_single_read_restore_and_reboot` |
| **Unified Lock Ownership vs Active DB Writer (`CDX-W3R3-001`)** | `restore_from_backup` acquires the **exact same `runtime.lock`** used by DB writers (`acquire_or_recover_lock`). While active `sp13_worker` held `runtime.lock`, restore failed closed (`ActiveRuntimeLockConflict`) and preserved 100% of prior committed WAL rows | `uncheckpointed_wal_restore_safety_contention_busy_failure_kill_and_retry` |
| **Checkpoint Busy / Stray Connection Protection** | While a stray connection held `BEGIN DEFERRED` snapshot over uncheckpointed `<target>-wal` rows (`wal_len > 0` via hard-killed `--commit-wal-and-crash` writer), `PRAGMA wal_checkpoint(TRUNCATE)` hit `busy != 0` and aborted restore (`CheckpointBusy`), preserving all WAL rows & `integrity_check == "ok"` | `uncheckpointed_wal_restore_safety_contention_busy_failure_kill_and_retry` |
| **Pre-Flight Backup + Artifact Integrity Verification** | Pre-open SHA-256 mismatch, staged `PRAGMA integrity_check` failure, or `CorruptArtifact`/`MissingArtifact` aborted restore **before** touching target DB; existing WAL data untouched | `uncheckpointed_wal_restore_safety_contention_busy_failure_kill_and_retry` |
| **Replacement Failure & Read-Only Target Preservation** | Read-only target DB error AND injected mid-backup failure (`FailAfterFirstStep` while `remaining > 0`) both aborted cleanly via SQLite hot rollback journal and preserved 100% of prior committed WAL rows (`SELECT` + `integrity_check == "ok"`) | `uncheckpointed_wal_restore_safety_contention_busy_failure_kill_and_retry` |
| **Mid-Restore Hard-Kill Recovery & Retry Staging Cleanup** | Separate worker `--crash-mid-restore` printed `RESTORE_MID_FLIGHT remaining=... journal_exists=true` and was hard-killed (`child.kill()`); reopening `target_db` rolled back via `<target>-journal` preserving 100% of prior committed WAL rows (`integrity_check == "ok"`). Subsequent retry succeeded, verified backup rows + `routines.enabled=0`, and removed all orphaned `.restore-staging.*` artifacts **only after commit** | `uncheckpointed_wal_restore_safety_contention_busy_failure_kill_and_retry` |

---

## 2. Commands, Durability Boundaries & Artifacts

```powershell
. .\scripts\env-msvc.ps1
cargo build --release --bin sp13_worker --manifest-path .\spikes\m0\SP-13\Cargo.toml
cargo test --release --manifest-path .\spikes\m0\SP-13\Cargo.toml -- --nocapture
```

- **Durability Boundary**: Tests establish **process-crash / mid-backup failure atomicity** under Windows NTFS + SQLite `PRAGMA synchronous = FULL` + rollback journal (`<target>-journal`), which relies on OS/SQLite transactional journaling and flush calls (`sync_all` / `FlushFileBuffers`). Physical **power-loss hardware durability** additionally depends on storage controller / disk write-cache behavior (`FUA` / battery-backed cache) and is distinct from process-kill software verification.
- **Constraints**: OS reboot checks boot-epoch lock invalidation (`1 -> 2`) rather than rebooting the machine; POSIX/macOS `flock` (`libc`) and `sysctl` start-time validation remain **`Blocked`** pending Wave 4 physical MacBook execution; `ERROR_ACCESS_DENIED` inspected by code review.
- Raw summary JSON: [`raw/sp13-report.json`](raw/sp13-report.json)
- Raw test log: [`raw/sp13-tests.log`](raw/sp13-tests.log)
- Related ADR: [`ADR-013`](../../../docs/adr/ADR-013-recovery-resilience.md) (`Proposed`)
