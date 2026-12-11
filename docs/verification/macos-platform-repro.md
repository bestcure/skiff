# macOS Platform Verification & Reproduction Guide (`Blocked`)

- **Current Status**: **`Blocked`** (No direct macOS host access in this Windows build/verification environment)
- **Non-Substitution Rule**: Windows verification results **MUST NEVER** substitute for macOS verification results (`DEC-001`, `03-delivery.md`).
- **Scope Covered**:
  - **M0 Wave 1 (`SP-02`)**: WKWebView Tauri v2 desktop shell startup timing, native macOS `Cmd` keyboard accelerator suppression vs JS capture, window geometry/DPR, and clipboard roundtrip.
  - **M0 Future Waves (Wave 2+ — Not Yet Started)**:
    - `SP-09` (Live WebView Preview / Dual-Webview Split & Browser Overlay z-order / resize on WKWebView)
    - `SP-12` (macOS Code Signing / Hardened Runtime / Entitlements / Keychain or App Sandbox constraints)
    - `SP-14` (Mobile / Tailscale / PWA / Push / Network reachability validation from macOS host to paired iOS / Tailscale peers)
    - Plus `SP-01` / `SP-05` non-Windows POSIX `flock` & `0600` validation once POSIX implementations replace the current `#[cfg(not(windows))]` stubs.

---

## 1. Prerequisites on MacBook (Apple Silicon / Intel)

1. Checkout the pinned Candidate SHA cleanly (with empty `git status --short`):
   ```bash
   git fetch --all
   git checkout <CANDIDATE_SHA>
   git rev-parse HEAD   # must equal <CANDIDATE_SHA>
   git status --short   # must be empty
   ```
2. Record exact host toolchains before running:
   ```bash
   sw_vers
   uname -m
   rustc --version
   cargo --version
   node --version
   pnpm --version
   xcodebuild -version
   ```
3. Note that `scripts/env-msvc.ps1` is Windows-only and must NOT be run on macOS.

---

## 2. Wave 1 — `SP-02` Reproduction Procedure (Tauri v2 / WKWebView)

```bash
pnpm --dir spikes/m0/SP-02 install --frozen-lockfile
pnpm --dir spikes/m0/SP-02 build
cargo build --release --locked --features custom-protocol --manifest-path spikes/m0/SP-02/src-tauri/Cargo.toml
git status --short   # verify build left zero tracked files modified

OUT=$(mktemp -d)
BIN="spikes/m0/SP-02/src-tauri/target/release/sp02-tauri-shell"

# Probe saves clipboard text temporarily during execution; save any personal clipboard first
for LABEL in cold warm-1 warm-2 warm-3; do
  "$BIN" --sp02-probe --out-dir "$OUT" --run-label "$LABEL"
  sleep 2
done

cat "$OUT/startup-timings.csv"
cat "$OUT/platform-capabilities.json"
```

### Interactive Hardware Shortcut Check (`SP-02`)
Launch `"$BIN"` **without** `--sp02-probe` and press each physical key combination on the macOS keyboard, recording both UI `"Last Key"` display and whether native WKWebView / AppKit default behavior fired:

| Hardware Shortcut | Expected App Action | Verify No Default OS/WebView Action |
|---|---|---|
| `Cmd+K` | Focus / Command Palette signal | No unintended focus loss |
| `Cmd+1` .. `Cmd+5` | Switch navigation rail tab 1..5 | Tab selection without Safari/OS beep |
| `Cmd+,` | Open Settings route | No unhandled macOS menu conflict |
| `Cmd+R` | App shortcut captured (NOT WebView reload) | Page must NOT hard-reload WKWebView |
| `Cmd+F` | App shortcut captured | Native Find bar must NOT hijack |
| `Cmd+P` | App shortcut captured | Print sheet must NOT open |
| `Cmd+W` | Controlled window/tab action | App must NOT unexpectedly terminate unguarded |

---

## 3. Planned MacBook Wave 2+ Verification Matrix (`SP-09`, `SP-12`, `SP-14`, POSIX `SP-01`/`SP-05`)

> **Note**: Wave 2 spikes (`SP-04`, `SP-08`, `SP-09`, `SP-10`, `SP-11`, etc.) have NOT started yet; use this checklist once Wave 2 is approved.

- **`SP-01` / `SP-05` (POSIX Prerequisite)**: Do NOT approve macOS persistence/runtime ownership until `#[cfg(not(windows))]` stubs (`flock`, `0600` creation mode, POSIX process start-time inspection, `<db>.writelock` `flock`) are implemented and tested via `cargo test`. Running `cargo test --manifest-path spikes/m0/SP-01/Cargo.toml` before POSIX work completes is expected to expose stub gaps.
- **`SP-09` (WKWebView Overlay & Embedded Preview)**: Verify Tauri child Webview / native webview bounds alignment, mouse/keyboard routing, resize/DPI scaling, and devtools/sandbox isolation on Retina displays.
- **`SP-12` (macOS Distribution & Entitlements)**: Verify non-App-Store notarization or hardened-runtime entitlements when spawning external agent CLIs (`claude`, `codex`, `agy`) and ConPTY child processes.
- **`SP-14` (Tailscale & Remote Mobile Companion)**: Verify Tailscale Serve/Funnel or tailnet TLS reachability from macOS host runtime to paired iOS device (`100.x` peer), Bearer/device pairing, and PWA offline/reconnect behavior.

---

## 4. Return Artifacts Required to Clear macOS `Blocked`
1. `sw_vers`, `uname -m`, `rustc --version`, `node --version`, `pnpm --version`, `xcodebuild -version`
2. Exact `$OUT/startup-timings.csv` and `$OUT/platform-capabilities.json`
3. Hardware shortcut observation table (exact pass/fail for all 11 shortcuts on macOS)
4. `git status --short` after build + run
