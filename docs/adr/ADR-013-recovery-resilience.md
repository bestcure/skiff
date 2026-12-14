# ADR-013: Crash Recovery, Process Identity Locks & Safe Reconciliation (`Proposed`)

- **Status**: Proposed (Pending M0 Wave 3 Codex Review, Claude Code Independent Verification, and Final M0 ADR Approval)
- **Milestone**: M0 (`SP-13`, Branch `spike/m0-wave3`)
- **Candidate Mechanisms**: Independent runtime daemon over SQLite `WAL + synchronous=FULL`, OS PID + creation timestamp lock identity (`GetProcessTimes` on Windows; `sysctl`/`proc_pidinfo` candidate on macOS), pre-open SHA-256 backup verification, cursor-window `SnapshotRequired` fallback, and strict non-retry policy for `UnknownOutcome` external side effects

## Context
Desktop UI crashes, terminal disconnects, runtime hard-kills, network cursor lag, and OS reboots must never lose user state, silently duplicate external side effects (`git push`, remote writes), pretend a crashed streaming run finished successfully, or blind-run overdue scheduled routines after restore or reboot.

## Proposed Decision
1. **Process Identity Beyond Raw PID**: Lockfiles record `{ pid, create_time_100ns, host_id, boot_epoch }`. Startup recovery queries `GetProcessTimes` / `GetExitCodeProcess` (Win32) and treats boot epoch changes or mismatched creation timestamps as stale locks — preventing recycled OS PIDs from blocking startup.
2. **Fail-Safe Run & Side-Effect Reconciliation**: On recovery, uncommitted streaming deltas roll back via SQLite WAL; previously `running` runs transition to **`interrupted`** (never `completed`) while preserving checkpointed `partial` parts; crashed `in_flight` commands flagged `external_side_effect=true` transition to **`UnknownOutcome`** with `auto_retry_eligible=0` so manual operator decision is required.
3. **Explicit Recovery Taxonomy After Reboot**: Never assume child OS processes survive reboot. Reconcile separately into **`UiStateRestore`**, **`ContextReconstruction`** (default when CLI resume capability is not `Supported`), and **`CliResume`** (only when `SP-03` capability matrix verifies `Supported` for that CLI/version).
4. **Backup Integrity & Safe Restore**: Verify backup SHA-256 before opening restored SQLite files, exclude host credentials, disable routines (`enabled=0`, `requires_user_confirmation=1`) on restore, and mark overdue routines **`Missed`** rather than firing blind catch-up runs.

## Consequences & Limitations
- **Pros**: Verified end-to-end (`2/2` Release integration suites, `0` warnings) covering real worker process spawn/kill, recycled PID defense, SQLite WAL rollback, pre-open backup verification, cursor compaction fallback, and artifact tamper detection.
- **Constraints**: POSIX/macOS `flock` + `sysctl` process start-time verification and physical MacBook sleep/reboot recovery remain `Blocked` until Wave 4 (`SP-14`).
