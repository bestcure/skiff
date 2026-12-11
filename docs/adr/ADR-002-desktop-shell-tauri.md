# ADR-002: Desktop Shell Candidate — Tauri v2 (Proposed)

- **Status**: Proposed (Pending M0 SP-09/SP-12, Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (SP-02, Round 1 Rework; subject to SP-09 WebView overlay & SP-12 memory accounting)
- **Candidate Technology**: Tauri v2 + React 19 + TypeScript + Vite

## Context
Skiff requires a cross-platform desktop shell (Windows/macOS/Linux) with Lavender Dark design tokens, native window/clipboard/shortcut control, low idle footprint, and contextual panes.

## Proposed Decision
1. Retain **Tauri v2** as the primary desktop shell candidate for Windows/macOS/Linux.
2. Always build production/test binaries via `tauri build` or explicit `--features custom-protocol` so embedded frontend assets are served without `devUrl`.
3. Implement a central keyboard focus-priority stack (`02-architecture.md`) and explicitly disable WebView2 default browser accelerator keys (`areBrowserAcceleratorKeysEnabled=false`) in M1, verifying real hardware keypresses (since M0 SP-02 synthetic `KeyboardEvent` probes only verified JS listener registration).
4. Revisit the `500ms` warm-startup hypothesis in SP-12/ADR performance budgeting, because Windows WebView2 minimal-shell `total_probe_ready_ms` measured `567.00–593.45 ms` (`setup_elapsed_ms` `412–436 ms`).

## Consequences & Limitations
- **Pros**: Cold probe (`607.69 ms`) stays under `< 1.5s`; native clipboard roundtrip and 1280x720 window verified on Windows.
- **Constraints / Open Risks**:
  - Native WebView2 hardware-key accelerator suppression (`Ctrl+R`, `F5`, `Ctrl+F`, `Ctrl+P`, `Ctrl+W`) is **unverified** (`native_accelerator_suppression_verified: false`).
  - macOS WKWebView verification is **Blocked** pending MacBook test execution.
  - WebView2 child-process idle memory (`200MB` hypothesis) and native WebView overlay/capture (`SP-09`) remain unverified until SP-09/SP-12.
- **Alternatives**: Electron (if SP-09 native WebView overlay constraints cannot be resolved cleanly or cross-OS WebView divergence proves excessive).
