# ADR-013: Crash Recovery, Kernel-Exclusive Identity Locks & WAL-Safe Restore (`Proposed`)

- **Status**: Proposed (Pending M0 Round 4 Independent Verification and Final M0 ADR Approval)
- **Milestone**: M0 (`SP-13`, Branch `spike/m0-wave3`)
- **Candidate Mechanisms**: Kernel-backed exclusive runtime lock handle (`share_mode(0)` on Windows; `flock` on POSIX) unified across Runtime, DB Writers, and Restore; OS PID + `GetProcessTimes` diagnostics (`fail-closed` on `ERROR_ACCESS_DENIED`); SQLite `WAL + synchronous=FULL`; pre-flight SHA-256 + `integrity_check` + artifact digest verification; verified `PRAGMA wal_checkpoint(TRUNCATE)` (`busy == 0`) followed by SQLite Online Backup API (`Backup::step`) under hot rollback-journal protection; and post-commit staging cleanup.

## Context
Round 3 (`CDX-W3R3-001`) identified two structural risks in file-replacement restore:
1. Using a separate `.restore.lock` did not exclude normal Runtime / DB Writers.
2. Manually removing `<target>-wal` / `-shm` prior to `MoveFileExW` risked losing committed WAL frames if publication failed.

## Proposed Decision
1. **Unified Exclusive Ownership (`runtime.lock`) & Identity Diagnostics**: Runtime, DB Writers, and Restore MUST acquire the same exclusive OS lock (`share_mode(0)` on Windows, `flock` on POSIX). Clean lock release clears metadata while holding the exclusive handle; hard-killed holders trigger stale-PID / `GetProcessTimes` / `boot_epoch` recovery (`fail-closed` on `ERROR_ACCESS_DENIED`).
2. **Pre-Flight Staging + Verification Before Touching Target**: Read backup bytes once, validate backup SHA-256 before SQLite open, write to an exclusive unique `.restore-staging.<pid>.<ms>` path (`sync_all()`), verify `PRAGMA integrity_check == "ok"` and referenced artifact digests (`verify_artifacts`), disable restored routines (`enabled=0, requires_user_confirmation=1`), checkpoint staging WAL, and close staging cleanly in `DELETE` journal mode.
3. **Zero Pre-Deletion of Target WAL + SQLite Online Backup API**:
   - **Never manually unlink target `-wal`/`-shm`**.
   - On existing targets, acquire `PRAGMA wal_checkpoint(TRUNCATE)` and verify `busy == 0` and full frame flush (`ckpt >= log`), aborting fail-closed on `BUSY` or stray connections.
   - Switch target to `locking_mode = EXCLUSIVE; synchronous = FULL; journal_mode = DELETE` and stream pages via SQLite Online Backup API (`Backup::step`), ensuring partial-write failures or hard process kills roll back cleanly via SQLite's hot rollback journal (`<target>-journal`), leaving all prior committed WAL data intact.
   - Restore WAL mode, run `PRAGMA integrity_check`, and clean staging artifacts **only after** commit succeeds.
4. **Fail-Safe Run, Reboot & Side-Effect Reconciliation**: Interrupted runs become `interrupted` (`partial=1, interrupted=1`); external side effects transition `auto_retry_eligible = 1 -> 0` under `UnknownOutcome`; reboot epoch transitions assume zero live OS processes.

## Consequences & Limitations
- **Pros**: Proven end-to-end in Release (`3/3` suites, `0` warnings) including 6-way contention, `--ui-client` survival, `--crash-mid-tx` hard-kill, active-writer conflict rejection, `CheckpointBusy` rejection, artifact corruption pre-abort, read-only & mid-backup failure preservation, `--crash-mid-restore` hard-kill rollback preservation, and post-retry staging cleanup.
- **Boundary**: Distinguishes **OS/SQLite transactional crash recovery** (process kill + `synchronous=FULL` + rollback journal) from **hardware power-loss durability** (which depends on physical storage/disk write-cache `FUA` behavior).
- **Constraints**: POSIX `flock` + `sysctl`/reboot recovery remain `Blocked` until Wave 4 physical MacBook execution; `ERROR_ACCESS_DENIED` branch inspected rather than triggered against an elevated OS PID.
