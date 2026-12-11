# SP-02 Desktop Shell — Keyboard Shortcut Conflict Matrix

> **Verification Scope Note**: SP-02 only exercises synthetic DOM `KeyboardEvent` dispatch (`window.dispatchEvent`), which proves JS capture-listener registration (`e.preventDefault()`). **Native WebView2 / OS hardware-key accelerator suppression is NOT verified by synthetic events** and requires interactive keyboard testing + native WebView2 configuration (`areBrowserAcceleratorKeysEnabled=false`) in M1. macOS verification is **Blocked** pending macOS device execution.

| Shortcut | Intended Skiff Action (`01-product-ux.md`) | Windows WebView2 Default | Synthetic JS Listener | Native Hardware Accelerator Status |
|---|---|---|---|---|
| `Ctrl+K` | Global Command Palette | Non-applicable in frameless WebView2 | Intercepted (`preventDefault=true`) | Unverified with real hardware input (M1) |
| `Ctrl+1`..`Ctrl+5` | Navigation Rail switching | Tab switching in standard browsers | Intercepted (`preventDefault=true`) | Unverified with real hardware input (M1) |
| `Ctrl+,` | Open Settings | Unused by WebView2 | Intercepted (`preventDefault=true`) | Unverified with real hardware input (M1) |
| `Ctrl+R` / `F5` | Unused / App-defined | **WebView2 built-in page reload** | Intercepted (`preventDefault=true`) | **Unverified natively** — must disable `areBrowserAcceleratorKeysEnabled` in M1 |
| `Ctrl+F` | In-pane Search (Terminal/Inspector) | **WebView2 built-in Find bar** | Intercepted (`preventDefault=true`) | **Unverified natively** — must disable `areBrowserAcceleratorKeysEnabled` in M1 |
| `Ctrl+P` | Quick file / command open | **WebView2 built-in Print dialog** | Intercepted (`preventDefault=true`) | **Unverified natively** — must disable `areBrowserAcceleratorKeysEnabled` in M1 |
| `Ctrl+W` | Close active pane/tab (NOT app) | Can close WebView if unhandled | Not in synthetic probe; must handle window `on_close_requested` | Unverified natively (M1) |
| `Ctrl+C` | Copy or **Terminal SIGINT** | Copy selection | Must delegate to terminal focus when focused | Deferred to SP-04 / M1 Focus Stack |
| `Cmd+K` / `Cmd+1..5` / `Cmd+,` (macOS) | Same on macOS WKWebView | macOS WKWebView / system menu | **Blocked** (no macOS host) | **Blocked** (macOS host required) |
