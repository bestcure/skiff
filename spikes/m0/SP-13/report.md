# SP-13: Recovery & Resilience (Windows Multi-Process + SQLite WAL Baseline)

- **Spike ID**: `SP-13`
- **Verdict**: **Validated with Constraints** (Multi-process UI close survival, PID+`GetProcessTimes` stale/recycled lock defense, WAL rollback & `Interrupted` partial streaming, `UnknownOutcome` external side-effect safety, artifact SHA-256 tamper/missing detection, pre-open backup SHA check + disabled routines on restore, cursor expiry `SnapshotRequired`, missed routine status, and OS reboot epoch simulation verified in Release; POSIX/macOS lock & reboot verification remains **`Blocked`** pending Wave 4)
- **Environment**: Windows 11 (`x86_64`), Rust `1.100.1` (`--release`), `rusqlite 0.34.0` (`bundled` SQLite WAL + `backup`), `sha2 0.10.9`, `windows-sys 0.59.0` (`OpenProcess`, `GetProcessTimes`, `GetExitCodeProcess`)

---

## 1. Empirically Verified Resilience Matrix

| Scenario | Verification Result | Raw Evidence |
|---|---|---|
| **Desktop UI Close -> Runtime Survival & Client Reconnect** | Real child worker (`sp13_worker.exe`) stayed alive after UI client #1 exited, kept incrementing SQLite WAL heartbeat, and UI client #2 reconnected observing higher counter | `ui_close_runtime_survival_hard_kill_and_pid_reuse_lock_defense` |
| **Runtime Hard-Kill + `GetProcessTimes` PID-Reuse Defense** | Active lock rejected challenger (`ActiveConflict`); `child.kill()` recovered stale lock; live unrelated OS process (`cmd.exe`) with mismatched `create_time_100ns` rejected as recycled PID (`RecoveredStale`, no false active conflict) | `ui_close_runtime_survival_hard_kill_and_pid_reuse_lock_defense` |
| **SQLite WAL Crash, `Interrupted` Run & Partial Stream** | Dropped uncommitted transaction rolled back `p2-uncommitted` cleanly; running tasks reconciled to `interrupted` (never silently `completed`); checkpointed partial chunks flagged `partial=1, interrupted=1` | `wal_partial_stream_unknown_external_side_effect_backup_cursor_and_reboot` |
| **Command Deduplication & `UnknownOutcome` External Effects** | Crashed `in_flight` external side-effect command reconciled to `UnknownOutcome` with `auto_retry_eligible = 0` (`side_effect_count` stayed `1`, never auto-retried) | `wal_partial_stream_unknown_external_side_effect_backup_cursor_and_reboot` |
| **Artifact Consistency + Consistent SQLite Backup / Restore** | Valid (`art-ok`), mutated (`CorruptArtifact`), and deleted (`MissingArtifact`) artifacts classified accurately; corrupt backup fails SHA-256 pre-open; valid restore disables routines (`enabled = 0, requires_user_confirmation = 1`) | `wal_partial_stream_unknown_external_side_effect_backup_cursor_and_reboot` |
| **Event Cursor Expiration -> `SnapshotRequired` Fallback** | Requesting `cursor=10` behind `retained_floor_seq=41` triggers `SnapshotRequired { retained_floor_seq: 41, watermark_seq: 50 }`; valid `cursor=48` replays exact delta (`2` events) | `wal_partial_stream_unknown_external_side_effect_backup_cursor_and_reboot` |
| **Missed Routine Visibility + OS Reboot Taxonomy** | Boot epoch advance (`1 -> 2`) invalidates old locks without assuming live OS processes survive reboot; past routines marked `Missed` (`0` blind catch-up runs); distinct actions emitted for `CliResume` (`Supported` only), `ContextReconstruction` (`Unsupported`), and `UiStateRestore` | `wal_partial_stream_unknown_external_side_effect_backup_cursor_and_reboot` |

---

## 2. Commands & Constraints

```powershell
. .\scripts\env-msvc.ps1
cargo test --release --manifest-path .\spikes\m0\SP-13\Cargo.toml -- --nocapture
```

- **Constraints**: OS reboot simulation uses boot epoch invalidation plus live PID testing rather than triggering a physical host restart inside CI; macOS/POSIX file locking (`flock`) and process creation timestamp checks (`proc_pidinfo`/`sysctl`) remain **`Blocked`** pending Wave 4.
- Raw summary JSON: [`raw/sp13-report.json`](raw/sp13-report.json)
- Raw test log: [`raw/sp13-tests.log`](raw/sp13-tests.log)
- Related ADR: [`ADR-013`](../../../docs/adr/ADR-013-recovery-resilience.md) (`Proposed`)
