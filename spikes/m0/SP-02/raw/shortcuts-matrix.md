# SP-02 Desktop Shell — Keyboard Shortcut Conflict Matrix

> Note: JS-level interception (`window.addEventListener('keydown', ..., { capture: true })` + `e.preventDefault()`) is tested programmatically in SP-02 on Windows WebView2 (`158.0.4370.61`). Native OS / IME / hardware-level conflicts on macOS are `Blocked` pending macOS device execution.

| Shortcut | Intended Skiff Action (`01-product-ux.md`) | Windows WebView2 Default | JS `capture + preventDefault()` Behavior | Candidate Mitigation / Status |
|---|---|---|---|---|
| `Ctrl+K` | Global Command Palette | Address/search focus in browser (non-applicable in frameless WebView2) | Interceptable in JS | Verified JS interception |
| `Ctrl+1`..`Ctrl+5` | Navigation Rail switching | Tab switching in standard browsers | Interceptable in JS | Verified JS interception |
| `Ctrl+,` | Open Settings | Unused by WebView2 | Interceptable in JS | Verified JS interception |
| `Ctrl+R` / `F5` | Unused / App-defined | **WebView2 built-in page reload** | JS `preventDefault()` blocks reload; disable via `areBrowserAcceleratorKeysEnabled` or global handler | Disable WebView2 accelerator keys in M1 |
| `Ctrl+F` | In-pane Search (Terminal/Inspector) | **WebView2 built-in Find bar** | JS `preventDefault()` intercepts; disable native Find bar | Disable WebView2 accelerator keys |
| `Ctrl+P` | Quick file / command open | **WebView2 built-in Print dialog** | JS `preventDefault()` intercepts | Disable WebView2 accelerator keys |
| `Ctrl+W` | Close active pane/tab (NOT app) | Can close WebView if unhandled | Must intercept in JS + Tauri window `on_close_requested` | Intercept + pane focus priority |
| `Ctrl+C` | Copy or **Terminal SIGINT** | Copy selection | **Terminal pane must take focus priority** over global copy when terminal is focused | Central Focus Priority Stack (`02-architecture.md`) |
| `F12` / `Ctrl+Shift+I` | DevTools (dev only) | WebView2 DevTools | Controlled by `devtools` feature/flag | Restrict in release if needed |
| `Cmd+K` / `Cmd+1..5` / `Cmd+,` (macOS) | Same on macOS WKWebView | macOS WKWebView / system menu | **Blocked** (no macOS host) | Test on MacBook in Wave 2 / user run |
