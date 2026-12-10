# ADR-002: Desktop Shell Candidate — Tauri v2 (Proposed)

- **Status**: Proposed (Pending M0 SP-09/SP-12, Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (SP-02; subject to SP-09 WebView overlay & SP-12 memory accounting)
- **Candidate Technology**: Tauri v2 + React 19 + TypeScript + Vite

## Context
Skiff requires a cross-platform desktop shell (Windows/macOS/Linux) with Lavender Dark design tokens, native window/clipboard/shortcut control, low idle footprint, and the ability to host contextual panes (terminal, code, git, browser preview).

## Proposed Decision
1. Retain **Tauri v2** as the primary desktop shell candidate for Windows/macOS/Linux.
2. Always build production/test binaries via `tauri build` or explicit `--features custom-protocol` so embedded frontend assets are served without `devUrl`.
3. Implement a central keyboard focus-priority stack (`02-architecture.md`) and disable WebView2 default browser accelerator keys (`Ctrl+R`, `Ctrl+F`, `Ctrl+P`, `F5`) so Skiff pane shortcuts and terminal `Ctrl+C` work deterministically.
4. Revisit the `500ms` warm-startup target in SP-12/ADR performance budgeting, because Windows WebView2 fresh-process launch measured `697.8–723.1 ms` even on a minimal shell.

## Consequences & Limitations
- **Pros**: Cold start (`876.6 ms`) meets `< 1.5s` hypothesis; native clipboard and 1280x720 shell work cleanly on Windows.
- **Constraints / Open Risks**:
  - macOS WKWebView verification is **Blocked** pending MacBook test execution.
  - WebView2 child-process idle memory (`200MB` hypothesis) is not yet measured (deferred to SP-12).
  - Native WebView docking/overlay/capture constraints remain to be tested in Wave 2 (`SP-09`).
- **Alternatives**: Electron (if SP-09 native WebView overlay constraints cannot be resolved cleanly or cross-OS WebView divergence proves excessive).
