# ADR-005: Independent Runtime PTY Host (`portable-pty` / ConPTY) & `xterm.js` Terminal Architecture (Proposed)

- **Status**: Proposed (Pending M0 Wave 2 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (`SP-04`, Branch `spike/m0-wave2`)
- **Candidate Technology**: Rust runtime-owned `portable-pty` (`0.8+`, Windows ConPTY / POSIX PTY) + bounded segmented chunk ring buffer + exclusive control lease, paired with `@xterm/xterm` + `FitAddon` + `WebglAddon` (DOM fallback)

## Context
Skiff requires terminal panes that survive UI closure, support 4–8 concurrent panes per workspace, handle ANSI TUI applications (`claude`, `codex`, `agy`), render Korean UTF-8 cleanly, support detach/reattach scrollback recovery, and enforce an exclusive remote controller lease (`observe` vs single `control`).

## Proposed Decision
1. **Runtime-Owned PTY Sessions**: Host all PTY descriptors (`portable-pty`) inside Skiff's independent runtime daemon (outside Tauri/React) backed by fail-closed OS process-tree cleanup (`Win32 PaneJobObject` / POSIX process-group kill, always dropping the Job handle on `kill_pane` even if the parent exited earlier), exposing typed IPC/WSS stream events stored in `RingStreamBuffer` with persistent per-pane incremental UTF-8 state across cursor snapshots, bounded tail retention on oversized chunks, monotonic sequence numbers (`seq`), explicit `truncated` / `dropped_bytes` accounting, and non-blocking `try_wait()` exit status sync. Note: M1 production runtime should pair ConPTY child launch with `CREATE_SUSPENDED` before `AssignProcessToJobObject` to close the microsecond pre-assignment window present in `portable-pty 0.8`.
2. **Exclusive Write/Resize Lease with Authorized Revocation**: Gate `write_input`, `resize`, and `revoke_control_lease` on authorized controller/owner identity; allow read-only `observe` streams and explicit takeover without restarting the child process.
3. **Frontend Renderer**: Keep the xterm buffer outside React state, attach `@xterm/addon-fit` + `@xterm/addon-webgl` with `onContextLoss` fallback to DOM rendering, and pass runtime-specific flags (e.g., omit `--no-session-persistence` when launching interactive `claude` ConPTY sessions).

## Consequences & Limitations
- **Pros**: Proven 4-pane concurrency, incremental Hangul UTF-8 decoding across chunk boundaries, dynamic `RawUI.WindowSize` resize, detach/reattach recovery with explicit truncation flags, Win32 Job Object grandchild termination, authorized lease revocation, WebGL acceleration, and real ConPTY startup ANSI + resize IPC for `claude` (`3,383B`), `codex` (`6,192B` without `TERM=dumb`), and `agy` (`2,763B`).
- **Constraints**: Live CLI smoke probes verified startup ANSI & resize IPC only (not full interactive prompt loops or Korean IME composition, which remain for M1/M4 focus tests); live process state does not survive OS host reboot (scrollback logs only, per specification); macOS POSIX PTY parity remains `Blocked` pending Apple Silicon hardware verification.
- **Alternatives**: `node-pty` (rejected because tying PTY handles to Node complicates keeping runtime UI-independent); Windows-only `conpty` crate (rejected to preserve single cross-platform trait for macOS).
