# ADR-005: Independent Runtime PTY Host (`portable-pty` / ConPTY) & `xterm.js` Terminal Architecture (Proposed)

- **Status**: Proposed (Pending M0 Wave 2 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (`SP-04`, Branch `spike/m0-wave2`)
- **Candidate Technology**: Rust runtime-owned `portable-pty` (`0.8+`, Windows ConPTY / POSIX PTY) + bounded segmented chunk ring buffer + exclusive control lease, paired with `@xterm/xterm` + `FitAddon` + `WebglAddon` (DOM fallback)

## Context
Skiff requires terminal panes that survive UI closure, support 4–8 concurrent panes per workspace, handle ANSI TUI applications (`claude`, `codex`, `agy`), render Korean UTF-8 cleanly, support detach/reattach scrollback recovery, and enforce an exclusive remote controller lease (`observe` vs single `control`).

## Proposed Decision
1. **Runtime-Owned PTY Sessions**: Host all PTY descriptors (`portable-pty`) inside Skiff's independent runtime daemon (outside Tauri/React), exposing typed IPC/WSS stream events with monotonic sequence numbers (`seq`), bounded per-pane ring-buffer memory, and explicit `dropped_bytes` accounting on high-volume overflow.
2. **Exclusive Write/Resize Lease**: Gate both `write_input` and `resize` on the pane's active `controller_id`; allow read-only `observe` streams and immediate controller takeover/revocation without restarting the child process.
3. **Frontend Renderer**: Keep the xterm buffer outside React state, attach `@xterm/addon-fit` + `@xterm/addon-webgl` with `onContextLoss` fallback to DOM rendering, and pass runtime-specific flags (e.g., omit `--no-session-persistence` when launching interactive `claude` ConPTY sessions).

## Consequences & Limitations
- **Pros**: Proven 4-pane concurrency, dynamic `RawUI.WindowSize` resize, detach/reattach recovery, Korean UTF-8/ANSI output, WebGL acceleration, and real ConPTY startup of `claude` (`3,383B`), `codex` (`6,249B` without `TERM=dumb`), and `agy` (`2,427B`).
- **Constraints**: Live process state does not survive OS host reboot (scrollback logs only, per specification); macOS POSIX PTY parity remains `Blocked` pending Apple Silicon hardware verification.
- **Alternatives**: `node-pty` (rejected because tying PTY handles to Node complicates keeping runtime UI-independent); Windows-only `conpty` crate (rejected to preserve single cross-platform trait for macOS).
