# ADR-001: Independent Background Runtime & Process Identity (Proposed)

- **Status**: Proposed (Pending M0 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (SP-01, Round 1 Rework)
- **Candidate Technology**: Rust + Tokio + Axum (localhost IPC with Bearer token; detached daemon lifecycle; OS exclusive file lock + user-only ACL)

## Context
Skiff requires the background runtime to outlive UI window closure, guarantee exclusive single-instance ownership without TOCTOU races, fail closed on indeterminate lock state, protect local auth tokens with user-only permissions, and deliver strictly monotonic events with explicit truncation semantics.

## Proposed Decision
1. Run the Skiff runtime as an independent detached OS process separate from the desktop UI process.
2. Acquire a **lifetime-held exclusive OS file lock** (`LockFileEx` on Windows; `flock` on POSIX) *before* inspecting or publishing lock metadata, failing closed (`exit != 0`, no lock deletion) if lock inspection encounters parse/OS errors.
3. Identify live runtime instances via `(pid, os_process_start_time, runtime_instance_id [UUIDv7], ipc_addr, auth_token)` (`GetProcessTimes` on Windows) and enforce a **protected user-only DACL** (`D:P(A;;FA;;;<USER_SID>)`) on token-bearing lockfiles before publishing via atomic rename.
4. Track event sequence numbers using an independent monotonic `next_seq` counter decoupled from ring-buffer length, returning `{ events, earliest_retained_seq, latest_seq, truncated, has_more }` so evicted cursors receive explicit truncation signals.

## Consequences & Limitations
- **Pros**: Eliminates check-then-publish lock races, prevents PID-reuse false kills, protects local auth tokens via OS DACL, and guarantees monotonic event cursors across buffer eviction.
- **Constraints**: macOS/Linux equivalents (`flock`, process creation time, `0600` file permissions) remain unverified on those platforms; Named Pipes / UDS remain optional local IPC transports in M1+.
- **Alternatives**: Named Mutex (`CreateMutexW`) on Windows for lock exclusivity instead of `LockFileEx`.
