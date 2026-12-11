# ADR-001: Independent Background Runtime & Process Identity (Proposed)

- **Status**: Proposed (Pending M0 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (SP-01, Round 3 Rework)
- **Candidate Technology**: Rust + Tokio + Axum (localhost IPC with Bearer token; detached daemon lifecycle; OS exclusive file lock + `CREATE_NEW` user-only ACL)

## Context
Skiff requires the background runtime to outlive UI window closure without holding caller stdout/stderr pipes open, guarantee exclusive single-instance ownership without TOCTOU races, fail closed on indeterminate lock state, protect local auth tokens exclusively from creation time onward (and redact them from diagnostics), and deliver strictly monotonic events with explicit truncation semantics.

## Proposed Decision
1. Run the Skiff runtime as an independent detached OS process separate from the desktop UI process, clearing `HANDLE_FLAG_INHERIT` on inherited launcher stdio handles on Windows before spawning the daemon so piped callers observe clean EOF upon launcher exit.
2. Acquire a **lifetime-held exclusive OS file lock** (`LockFileEx` on Windows; real `flock` planned on POSIX) *before* inspecting or publishing lock metadata, failing closed (`exit != 0`, no lock deletion) if lock inspection encounters parse or OS errors (with documented manual operator recovery).
3. Identify live runtime instances via `(pid, os_process_start_time, runtime_instance_id [UUIDv7], ipc_addr, auth_token)` (`GetProcessTimes` on Windows) and create unpredictable `<lock>.tmp.<pid>.<uuid>` temp lockfiles using **`CREATE_NEW`** already protected with a user-only DACL (`CreateFileW` + `SECURITY_ATTRIBUTES` `D:P(A;;FA;;;<USER_SID>)` on Windows; `O_CREAT | O_EXCL` `0600` planned on POSIX) before writing secret bytes, cleaning up on error, and redacting `auth_token` in `Debug` representations.
4. Track event sequence numbers using an independent monotonic `next_seq` counter decoupled from ring-buffer length, returning `{ events, earliest_retained_seq, latest_seq, truncated, has_more }` so evicted cursors receive explicit truncation signals.

## Consequences & Limitations
- **Pros**: Eliminates check-then-publish lock races, rejects pre-existing temp files so `CREATE_NEW` ACLs protect every written token byte, avoids launcher pipe hangs under piped stdio, prevents PID-reuse false kills, redacts tokens in error diagnostics, and guarantees monotonic event cursors across buffer eviction.
- **Constraints**: Non-Windows helpers in SP-01 (`#[cfg(not(windows))]`) are currently **unimplemented stubs** (`Ok(())` / `Ok(None)`); real POSIX `flock`, `0600` creation mode, and OS process start-time checks are mandatory before macOS/Linux builds. Named Pipes / UDS remain optional local IPC transports in M1+.
- **Alternatives**: Named Mutex (`CreateMutexW`) on Windows for lock exclusivity instead of `LockFileEx`.
