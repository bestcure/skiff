# macOS Platform Verification & Reproduction Guide (`Blocked`)

- **Current Status**: **`Blocked`** (No direct macOS host access in this Windows build/verification environment)
- **Non-Substitution Rule**: Windows verification results **MUST NEVER** substitute for macOS verification results (`DEC-001`, `03-delivery.md`).
- **Scope Covered**:
  - **M0 Wave 1 (`SP-01`, `SP-02`, `SP-05`)**: WKWebView Tauri v2 desktop shell startup timing, native macOS `Cmd` keyboard accelerator suppression vs JS capture, window geometry/DPR, clipboard roundtrip, plus POSIX `flock`/mode implementations.
  - **M0 Consolidated Cross-Wave MacBook Verification Plan**:
    - `SP-01`: POSIX Runtime (`flock`, `0600` lock/token file permissions, POSIX process start-time identity)
    - `SP-02`: Tauri / WKWebView desktop shell + hardware `Cmd+*` shortcuts
    - `SP-04`: macOS PTY (`portable-pty` POSIX PTY, Korean IME input vs output, ANSI/TUI, resize, detach/reattach)
    - `SP-05`: POSIX Persistence Lock (`flock` cross-process `<db>.writelock` & `.backup-store.lock`)
    - `SP-08`: macOS Isolation (Seatbelt/sandbox profile or container VM boundaries, symlink/firmlink escapes)
    - `SP-09`: Native WebView (`WKWebView` child webview z-order, Retina scaling, modal overlay, fallback window)
    - `SP-12`: Performance (Apple Silicon Release idle memory, cold/warm startup, 100k/50-repo timings)
    - `SP-14`: Cross-device Integration (Company PC host ↔ MacBook ↔ mobile over Tailscale)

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

## 3. Consolidated MacBook Wave 1–4 Verification Matrix

> **User Request Timing Rule**: Windows results **never** satisfy macOS acceptance. Request physical MacBook execution time from the user once Windows Wave 2+ spikes are ready for integrated Apple Silicon verification, supplying exact commands, toolchain prerequisites (`Xcode CLT`, Rust, Node/pnpm), and estimated runtime (`~25–40 min`).

| Spike | Required macOS Verification Scope |
|---|---|
| `SP-01` | Implement & verify POSIX `flock` + `0600` file permissions + POSIX PID start-time check |
| `SP-02` | WKWebView cold/warm startup (`< 500ms` warm check), `Cmd+K/1..5/,/R/F/P/W` native shortcut suppression |
| `SP-04` | `portable-pty` POSIX PTY concurrency, resize, Korean IME input, interactive CLI PTY on macOS |
| `SP-05` | Implement & verify cross-process POSIX `flock` for `<db>.writelock` & `.backup-store.lock` |
| `SP-08` | macOS Seatbelt / container L2–L3 isolation boundaries, symlink/firmlink escape denial |
| `SP-09` | Tauri `window.add_child` (`WKWebView`) bounds, z-order overlays, Retina scaling, fallback window |
| `SP-12` | Apple Silicon Release idle memory & latency baselines |
| `SP-14` | Live Tailscale cross-device flow (Windows PC host ↔ MacBook client ↔ phone) |

---

## 4. Return Artifacts Required to Clear macOS `Blocked`
1. `sw_vers`, `uname -m`, `rustc --version`, `node --version`, `pnpm --version`, `xcodebuild -version`
2. Exact `$OUT/startup-timings.csv` and `$OUT/platform-capabilities.json`
3. Hardware shortcut observation table (exact pass/fail for all 11 shortcuts on macOS)
4. `git status --short` after build + run
