# ADR-013: Crash Recovery, Kernel-Exclusive Identity Locks & Atomic Restore (`Proposed`)

- **Status**: Proposed (Pending M0 Wave 3 Codex Review, Claude Code Independent Verification, and Final M0 ADR Approval)
- **Milestone**: M0 (`SP-13`, Branch `spike/m0-wave3`)
- **Candidate Mechanisms**: Kernel-backed exclusive runtime lock handle (`share_mode(0)` on Windows; `flock` candidate on POSIX) paired with OS PID + `GetProcessTimes` diagnostics (fail-closed on `ERROR_ACCESS_DENIED`), SQLite `WAL + synchronous=FULL`, single-read SHA-verified unique staging + atomic `MoveFileExW` replacement, cursor-window `SnapshotRequired` fallback, and non-retryable `UnknownOutcome` external side-effect reconciliation

## Context
Non-exclusive lockfiles race concurrently, deleting an existing target DB before `rename` risks total database loss on crash/rename failure, and `fs::copy` after `fs::read` creates a restore TOCTOU gap.

## Proposed Decision
1. **OS Kernel Exclusive Lock + Fail-Closed Identity Diagnostics**: Hold an exclusive kernel file lock (`share_mode(0)` on Windows) for the runtime's full lifetime (`1` winner / `5` rejected). Write `{ pid, create_time_100ns, host_id, boot_epoch }` over the held handle; reject recycled PIDs via `GetProcessTimes` and fail closed on indeterminate `OpenProcess` access errors.
2. **Single-Read Locked Staging + Atomic OS Replacement (`MoveFileExW`)**: Acquire an exclusive `.restore.lock`, read backup bytes once into memory, validate SHA-256 before SQLite ever opens the buffer, stage into a unique PID+timestamp file, force `routines.enabled = 0, requires_user_confirmation = 1`, checkpoint WAL, clean exact `<staging>-wal`/`-shm` sidecars, and atomically publish over existing or new targets via `MoveFileExW(MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)` without ever deleting the live DB first.
3. **Fail-Safe Run & Side-Effect Reconciliation**: After worker `--crash-mid-tx` (`BEGIN IMMEDIATE`) hard-kill or crash, uncommitted writes discard cleanly, `running` runs become **`interrupted`** (`partial=1, interrupted=1`), and crashed external side effects transition `auto_retry_eligible = 1 -> 0` under **`UnknownOutcome`**.
4. **Explicit Reboot Recovery Taxonomy**: Assume zero live OS processes across boot epoch transitions; distinguish **`UiStateRestore`**, **`ContextReconstruction`**, and **`CliResume`** (`Supported` only).

## Consequences & Limitations
- **Pros**: Verified end-to-end in Release (`2/2` multi-process integration suites, `0` warnings) covering 6-way simultaneous lock contention, separate UI process exit, live `--crash-mid-tx` hard-kill, atomic `MoveFileExW` over existing DBs + failure preservation, cursor fallback, and tamper detection.
- **Constraints**: POSIX/macOS `flock` + `sysctl` timestamp checks and physical MacBook reboot recovery stay `Blocked` until Wave 4 (`SP-14`); `ERROR_ACCESS_DENIED` branch inspected rather than triggered against an elevated OS process.
