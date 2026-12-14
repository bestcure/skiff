# ADR-013: Crash Recovery, Kernel-Exclusive Identity Locks & Single-Read Restore (`Proposed`)

- **Status**: Proposed (Pending M0 Wave 3 Codex Review, Claude Code Independent Verification, and Final M0 ADR Approval)
- **Milestone**: M0 (`SP-13`, Branch `spike/m0-wave3`)
- **Candidate Mechanisms**: Kernel-backed exclusive runtime lock handle (`share_mode(0)` on Windows; `flock` candidate on POSIX) paired with OS PID + `GetProcessTimes` diagnostics (fail-closed on `ERROR_ACCESS_DENIED`), SQLite `WAL + synchronous=FULL`, single-read SHA-verified staging restore, cursor-window `SnapshotRequired` fallback, and non-retryable `UnknownOutcome` external side-effect reconciliation

## Context
Non-exclusive read-check-write lockfiles race when two runtimes start concurrently, `fs::copy` after a separate `fs::read` hash check leaves a backup restore TOCTOU window, and indeterminate `OpenProcess` access errors must fail closed rather than misclassifying privileged processes as dead.

## Proposed Decision
1. **OS Kernel Exclusive Lock + Fail-Closed Identity Diagnostics**: Hold an exclusive kernel file lock (`share_mode(0)` on Windows) for the runtime's full lifetime so concurrent acquirers fail immediately (`1` winner / `5` rejected). Write `{ pid, create_time_100ns, host_id, boot_epoch }` over the held handle; reject recycled PIDs via `GetProcessTimes` and fail closed on `ERROR_ACCESS_DENIED`.
2. **Single-Read Staging Restore**: Read backup bytes once into memory (or stream once into an exclusive staging file), validate SHA-256 before SQLite ever opens the buffer, force `routines.enabled = 0, requires_user_confirmation = 1` on staging, truncate staging WAL, and publish atomically.
3. **Fail-Safe Run & Side-Effect Reconciliation**: After worker hard-kill or crash, WAL rolls back uncommitted chunks, `running` runs become **`interrupted`** (`partial=1, interrupted=1`), and crashed external side effects transition `auto_retry_eligible = 1 -> 0` under **`UnknownOutcome`**.
4. **Explicit Reboot Recovery Taxonomy**: Assume zero live OS processes across boot epoch transitions; distinguish **`UiStateRestore`**, **`ContextReconstruction`**, and **`CliResume`** (`Supported` only).

## Consequences & Limitations
- **Pros**: Verified end-to-end in Release (`2/2` multi-process integration suites, `0` warnings) covering 6-way simultaneous lock contention, separate UI process exit, live worker `--crash-mid-tx` hard-kill WAL rollback, single-read restore, cursor fallback, and tamper detection.
- **Constraints**: POSIX/macOS `flock` + `sysctl` timestamp checks and physical MacBook reboot recovery stay `Blocked` until Wave 4 (`SP-14`).
