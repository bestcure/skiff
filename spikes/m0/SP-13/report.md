# SP-13: Recovery & Resilience (Windows Multi-Process + SQLite WAL Baseline)

- **Spike ID**: `SP-13`
- **Verdict**: **Validated with Constraints** (Kernel-exclusive `share_mode(0)` 6-way contention, separate UI process exit survival, `GetProcessTimes` PID-reuse defense, `BEGIN IMMEDIATE` mid-transaction worker hard-kill recovery, single-read SHA-verified atomic `MoveFileExW` replacement of existing DBs, `UnknownOutcome` `1->0` retry disablement, artifact SHA-256 tamper/missing checks, cursor expiry `SnapshotRequired`, missed routines, and reboot epoch simulation verified in Release; POSIX/macOS `flock`/reboot verification remains **`Blocked`** pending Wave 4)
- **Environment**: Windows 11 (`x86_64`), Rust `1.100.1` (`--release`), `rusqlite 0.34.0` (`bundled` SQLite WAL + `backup`), `sha2 0.10.9`, `windows-sys 0.59.0` (`OpenProcess`, `GetProcessTimes`, `GetExitCodeProcess`, `MoveFileExW`), Win32 `share_mode(0)` exclusive file handle lock

---

## 1. Empirically Verified Resilience Matrix

| Scenario | Verification Result | Raw Evidence |
|---|---|---|
| **Kernel-Exclusive Lock & 6-Way Race (`CDX-W3-006`)** | `6` concurrent `sp13_worker.exe` launches racing on `runtime.lock` (`share_mode(0)`): strictly **`1` acquired lock**, all **`5` contenders exited `LOCK_CONFLICT` (`3`)** | `multi_process_ui_close_exclusive_lock_contention_and_pid_reuse_defense` |
| **Separate UI Process Close -> Runtime Survival (`CDX-W3-008`)** | Separate OS child `--ui-client` read heartbeat and exited cleanly while `sp13_worker.exe` stayed alive (`try_wait() == None`) and incremented ticks cleanly | `multi_process_ui_close_exclusive_lock_contention_and_pid_reuse_defense` |
| **Hard-Kill + `GetProcessTimes` PID-Reuse Defense** | Hard-killing worker released `share_mode(0)` kernel handle for clean stale recovery; unrelated live process with mismatched `create_time_100ns` rejected as recycled PID. *(Note: `ERROR_ACCESS_DENIED` fail-closed branch in `query_process_state` is code-verified rather than triggered against an elevated victim process)* | `multi_process_ui_close_exclusive_lock_contention_and_pid_reuse_defense` |
| **Real Mid-TX (`BEGIN IMMEDIATE`) Hard-Kill Recovery & `Interrupted` Stream (`CDX-W3-008`)** | Separate OS child `--crash-mid-tx` opened `BEGIN IMMEDIATE`, staged `p2-uncommitted`, was **hard-killed (`child.kill()`)**; fresh verifier connection proved uncommitted TX was discarded/rolled back, reconciled `run-1` to `interrupted`, and flagged `partial=1, interrupted=1` | `real_crash_mid_tx_wal_rollback_single_read_restore_and_reboot` |
| **External Side Effect `UnknownOutcome` Transition (`1 -> 0`)** | Seeded `in_flight` external command with `auto_retry_eligible = 1`; reconciliation reset `status = 'UnknownOutcome'` and `auto_retry_eligible = 0` (`side_effect_count` stayed `1`) | `real_crash_mid_tx_wal_rollback_single_read_restore_and_reboot` |
| **Single-Read Exclusive Staging + Atomic `MoveFileExW` Restore (`CDX-W3R2-002`) & Artifacts** | Restore holds `<target>.restore.lock`, reads `backup.sqlite` **once** into memory, validates SHA-256 pre-open (failing over an existing sentinel DB preserves existing DB untouched), writes to unique `<target>.staging.<pid>.<ms>`, disables routines (`enabled = 0, requires_user_confirmation = 1`), checkpoints WAL, and replaces existing `target_db` atomically via `MoveFileExW` without deleting `target_db` beforehand | `real_crash_mid_tx_wal_rollback_single_read_restore_and_reboot` |
| **Cursor Expiry, Missed Routine & Reboot Simulation** | Stale cursor `10` behind floor `41` returned `SnapshotRequired`; boot epoch advance (`1 -> 2`) invalidated old lock without assuming live processes survive reboot; past routine marked `Missed`; distinct `CliResume` (`Supported`), `ContextReconstruction` (`Unsupported`), `UiStateRestore` emitted | `real_crash_mid_tx_wal_rollback_single_read_restore_and_reboot` |

---

## 2. Commands & Constraints

```powershell
. .\scripts\env-msvc.ps1
cargo test --release --manifest-path .\spikes\m0\SP-13\Cargo.toml -- --nocapture
```

- **Constraints**: OS reboot simulation exercises boot epoch change (`1 -> 2`) rather than triggering a physical host restart inside automated tests; POSIX/macOS `flock` + `sysctl`/`proc_pidinfo` process start-time checks remain **`Blocked`** pending Wave 4; `ERROR_ACCESS_DENIED` fail-closed path verified by inspection.
- Raw summary JSON: [`raw/sp13-report.json`](raw/sp13-report.json)
- Raw test log: [`raw/sp13-tests.log`](raw/sp13-tests.log)
- Related ADR: [`ADR-013`](../../../docs/adr/ADR-013-recovery-resilience.md) (`Proposed`)
