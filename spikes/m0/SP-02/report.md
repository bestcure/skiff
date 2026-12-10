# SP-02 — Tauri Desktop Shell Spike Report

- **Spike ID**: SP-02
- **Branch**: `spike/m0-wave1` (base `d23f7e8`)
- **Environment (Windows)**: Windows 11 (`10.0.26300.0`, `x86_64`), Edge WebView2 `158.0.4370.61`, Tauri `2.13.0`, React `19.3.1`, Vite `6.4.6`, Rust `1.100.1`
- **Environment (macOS)**: **Blocked** (no direct access to macOS host from this execution environment; see Section 6 for reproduction steps)
- **Verdict**: **Validated with Constraints** (Windows verified; macOS `Blocked`)

## 1. Objective
Verify Tauri v2 desktop shell startup timing (cold/warm), native window geometry, clipboard read/write capability, and keyboard shortcut interception on Windows (and document macOS status).

## 2. Commands & Fixtures
- Fixture: Minimal Lavender Dark 6-destination shell [`spikes/m0/SP-02/`](.) with `--sp02-probe` telemetry harness.
- Commands:
  ```powershell
  . <REPO_ROOT>\scripts\env-msvc.ps1
  pnpm --dir <REPO_ROOT>\spikes\m0\SP-02 build
  cargo build --release --features custom-protocol --manifest-path <REPO_ROOT>\spikes\m0\SP-02\src-tauri\Cargo.toml
  $env:WEBVIEW2_USER_DATA_FOLDER = '<REPO_ROOT>\spikes\m0\SP-02\tmp\wv2'
  sp02-tauri-shell.exe --sp02-probe --out-dir <REPO_ROOT>\spikes\m0\SP-02\raw --run-label cold
  # followed by warm-1, warm-2, warm-3
  ```

## 3. Expected vs Observed (Windows Release Build)

| Metric / Check | Hypothesis / Expected | Observed | Evidence |
|---|---|---|---|
| Cold Startup (clean WebView2 data dir) | `< 1500 ms` (initial hypothesis) | **`876.64 ms`** (`setup=643.93ms`, `domLoaded=109.30ms`, `firstPaint=248.40ms`) | [`raw/startup-timings.csv`](raw/startup-timings.csv) |
| Warm Startup (3 runs, reused data dir) | `< 500 ms` (initial hypothesis) | **`697.82 – 723.15 ms`** (`warm-1: 723.15ms`, `warm-2: 697.82ms`, `warm-3: 718.12ms`) | [`raw/startup-timings.csv`](raw/startup-timings.csv) |
| Window Geometry | `1280x720` | `1280x720`, `dpr=1.0` | [`raw/platform-capabilities.json`](raw/platform-capabilities.json) |
| Clipboard Text Roundtrip | Write + Read exact token via `tauri-plugin-clipboard-manager` | `clipboard_roundtrip_ok: true`, `clipboard_error: null` | [`raw/platform-capabilities.json`](raw/platform-capabilities.json) |
| Shortcut Interception (JS) | Capture `Ctrl+K`, `Ctrl+1..5`, `Ctrl+,` and WebView defaults | All 10 candidates intercepted with `preventDefault()` | [`raw/shortcuts-matrix.md`](raw/shortcuts-matrix.md) |
| macOS Shell Verification | Measure WKWebView startup, Cmd shortcuts, clipboard | **Blocked** (no macOS host access) | See Section 6 |

> **Note**: Startup measurements above are minimal-shell M0 spike timings, not full-product performance acceptance (`AC-PERF-01` / `SP-12`). Notice warm startup (~700ms) already exceeds the initial `500ms` hypothesis due to WebView2 initialization overhead.

## 4. Technical Constraints & Observations
1. **Release Asset Feature Trap**: Running plain `cargo build --release` without `--features custom-protocol` (or `tauri build`) leaves `dev` cfg active, causing the binary to wait on `http://localhost:1420` instead of serving embedded `dist/`.
2. **WebView2 Data Folder Isolation**: Setting `WEBVIEW2_USER_DATA_FOLDER` cleanly isolates test runs and prevents polluting `%LOCALAPPDATA%`.
3. **Warm Startup Floor (~700ms)**: Even an empty React shell takes ~500ms in Tauri/WebView2 `setup` plus ~200ms to first paint, indicating warm-start optimization (tray/pre-warmed hidden window or keeping `500ms` as UI-visible transition rather than cold WebView2 spawn) should be considered in M1/SP-12.
4. **WebView2 Accelerator Keys**: Built-in `Ctrl+R`, `Ctrl+F`, `Ctrl+P`, `F5` should also be disabled at the native WebView2 settings level (`areBrowserAcceleratorKeysEnabled=false`) in addition to JS `preventDefault()`.

## 5. Alternatives Considered
- **Tray / Pre-warmed Window vs Fresh Spawn**: Keeping a lightweight runtime + optional hidden shell or accepting ~700ms fresh launch vs 1.5s budget.
- **Electron**: Higher idle footprint and separate runtime packaging; keep Tauri v2 as primary candidate pending SP-09 (WebView overlay) and SP-12 (memory accounting).

## 6. Blocked Item Reproduction Steps (macOS)
On the paired MacBook (`macOS`):
1. Checkout the same candidate SHA: `git checkout <CANDIDATE_SHA>`
2. Install JS deps and build:
   ```bash
   cd spikes/m0/SP-02
   pnpm install
   pnpm build
   cargo build --release --features custom-protocol --manifest-path src-tauri/Cargo.toml
   ```
3. Run 1 cold + 3 warm probes:
   ```bash
   ./src-tauri/target/release/sp02-tauri-shell --sp02-probe --out-dir ./raw-macos --run-label cold
   ./src-tauri/target/release/sp02-tauri-shell --sp02-probe --out-dir ./raw-macos --run-label warm-1
   ./src-tauri/target/release/sp02-tauri-shell --sp02-probe --out-dir ./raw-macos --run-label warm-2
   ./src-tauri/target/release/sp02-tauri-shell --sp02-probe --out-dir ./raw-macos --run-label warm-3
   ```
4. Verify `raw-macos/startup-timings.csv`, `raw-macos/platform-capabilities.json` (`clipboard_roundtrip_ok: true`), and manually test `Cmd+K`, `Cmd+1..5`, `Cmd+,`, `Cmd+W` against macOS system shortcuts.
