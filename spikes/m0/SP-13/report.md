# SP-13: Recovery & Resilience (Windows Multi-Process + SQLite WAL Baseline)

- **Spike ID**: `SP-13`
- **Round 6 Closure Scope (`CDX-W3R5-001`, `CDX-W3R5-002`, `CDX-W3R5-003`)**:
  1. Complete `validate_artifact_rel_path` + reparse-point/symlink component traversal guard in `verify_artifacts` rejecting empty, `\0`, `:`, `/` or `\`, Windows root-relative (`\outside.txt`), POSIX absolute (`/outside.txt`), drive-relative (`C:outside.txt`), drive-absolute (`C:\outside.txt`), UNC (`\\server\share\outside.txt`), `../outside.txt`, `sub/../../outside.txt`, NTFS ADS (`ok.bin:hidden`), and Windows directory junctions (`InvalidArtifactPath`) while preserving valid relative & nested paths (`ok.bin`, `nested/ok.bin` -> `Valid`).
  2. Empirical 3-state SHA-256 + hot-journal proof in `uncheckpointed_wal_restore_safety_contention_busy_failure_kill_and_retry`:
     - **State 1 (`pre_backup_sha`)**: Checkpointed `DELETE`-mode DB SHA right before SQLite `Backup::step`.
     - **State 2 (`post_kill_pre_recovery_sha == mid_flight_sha != pre_backup_sha`)**: Verified immediately after `killer.kill()` / `killer.wait()` **and before opening any SQLite connection**, alongside persisted `-journal` header magic (`d9d505f920a163d7`).
     - **State 3 (`post_recovery_sha == pre_backup_sha != post_kill_pre_recovery_sha`)**: Direct SQLite recovery in `DELETE` mode verifying `-journal` deletion, `PRAGMA integrity_check == "ok"`, 3,500 main + 40 WAL + `wal_before_kill` rows (`0` backup leaks), and byte-exact SHA equality with State 1.
  3. Direct in-repo regression `absent_target_orphan_wal_rejected_without_touching_wal` verifying `OrphanTargetWalDetected`, absent target preservation, untouched `-wal` bytes, and `0` `.restore-staging.*` leftovers; `raw_os_error() == Some(32)` and `cmd.exe` / `mklink /J` calls properly `#[cfg(windows)]`-gated.
- **Verdict (Pending Round 6 Independent Verification)**: Windows Release suite (`5/5` tests, `0` warnings, `0` temp leaks) verified; POSIX/macOS `flock` + `sysctl`/reboot recovery remain **`Blocked`** until executed on physical MacBook hardware.
- **Environment**: Windows 11 (`x86_64`), Rust `1.100.1` (`--release`), `rusqlite 0.34.0` (`bundled` SQLite WAL + `backup`), `sha2 0.10.9`, `windows-sys 0.59.0` (`libc 0.2` target-gated on Unix).

---

## 1. Empirically Verified Resilience & Restore Safety Matrix

| Scenario | Verification Result | Raw Evidence |
|---|---|---|
| **Kernel-Exclusive Lock & 6-Way Race (`CDX-W3-006`)** | `6` concurrent `sp13_worker.exe` launches racing on `runtime.lock` (`share_mode(0)`): strictly **`1` acquired lock**, **`5` exited `LOCK_CONFLICT` (`3`)** | `multi_process_ui_close_exclusive_lock_contention_and_pid_reuse_defense` |
| **Separate UI Process Close -> Runtime Survival (`CDX-W3-008`)** | Separate `--ui-client` read heartbeat & exited while `sp13_worker.exe` stayed alive & incremented ticks | `multi_process_ui_close_exclusive_lock_contention_and_pid_reuse_defense` |
| **Hard-Kill + `GetProcessTimes` PID-Reuse Defense** | Hard-killed worker recovered cleanly; live process with mismatched `create_time_100ns` rejected as recycled PID | `multi_process_ui_close_exclusive_lock_contention_and_pid_reuse_defense` |
| **Real Mid-TX (`BEGIN IMMEDIATE`) Hard-Kill & `UnknownOutcome`** | Hard-killed `--crash-mid-tx` worker uncommitted TX rolled back; `run-1` became `interrupted`; external command reset `auto_retry_eligible = 1 -> 0` under `UnknownOutcome`; missed routine flagged `Missed` | `real_crash_mid_tx_wal_rollback_single_read_restore_and_reboot` |
| **Unified `runtime.lock` & Checkpoint Busy Protection** | Active `sp13_worker` caused `ActiveRuntimeLockConflict`; stray `BEGIN DEFERRED` reader caused `CheckpointBusy`, preserving all 3,500 main + 40 WAL rows | `uncheckpointed_wal_restore_safety_contention_busy_failure_kill_and_retry` |
| **Pre-Flight SHA-256, Staging `integrity_check`, Missing/Corrupt/Traversal/ADS/Junction Paths (`CDX-W3R5-001`)** | Missing/corrupt artifacts, non-SQLite backup w/ valid SHA-256, `\outside.txt`, `/outside.txt`, `C:\outside.txt`, `C:outside.txt`, `\\server\share\outside.txt`, `../outside.txt`, `sub/../../outside.txt`, `ok.bin:hidden`, and Windows junction (`junc_out/secret.bin`) all returned `InvalidArtifactPath` while valid paths passed | `artifact_path_escape_and_reparse_point_guards` |
| **Absent Target + Orphan `-wal` Guard (`CDX-W3R5-003`)** | Absent `absent_target.sqlite` paired with pre-existing `-wal` rejected (`OrphanTargetWalDetected`) with target uncreated, `-wal` bytes untouched, and `0` staging leftovers | `absent_target_orphan_wal_rejected_without_touching_wal` |
| **3-State Byte-Exact Mid-Restore Hard-Kill Rollback (`CDX-W3R5-002`)** | Proved State 1 (`pre_backup_sha`) != State 2 (`post_kill_pre_recovery_sha == mid_flight_sha`) with `-journal` magic `d9d505f920a163d7` on disk before opening SQLite, then State 3 (`post_recovery_sha == pre_backup_sha`), `integrity_check == "ok"`, 3,500 main + 40 WAL + `wal_before_kill` rows, plus clean retry & `0` `.restore-staging.*` leftovers | `uncheckpointed_wal_restore_safety_contention_busy_failure_kill_and_retry` |

---

## 2. Commands, Durability Boundaries & Artifacts

```powershell
. .\scripts\env-msvc.ps1
cargo build --release --bin sp13_worker --manifest-path .\spikes\m0\SP-13\Cargo.toml
cargo test --release --manifest-path .\spikes\m0\SP-13\Cargo.toml -- --nocapture
```

- **Durability Boundary**: Tests empirically prove **process-crash / mid-backup hot-journal atomicity** under Windows NTFS + SQLite `PRAGMA synchronous = FULL` + `<target>-journal`. Physical **power-loss hardware durability** additionally depends on storage controller / disk write-cache (`FUA`) behavior outside process-kill scope.
- **Platform Separation**: Windows `share_mode(0)`, `GetProcessTimes`, `FILE_ATTRIBUTE_REPARSE_POINT` vs Unix `flock` + `std::io::Error::last_os_error()` + `is_symlink()` are cleanly separated via `#[cfg]`; POSIX/macOS execution remains **`Blocked`** until run on real MacBook hardware.
- Raw summary JSON: [`raw/sp13-report.json`](raw/sp13-report.json)
- Raw test log: [`raw/sp13-tests.log`](raw/sp13-tests.log)
- Related ADR: [`ADR-013`](../../../docs/adr/ADR-013-recovery-resilience.md) (`Proposed`)
