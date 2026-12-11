# SP-09 — Dockview & Native Child WebView Spike Report

- **Spike ID**: SP-09
- **Branch / Worktree**: `spike/m0-wave2` (`.orchestration/worktrees/wave2`, isolated from Track A)
- **Environment (Probed Host)**: Windows 11 (`x86_64`), Tauri `2.13.0` (`features = ["unstable", "custom-protocol"]`), `dockview 4.13.1`, React `19.3.1`, Vite `6.4.6`, WebView2
- **Verdict**:
  - **Windows**: **Validated with Constraints** (`dockview` 5-pane structural layout roundtrip & per-panel inactive-tab tick continuity `6 -> 10` on `"hidden-git"`, real child `WebviewBuilder` attachment via `window.add_child`, continuous `ResizeObserver`-triggered `move_child_preview`, `hide()`/`show()` IPC lifecycle, and visible `WebviewWindowBuilder` fallback open+close verified on Release Windows binary; native HWND visual Z-order pixels, focus/keyboard routing, and overlay rendering remain to be tested interactively in M4)
  - **macOS**: **`Blocked`** (requires Apple Silicon / `WKWebView` child webview testing on physical MacBook per [`docs/verification/macos-platform-repro.md`](../../../docs/verification/macos-platform-repro.md); Windows results do NOT substitute for macOS)

## 1. Objective
Validate multi-pane layout composition and structural persistence (`dockview` `toJSON()`/`fromJSON()`, per-panel inactive tab background execution preservation), native child WebView docking (`tauri::webview::WebviewBuilder` + `window.add_child`) with continuous `ResizeObserver` `set_position`/`set_size` updates, modal Z-order/airspace coordination (`hide()`/`show()`), and visible separate preview window fallback (`WebviewWindowBuilder`) in a Release Tauri v2 desktop binary.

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
| Dockview 5-Pane Structural Roundtrip & Inactive Tab Continuity | 5 panes (`Conversation`, `Terminal`, `Git Graph`, `Browser Preview`, `Inspector`) restore identical structural tree (`structuralLayoutRoundtripOk=true`); `"hidden-git"` continues ticking (`hiddenGitTickProgressedWhileInactive`) while `"term"` is active | Passed (`panelCountBefore=5`, `panelCountRestored=5`, `layoutJsonBytes=1015`, `structuralLayoutRoundtripOk=true`, `hiddenGitTickBefore=6 -> hiddenGitTickAfter=10`, `hiddenGitTickProgressedWhileInactive=true`) | [`raw/sp09-probe.json`](raw/sp09-probe.json) |
| Native Child WebView2 Attach & `ResizeObserver` Move | `window.add_child` attaches `"child-preview"` over embedded localhost HTTP preview origin and `ResizeObserver` invokes `move_child_preview` upon panel width resize | Passed (`childWebviewAttachOk=true`, `childWebviewMoveOk=true`, `resizeObserverMoveCount=1`, `error=null`) | [`raw/sp09-probe.json`](raw/sp09-probe.json), [`raw/sp09-rust.log`](raw/sp09-rust.log) |
| DOM Modal Airspace Suppression (`hide()` / `show()` IPC) | Opening DOM overlay invokes `set_child_preview_visible(false)` / `true` cleanly without error | Passed (`childWebviewHideShowOverlayWorkaroundOk=true`; scoped to IPC command completion) | [`raw/sp09-probe.json`](raw/sp09-probe.json), [`raw/sp09-rust.log`](raw/sp09-rust.log) |
| Visible Fallback Preview Window (`WebviewWindowBuilder`) | Auxiliary fallback window builds with `.visible(true)`, reports `is_visible()==true`, and closes cleanly with `Result::Ok` | Passed (`fallbackWindowVisibleOk=true`, `fallbackWindowCloseOk=true`) | [`raw/sp09-probe.json`](raw/sp09-probe.json), [`raw/sp09-rust.log`](raw/sp09-rust.log) |
| macOS (`WKWebView` child view) | Multi-webview Z-order & retina positioning verified on macOS host | **`Blocked`** (requires Apple Silicon MacBook host) | [`raw/sp09-probe.json`](raw/sp09-probe.json) |

## 4. Technical Constraints & Limitations
1. **Mandatory `async fn` for Windows WebView Creation Commands (Empirically Reproduced Deadlock)**: Initial prototype using synchronous (`fn`) `#[tauri::command]` handlers deadlocked Tauri/WebView2 when calling `main_win.add_child(...)` and `WebviewWindowBuilder::build(...)` on Windows. Making those IPC handlers **`async fn`** eliminated the deadlock (`SP09_EXIT=0`).
2. **Native Child HWND Airspace & Verification Scope**: Windows child WebView2 HWND renders above parent DOM layers; Skiff must invoke `set_child_preview_visible(false)` during overlapping DOM overlays or use the separate fallback window. Note that SP-09 verified Tauri IPC and window lifecycle hooks programmatically; visual compositor pixels, keyboard/IME focus routing between parent and child HWND, and command-palette/annotation overlay UX require interactive M4 UI verification.
3. **Tauri `unstable` Feature Dependency & Pinning Risk**: Child multi-webview support (`window.add_child`) relies on `tauri = { version = "2", features = ["unstable"] }` (`2.13.0` tested). Skiff must pin minor `tauri`/`wry` versions in `Cargo.lock` and keep `WebviewWindowBuilder` standalone preview windows ready as an immediate zero-unstable fallback if `unstable` APIs shift before stabilization.
4. **Visual Capture Fallback**: Direct pixel capture of embedded child cross-origin WebView2 content uses Playwright (`SP-11`) rather than DOM canvas APIs inside the shell.
