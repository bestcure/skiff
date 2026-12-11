# ADR-007: Dockview Workspace Layout & Tauri Native Child WebView2 Architecture (Proposed)

- **Status**: Proposed (Pending M0 Wave 2 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (`SP-09`, Branch `spike/m0-wave2`)
- **Candidate Technology**: `dockview` (`4.x`, React panel adapter + structural JSON layout persistence) + Tauri v2 (`2.13.0`, `unstable` feature pinned in `Cargo.lock`) `window.add_child` child WebView (Windows WebView2) with `hide()`/`show()` modal coordination and `WebviewWindowBuilder` standalone fallback window

## Context
Skiff requires a 4–8 pane dockable workspace (`Conversation`, `Terminal`, `Git`, `Inspector`, `Preview`) where inactive/tabbed panels never cancel background execution and where embedded live app previews isolate untrusted origin web content from Skiff's privileged Tauri IPC bridge.

## Proposed Decision
1. **Use `dockview` as Pane Layout Manager**: Keep runtime processes decoupled from pane lifecycle; persist versioned workspace layouts via `api.toJSON()`/`fromJSON()`, verified to preserve structural group/panel equivalence (`structuralLayoutRoundtripOk: true`) and background interval execution (`hidden-git` ticks `6 -> 10`) while tabbed inactive.
2. **Use Async Native Child WebView IPC (`window.add_child`) with Fallback Option**: Isolate untrusted preview URLs inside child WebViews with zero privileged Skiff IPC capabilities; wire `ResizeObserver` to `move_child_preview`, implement all child-WebView & window-creation Tauri commands strictly as **`async fn`** to avoid Windows WebView2 STA message-pump deadlocks, and pin Tauri `2.13.x` `unstable` in `Cargo.lock` with standalone `WebviewWindowBuilder` fallback (`fallbackWindowVisibleOk: true`, `fallbackWindowCloseOk: true`) if `unstable` breaks or on platforms where child docking degrades.
3. **Coordinate Modal Overlay Airspace**: Tie Skiff's focus/modal manager to toggle `hide()`/`show()` on any active child preview WebView whenever a DOM modal/palette overlaps the preview region, and verify compositor pixels + keyboard/IME focus routing during M4 interactive desktop E2E.

## Consequences & Limitations
- **Pros**: Proven 5-pane structural persistence, per-panel inactive execution continuity, non-blocking `ResizeObserver`-driven child WebView2 attach/move/hide/show IPC, and verified visible standalone preview window creation/close on Windows Release build (`tauri 2.13.0`).
- **Constraints**: Requires `tauri/unstable` feature flag until Tauri stabilizes multi-webview APIs; programmatic SP-09 probe covers IPC/HWND lifecycle rather than interactive visual Z-order pixels or keyboard/focus routing; macOS `WKWebView` child docking remains **`Blocked`** pending Apple Silicon testing.
- **Alternatives**: Same-window HTML `<iframe>` preview (rejected for security isolation and `X-Frame-Options`/CSP header blocks on local/external apps); always-separate window (`WebviewWindowBuilder`, retained as automatic fallback/detach mode).
