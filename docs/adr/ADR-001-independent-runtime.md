# ADR-001: Independent Background Runtime & Process Identity (Proposed)

- **Status**: Proposed (Pending M0 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (SP-01)
- **Candidate Technology**: Rust + Tokio + Axum (localhost IPC with Bearer token; detached daemon lifecycle)

## Context
Skiff requires the background runtime to outlive UI window closure, maintain active agent/worker/terminal orchestration, prevent duplicate runtime instances, and avoid killing unrelated OS processes when PIDs are reused after crashes or reboots.

## Proposed Decision
1. Run the Skiff runtime as an independent detached OS process separate from the desktop UI process.
2. Identify live runtime instances via a composite lock record containing `(pid, os_process_start_time, runtime_instance_id [UUIDv7], ipc_addr, auth_token)` rather than PID alone.
   - On Windows, query `GetProcessTimes` (`PROCESS_QUERY_LIMITED_INFORMATION`) to obtain 100ns creation time.
   - On macOS/Linux (to be verified when non-Windows hosts are tested), use platform process start-time equivalent.
3. Expose typed local control/event endpoints over authenticated localhost IPC (Axum + Tokio in M0 PoC) with cursor-based event catch-up (`after_seq`).
4. Ensure detached launchers never pass inheritable stdout/stderr pipe handles to the daemon so UI launchers/scripts do not block waiting on daemon lifetime.

## Consequences & Limitations
- **Pros**: UI crashes or closes do not terminate running agents; multiple clients (desktop + later remote) share one authoritative runtime; PID-reuse safety verified.
- **Constraints**: Requires explicit per-instance auth token storage with strict user-only permissions; macOS/Linux process start-time verification remains to be executed on those platforms.
- **Alternatives**: Named Pipe / Unix Domain Socket transport for local IPC (can sit behind the same protocol contract later).
