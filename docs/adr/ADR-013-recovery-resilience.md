# ADR-013: Crash Recovery, Kernel-Exclusive Identity Locks & WAL-Safe Restore (`Proposed`)

- **Status**: Proposed (Pending M0 Round 5 Independent Verification and Final M0 ADR Approval)
- **Milestone**: M0 (`SP-13`, Branch `spike/m0-wave3`)
- **Candidate Mechanisms**: Kernel-backed exclusive runtime lock handle (`share_mode(0)` on Windows; `flock` on Unix w/ `std::io::Error::last_os_error()`) unified across Runtime, DB Writers, and Restore; OS PID + `GetProcessTimes` diagnostics (`fail-closed` on `ERROR_ACCESS_DENIED`); SQLite `WAL + synchronous=FULL`; pre-flight SHA-256 + `integrity_check` + traversal-safe artifact verification; verified `PRAGMA wal_checkpoint(TRUNCATE)` (`busy == 0`) followed by SQLite Online Backup API (`Backup::step`) under hot rollback-journal protection (`0xd9d505f920a163d7`); orphan WAL guard on absent targets; and post-commit staging cleanup.

## Context
Unchecked file-replacement restores risk corrupting committed uncheckpointed WAL state (`CDX-W3R3-001`), small synthetic DBs fit in SQLite's page cache without proving real hot rollback-journal spill (`CLD-W3R4-001`), and `libc::__errno_location()` breaks macOS Unix builds (`CLD-W3R4-002`).

## Proposed Decision
1. **Unified Exclusive Ownership (`runtime.lock`) & Cross-Platform Separation**: Runtime, DB Writers, and Restore MUST acquire the same exclusive OS lock (`share_mode(0)` on Windows, `flock` on Unix). Clean release clears metadata while holding the handle; hard-killed holders trigger PID+`GetProcessTimes`/`boot_epoch` recovery (`fail-closed` on `ERROR_ACCESS_DENIED`). Non-Windows `kill(pid, 0)` checks use `std::io::Error::last_os_error()` rather than OS-specific libc internals, keeping Windows & macOS paths separate until physical macOS verification runs.
2. **Pre-Flight Verification & Traversal-Safe Artifact Checks Before Touching Target**: Verify backup SHA-256 pre-open, `PRAGMA integrity_check == "ok"` on exclusive `.restore-staging.<pid>.<ms>`, traversal-safe (`InvalidArtifactPath` for `..`/absolute paths) `MissingArtifact`/`CorruptArtifact` checks, routine disablement (`enabled=0, requires_user_confirmation=1`), staging checkpoint, and `DELETE` close.
3. **Zero Pre-Deletion of Target WAL + Hot-Journal SQLite Online Backup API**:
   - **Never manually unlink target `-wal`/`-shm`**. Reject absent targets if an orphan `<target>-wal` is present.
   - Flush target WAL via checked `PRAGMA wal_checkpoint(TRUNCATE)` (aborting fail-closed on `busy != 0` or incomplete checkpoint), switch to `locking_mode=EXCLUSIVE; synchronous=FULL; journal_mode=DELETE`, and stream via `Backup::step` so mid-flight errors or hard kills recover deterministically via SQLite's hot rollback journal (`d9d505f920a163d7`).
   - Restore WAL mode, run `PRAGMA integrity_check`, and sweep staging artifacts **only after** commit succeeds.
4. **Fail-Safe Run, Reboot & Side-Effect Reconciliation**: Interrupted runs become `interrupted` (`partial=1, interrupted=1`); external side effects transition `auto_retry_eligible = 1 -> 0` under `UnknownOutcome`; reboot epoch transitions assume zero live OS processes.

## Consequences & Limitations
- **Pros**: Empirically proved in Windows Release (`3/3` suites, `0` warnings, `0` leftover temp folders) including 3,500-page hot-journal spill (`d9d505f920a163d7`) + verified on-disk target mutation before both injected failure and `--crash-mid-restore` hard kill, recovering 100% of original main + WAL rows and cleanly completing on retry.
- **Boundary**: Distinguishes **OS/SQLite transactional crash recovery** (process kill + `synchronous=FULL` + rollback journal) from **hardware power-loss durability** (physical storage controller / disk write-cache `FUA`).
- **Constraints**: POSIX `flock` + macOS `sysctl` process start-time verification and physical reboot remain `Blocked` until executed on physical MacBook hardware (`Wave 4`); `ERROR_ACCESS_DENIED` branch remains inspected by code review.
