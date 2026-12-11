# SP-09 — Dockview & Native Child WebView Spike Report

- **Spike ID**: SP-09
- **Branch / Worktree**: `spike/m0-wave2` (`.orchestration/worktrees/wave2`, isolated from Track A)
- **Environment (Probed Host)**: Windows 11 (`x86_64`), Tauri `2.13.0` (`features = ["unstable", "custom-protocol"]`), `dockview 4.13.1`, React `19.3.1`, Vite `6.4.6`, WebView2
- **Verdict**:
  - **Windows**: **Validated with Constraints** (`dockview` 5-pane layout persistence & inactive-tab background tick retention, real child `WebviewBuilder` attachment via `window.add_child`, dynamic `set_position`/`set_size` anchoring, `hide()`/`show()` DOM modal suppression, and `WebviewWindowBuilder` fallback window verified; child HWND WebView2 airspace restriction & mandatory **`async fn`** Tauri commands documented)
  - **macOS**: **`Blocked`** (requires Apple Silicon / `WKWebView` child webview testing on physical MacBook per [`docs/verification/macos-platform-repro.md`](../../../docs/verification/macos-platform-repro.md); Windows results do NOT substitute for macOS)

## 1. Objective
Validate multi-pane layout composition and persistence (`dockview` `toJSON()`/`fromJSON()`, hidden pane background execution preservation), native child WebView docking (`tauri::webview::WebviewBuilder` + `window.add_child`) with live resize/reposition, modal Z-order/airspace mitigation (`hide()`/`show()`), and separate preview window fallback (`WebviewWindowBuilder`) in a Release Tauri v2 desktop binary.

## 2. Commands & Fixtures
- App crate: [`spikes/m0/SP-09/`](.) (`package.json`, `src/App.tsx`, `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`)
- Executed commands:
  ```powershell
  pnpm --dir .\spikes\m0\SP-09 install
  pnpm --dir .\spikes\m0\SP-09 build
  . .\scripts\env-msvc.ps1
  cargo build --release --manifest-path .\spikes\m0\SP-09\src-tauri\Cargo.toml --features custom-protocol
  .\spikes\m0\SP-09\src-tauri\target\release\sp09-dockview-webview.exe --sp09-probe --out-dir .\spikes\m0\SP-09\raw
  ```

## 3. Expected vs Observed

| Test / Capability | Expected | Observed | Evidence |
|---|---|---|---|
| Dockview 5-Pane Split/Tabs + `toJSON`/`fromJSON` Roundtrip | 5 panes (`Conversation`, `Terminal`, `Git Graph`, `Browser Preview`, `Inspector`) serialize and restore cleanly; inactive tab tick keeps running | Passed (`panelCountBefore=5`, `panelCountRestored=5`, `layoutJsonBytes=1015`, `roundtripEqual=true`, `backgroundTickProgressedWhileInactive=true`) | [`raw/sp09-probe.json`](raw/sp09-probe.json) |
| Native Child WebView2 Attach & Reposition/Resize | `window.add_child` attaches `"child-preview"` over embedded localhost HTTP preview origin and moves/resizes via IPC | Passed (`childWebviewAttachOk=true`, `childWebviewMoveOk=true`, `error=null`) | [`raw/sp09-probe.json`](raw/sp09-probe.json), [`raw/sp09-rust.log`](raw/sp09-rust.log) |
| DOM Modal Airspace Suppression (`hide()` / `show()`) | Opening DOM overlay hides child WebView2 cleanly and restores visibility on close | Passed (`childWebviewHideShowOverlayWorkaroundOk=true`) | [`raw/sp09-probe.json`](raw/sp09-probe.json) |
| Separate Fallback Preview Window (`WebviewWindowBuilder`) | Auxiliary preview window opens & closes cleanly without affecting main Dockview shell | Passed (`fallbackWindowOk=true`) | [`raw/sp09-probe.json`](raw/sp09-probe.json) |
| macOS (`WKWebView` child view) | Multi-webview Z-order & retina positioning verified on macOS host | **`Blocked`** (requires Apple Silicon MacBook host) | [`raw/sp09-probe.json`](raw/sp09-probe.json) |

## 4. Technical Constraints & Limitations
1. **Mandatory `async fn` for Windows WebView Creation Commands (Empirically Reproduced Deadlock)**: Initial prototype using synchronous (`fn`) `#[tauri::command]` handlers deadlocked Tauri/WebView2 when calling `main_win.add_child(...)` and `WebviewWindowBuilder::build(...)` on Windows. Making those IPC handlers **`async fn`** eliminated the deadlock (`SP09_EXIT=0`).
2. **Native Child HWND Airspace Rule**: Windows child WebView2 HWND renders in front of sibling DOM nodes in the parent WebView. Skiff MUST automatically invoke `set_child_preview_visible(false)` when opening any overlapping DOM modal/command palette or route unsupported platforms/screens to the separate preview window (`WebviewWindowBuilder`).
3. **Tauri `unstable` Feature Dependency**: Child multi-webview support (`window.add_child`) currently requires `tauri = { version = "2", features = ["unstable"] }`.
4. **Visual Capture Fallback**: Direct pixel capture of embedded child cross-origin WebView2 content uses Playwright (`SP-11`) rather than DOM canvas APIs inside the shell.
