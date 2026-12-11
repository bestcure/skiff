# SP-02 — Tauri Desktop Shell Spike Report (Round 4 Provenance Update)

- **Spike ID**: SP-02
- **Verified Revision (`CLD-020`)**: Probe binaries built & verified on `7b28fdd19fdccfb81d1c9057c6323da3cde945ed` and independently re-verified on Windows at `373e37d8afde23340110e8e3fb8bc65d4f096f3f` (`SP-02` code & raw evidence preserved unchanged at Round 4; see [`../provenance-manifest.json`](../provenance-manifest.json)).
- **Branch**: `spike/m0-wave1` (Rework addressing `CDX-011`, `CLD-020`)
- **Environment (Windows)**: Windows 11 (`10.0.26300.0`, `x86_64`), Edge WebView2 `158.0.4370.61`, Tauri `2.13.0`, React `19.3.1`, Vite `6.4.6`, Rust `1.100.1`
- **Environment (macOS)**: **Blocked** (no direct access to macOS host; Windows results do NOT substitute; see [`../../docs/verification/macos-platform-repro.md`](../../docs/verification/macos-platform-repro.md))
- **Verdict**: **Validated with Constraints** (Windows verified; warm > 500ms hypothesis missed; native accelerator suppression unverified; macOS `Blocked`)

## 1. Objective
Verify Tauri v2 desktop shell startup telemetry (explicitly scoped to `setup_elapsed_ms`, `effect_mount_ms`, `after_clipboard_probe_ms`, `total_probe_ready_ms`), native window geometry, clipboard read/write capability, and JS shortcut capture listener registration on Windows (and document macOS status).

## 2. Commands & Fixtures
- Fixture: Minimal Lavender Dark 6-destination shell [`spikes/m0/SP-02/`](.) with `--sp02-probe` telemetry harness.
- Commands:
  ```powershell
  . .\scripts\env-msvc.ps1
  pnpm --dir .\spikes\m0\SP-02 build
  cargo build --release --features custom-protocol --manifest-path .\spikes\m0\SP-02\src-tauri\Cargo.toml
  $env:WEBVIEW2_USER_DATA_FOLDER = '.\spikes\m0\SP-02\tmp\wv2'
  sp02-tauri-shell.exe --sp02-probe --out-dir .\spikes\m0\SP-02\raw --run-label cold
  # followed by warm-1, warm-2, warm-3
  ```

## 3. Expected vs Observed (Windows Release Build)

| Metric / Check | Hypothesis / Expected | Observed | Evidence |
|---|---|---|---|
| Cold Probe (`cold`, clean WebView2 data dir) | `< 1500 ms` (initial hypothesis) | `total_probe_ready=607.69 ms` (`setup=442.17ms`, `effectMount=62.00ms`, `afterClipboard=176.30ms`, `fcp=null`) | [`raw/startup-timings.csv`](raw/startup-timings.csv) |
| Warm Probe (`warm-1..3`, reused data dir) | `< 500 ms` (initial hypothesis) | **`567.00 – 593.45 ms`** (`warm-1: 593.45ms`, `warm-2: 567.00ms`, `warm-3: 585.85ms`) | [`raw/startup-timings.csv`](raw/startup-timings.csv) |
| Window Geometry | `1280x720` | `1280x720`, `dpr=1.0` | [`raw/platform-capabilities.json`](raw/platform-capabilities.json) |
| Clipboard Text Roundtrip | Write + Read exact token via `tauri-plugin-clipboard-manager` | `clipboard_roundtrip_ok: true`, `clipboard_error: null` | [`raw/platform-capabilities.json`](raw/platform-capabilities.json) |
| Shortcut Interception (JS) | Register capture listener for `Ctrl+K`, `Ctrl+1..5`, `Ctrl+,`, `Ctrl+R`, `Ctrl+F`, `Ctrl+P`, `F5` | All 11 synthetic JS `KeyboardEvent`s intercepted (`native_accelerator_suppression_verified: false`) | [`raw/platform-capabilities.json`](raw/platform-capabilities.json), [`raw/shortcuts-matrix.md`](raw/shortcuts-matrix.md) |
| macOS Shell Verification | Measure WKWebView startup, Cmd shortcuts, clipboard | **Blocked** (no macOS host access) | See Section 6 |

> **Honest Scope Caveats**:
> 1. `first_contentful_paint_ms` recorded `null` because `performance.getEntriesByType("paint")` had not reported an FCP entry before `requestAnimationFrame` completed the probe; `total_probe_ready_ms` measures Rust process start through `report_probe_ready` IPC arrival (including clipboard roundtrip).
> 2. Synthetic `window.dispatchEvent(KeyboardEvent)` tests JS capture listener registration only; native WebView2 hardware-key accelerator suppression (`Ctrl+R`, `F5`, `Ctrl+F`, `Ctrl+P`) remains unverified until interactive testing and disabling `areBrowserAcceleratorKeysEnabled` in M1.
> 3. Warm `total_probe_ready_ms` (`567.00–593.45 ms`) exceeds the initial `500 ms` hypothesis.

## 4. Technical Constraints & Observations
1. **Release Asset Feature Trap**: Building without `--features custom-protocol` (or `tauri build`) leaves `dev` cfg active (`devUrl` wait).
2. **Warm Startup Floor (~567–593ms)**: Even a minimal shell takes `~412–436ms` for Tauri/WebView2 `setup` before JS finishes initialization.
3. **Native Accelerator Control**: M1 must disable WebView2 `areBrowserAcceleratorKeysEnabled` and verify real hardware keypresses on Windows and macOS.

## 5. Alternatives Considered
- Tray / pre-warmed hidden window vs fresh WebView2 spawn; Electron remains fallback if SP-09 WebView overlay constraints cannot be resolved.

## 6. Blocked Item Reproduction Steps (macOS)
macOS remains **`Blocked`**. Follow the consolidated MacBook reproduction runbook covering `SP-02` (Wave 1) and future Wave 2+ platform checks (`SP-09`, `SP-12`, `SP-14`) in [`../../docs/verification/macos-platform-repro.md`](../../docs/verification/macos-platform-repro.md).
