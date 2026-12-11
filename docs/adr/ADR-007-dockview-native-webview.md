# ADR-007: Dockview Workspace Layout & Tauri Native Child WebView2 Architecture (Proposed)

- **Status**: Proposed (Pending M0 Wave 2 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (`SP-09`, Branch `spike/m0-wave2`)
- **Candidate Technology**: `dockview` (`4.x`, React panel adapter + versioned JSON layout persistence) + Tauri v2 (`unstable` feature) `window.add_child` child WebView (Windows WebView2) with `hide()`/`show()` modal coordination and `WebviewWindowBuilder` fallback window

## Context
Skiff requires a 4–8 pane dockable workspace (`Conversation`, `Terminal`, `Git`, `Inspector`, `Preview`) where hidden/inactive tabs never cancel background execution and where embedded live app previews isolate untrusted origin web content from Skiff's privileged Tauri IPC bridge.

## Proposed Decision
1. **Use `dockview` as Pane Layout Manager**: Keep runtime processes decoupled from pane lifecycle; persist versioned workspace layouts via `api.toJSON()`/`fromJSON()`, retaining background state when panes are tabbed away (`backgroundTickProgressedWhileInactive: true`).
2. **Use Async Native Child WebView IPC (`window.add_child`) as Primary Embedded Preview**: Isolate untrusted preview URLs inside child WebViews with zero privileged Skiff IPC capabilities; implement all child-WebView & window-creation Tauri commands strictly as **`async fn`** to avoid Windows WebView2 STA message-pump deadlocks.
3. **Coordinate Modal Overlay Airspace + Fallback Preview Window**: Tie Skiff's focus/modal manager to toggle `hide()`/`show()` on any active child preview WebView whenever a DOM modal/palette overlaps the preview region, and offer a detachable `WebviewWindowBuilder` preview window as fallback.

## Consequences & Limitations
- **Pros**: Proven 5-pane persistence roundtrip, non-blocking child WebView2 attach/move/resize/hide/show, and separate preview window fallback on Windows Release build (`tauri 2.13.0`).
- **Constraints**: Requires `tauri/unstable` feature flag until Tauri stabilizes multi-webview APIs; cross-origin screenshot capture relies on Playwright (`SP-11`); macOS `WKWebView` child docking remains **`Blocked`** pending MacBook testing.
- **Alternatives**: Same-window HTML `<iframe>` preview (rejected for security isolation and `X-Frame-Options`/CSP header blocks on local/external apps); always-separate window only (retained as explicit fallback/detach mode).
