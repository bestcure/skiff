# ADR-006: Decoupled Permission Profiles & L0–L3 OS Isolation Enforcement (Proposed)

- **Status**: Proposed (Pending M0 Wave 2 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (`SP-08`, Branch `spike/m0-wave2`)
- **Candidate Mechanisms**: `std::fs::canonicalize` path/junction containment + Win32 `KillOnCloseJob` (`L1`), Windows Restricted Token/ACL boundaries (`L2`), Docker `--read-only --network none --cap-drop ALL` (`L3`), single-use hash-bound approval registry

## Context
Skiff orchestrates multiple AI CLIs whose built-in safety flags vary widely (`SP-03`) and cannot be equated with OS kernel isolation. Furthermore, Windows path aliasing (`..`, NTFS junctions) and detached child subshells can escape naive directory checks or leave orphaned background processes.

## Proposed Decision
1. **Strict Profile / Enforcement Decoupling**: Never conflate user `PermissionProfile` (`ReadOnly`, `Balanced`, `Autonomous`, `Custom`) with verified `EnforcementLevel` (`L0None`..`L3ContainerVm`). Unattended `Autonomous` execution fails closed (`DenyUnattended`) whenever verified enforcement is below `L2OsSandbox`.
2. **Mandatory `L1` Containment**: Enforce `canonicalize()` prefix + secret-path checks on every host-mediated file/path operation, and wrap every agent/worker subprocess in a Win32 `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` Job Object (and POSIX process group / cgroup on macOS/Linux) so cancellation kills all descendants with zero orphans.
3. **Exact Single-Use Approvals**: Bind every sensitive approval record to `(approval_id, command_sha256, target_canon_sha256, revision_sha, expires_at_ms)` and burn `approval_id` atomically on first consumption.
4. **Verified `L2`/`L3` Wrapper**: Use Docker (`--read-only --network none --cap-drop ALL --security-opt no-new-privileges`) when L3 isolation is active, or dedicated Windows sandbox ACL/token enforcement for L2; never spoof L2/L3 when Docker/OS isolation is unavailable.

## Consequences & Limitations
- **Pros**: Eliminates NTFS junction escapes, orphan grandchildren, and approval replay/tampering; proven offline L2 ACL deny + L3 Docker enforcement on Windows.
- **Constraints**: Native Windows AppContainer / low-integrity token ergonomics remain to be verified for Docker-less hosts; macOS Seatbelt / sandbox-exec profiles remain untested (`Blocked`).
- **Alternatives**: Relying on CLI-native `--restricted` / `--sandbox` flags alone (rejected: failed empirical L2/L3 isolation requirements).
