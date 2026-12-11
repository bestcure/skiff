# ADR-006: Decoupled Permission Profiles & L0–L3 OS Isolation Enforcement (Proposed)

- **Status**: Proposed (Pending M0 Wave 2 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (`SP-08`, Branch `spike/m0-wave2`)
- **Candidate Mechanisms**: Anchored `canonicalize()` path containment + `open_confined_readonly_file` handle/hardlink/reparse verification + `CREATE_SUSPENDED` Win32 `KillOnCloseJob` (`L1`), dedicated AppContainer / distinct-SID ACL (`L2` unverified for real CLIs), Docker `--read-only --network none --cap-drop ALL` (`L3` primitive tested on `alpine:3.22`), host-authoritative actor-bound single-use `ApprovalRegistry`

## Context
Skiff orchestrates multiple AI CLIs whose built-in safety flags vary widely (`SP-03`) and cannot be equated with OS kernel isolation. Path aliasing (unanchored relative paths evaluated against cwd, `..`, NTFS junctions, NTFS hardlinks), post-spawn race windows before Job assignment, and subagent delegation escalation must all be blocked explicitly while preventing unisolated agents from running unattended `Autonomous` or `Custom` workloads.

## Proposed Decision
1. **Strict Profile / Enforcement Decoupling & Delegation Ceiling**: Separate user `PermissionProfile` (`ReadOnly`, `Balanced`, `Custom`, `Autonomous`) from verified `EnforcementLevel` (`L0None`..`L3ContainerVm`). Fail closed (`DenyUnattended`) on BOTH unattended `Autonomous` and unattended `Custom` whenever verified OS isolation is `< L2OsSandbox`, and enforce `requested_profile <= parent_profile` across delegated workers.
2. **Hardened `L1` Containment (`CREATE_SUSPENDED` + Handle Validation)**: Anchor all relative paths to `worktree_root`, block secret directory/filename patterns (`.env`, `.env.*`, `id_rsa`, `id_ed25519`, `credentials.json`, `.pfx`, `.key`, `.pem`, `.secret`), verify post-open handles (`FILE_FLAG_OPEN_REPARSE_POINT`, `nNumberOfLinks <= 1`, `GetFinalPathNameByHandleW`) in host file brokers, and spawn direct children via `CREATE_SUSPENDED` into `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` before resuming threads.
3. **Host-Authoritative Actor-Bound Approvals**: Issue opaque `approval_id`s stored strictly on the host bound to `(actor_id, command_sha256, target_canon_sha256, revision_sha, expires_at_ms)` with single-use burn on consumption.
4. **Honest `L2`/`L3` Requirement for Real CLIs**: Treat single-file `icacls` and synthetic `alpine:3.22` checks as primitives only; mark real-agent `claude`/`codex`/`agy` `L2`/`L3` isolation **`Not Verified`** until wrapped and empirically probed end-to-end inside AppContainer or container wrappers.

## Consequences & Limitations
- **Pros**: Eliminates relative-cwd bypasses, hardlink escapes in host file reads, post-spawn Job assignment races, client-forged approval tokens, cross-actor approval theft, and subagent privilege escalation.
- **Constraints**: Host handle checks do not prevent external unisolated CLIs from racing or calling OS APIs directly without `L2`/`L3`; COM/WMI service brokers can escape Win32 Jobs at `L1`; macOS Seatbelt profiles remain `Blocked`.
- **Alternatives**: Treating same-user NTFS ACLs or CLI `--restricted` flags as `L2` OS sandboxing (rejected: fails same-principal isolation guarantees).
