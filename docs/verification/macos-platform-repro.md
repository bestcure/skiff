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

## 3. Consolidated MacBook & iPhone Wave 4 Verification Runbook (`SP-01..SP-14`)

> **macOS Platform Closure Update (`Awaiting Physical MacBook Re-execution`)**: MacBook Run 1 (`26.4.1` / `arm64`) failures across `SP-01`, `SP-02`, `SP-04`, `SP-05`, `SP-09`, `SP-12`, and `SP-13` have been remediated across public SHAs `2d5a5fb`, `33d7ecc`, `9b3aaad`, and `49d041e` (Tree-identical to Round 3 verified `c99446f`, `88c2390`, `5cc6e61`, `ac93713`; Codex & Claude Code R3: `PASS_WITH_CONSTRAINTS`, `0` Blocking). Run `./spikes/m0/SP-14/kit/run-macbook-wave4.sh --spike sp01,sp02,sp04,sp05,sp09,sp12,sp13` (or `--failed-only`) without re-cloning; see [`macos-physical-verification-report.md`](macos-physical-verification-report.md).
> **User Request Timing Rule**: Windows results **never** satisfy macOS or real iPhone acceptance. Existing live Windows Host pairing state stays preserved across selective reruns.
> **SP-13 Containment**: `SP-13` R6 (`99f01f2`) closed `CDX-W3R5-001..003` (`APPROVE_SP13_WINDOWS` Codex), with residual `CLD-W3R6-001` (orphan `-journal` on absent target); `run-macbook-wave4.sh` runs `sp13-recovery-posix` only as an independent POSIX compile/test probe and `SP-14` does **not** wire `SP-13` restore into normal cross-device execution.
> **Wave 4 Launcher & Boundary Notes (`CDX-W4R5-001`, `CLD-W4R5-001..002`)**: Do not pass a trailing `\` to `-DataDir` (`start-windows-host.ps1` cleans up the inner `skiff-run-*` folder automatically, leaving the empty parent `-DataDir` wrapper directory if provided). Under multi-client concurrent writes, live `events_tx` broadcast ordering remains tracked under `CDX-W4R5-001` (`M1`).

| Spike | Required macOS / iPhone Verification Scope | Est. Duration | Exact Runbook Command / Action (On Candidate `<SHA>`) |
|---|---|---|---|
| `SP-01` | POSIX Runtime (`flock`, `0600` lock/token perms, PID start-time check) | ~3 min | `cargo test --manifest-path spikes/m0/SP-01/Cargo.toml` (after POSIX module impl) |
| `SP-02` | `WKWebView` cold/warm startup (`< 500ms` warm target), 11 `Cmd+*` hardware shortcuts | ~8 min | Build & run §2 commands above + interactive key table |
| `SP-04` | `portable-pty` macOS POSIX PTY concurrency, resize, Hangul IME composition, CLI PTY | ~7 min | `cargo test --manifest-path spikes/m0/SP-04/pty-host/Cargo.toml` + Korean IME interactive input check in `xterm-harness` |
| `SP-05` | Cross-process POSIX `flock` (`<db>.writelock` & `.backup-store.lock`) | ~4 min | `cargo test --manifest-path spikes/m0/SP-05/Cargo.toml` |
| `SP-06` | Real Tailscale Direct/DERP behavior & Tailscale Funnel header rejection / loopback guard on POSIX | ~6 min | Run `SP-06` host over Tailscale HTTPS/WSS (`explicit remote mode`), verify paired access & strict origin/header checks |
| `SP-08` | macOS `sandbox-exec`/Seatbelt or container `L2`/`L3` isolation, firmlink/symlink escapes | ~6 min | `cargo test --manifest-path spikes/m0/SP-08/Cargo.toml` + POSIX symlink/Seatbelt probe |
| `SP-09` | Tauri `window.add_child` (`WKWebView`) z-order overlays, Retina scaling, fallback window | ~7 min | `pnpm --dir spikes/m0/SP-09 build && cargo build --release --features custom-protocol --manifest-path spikes/m0/SP-09/src-tauri/Cargo.toml` + `--sp09-probe` |
| `SP-12` | Apple Silicon Release idle memory (`50MB`/`200MB` targets), cold/warm startup, 100k/50-repo timings | ~10 min | `cargo run --release --manifest-path spikes/m0/SP-12/Cargo.toml -- --bench` |
| `SP-13` | POSIX `flock` & `sysctl` PID start-time identity, atomic rename over WAL (`-wal`/`-shm` consistency), reboot recovery | ~5 min | `cargo test --release --manifest-path spikes/m0/SP-13/Cargo.toml` (after POSIX lock/pid module) + forced kill & reboot probe |
| `SP-14` & `SP-07` (iPhone) | Live cross-device integration (Windows/Mac host ↔ MacBook client ↔ **real iPhone Safari/PWA** over Tailscale: TLS cert trust, PWA Home Screen install, background suspend/reconnect, virtual keyboard overlap, controller lease handoff, IME) | ~15–20 min | Run `SP-06`/`SP-14` host daemon over Tailscale HTTPS/WSS (`explicit remote mode`), pair MacBook + iPhone once via 1-time token, test offline draft/reconnect/approval/lease handoff |

### Non-Local Interactive Test Notes for User (Wave 4 Pre-Check)
1. **MacBook**: Ensure `xcode-select --install`, Rust (`rustup`), Node LTS, `pnpm`, and Playwright (`webkit` / Safari) are ready; keep Personal/Tailscale hostnames out of committed logs.
2. **Real iPhone**: Test mobile Safari (`https://<tailscale-or-local-https>`, never public internet) vs added Home Screen PWA standalone mode (`display: standalone`), verifying TLS certificate trust, background switch recovery, virtual keyboard overlap, and separating real-iPhone evidence from Desktop Chrome/Edge mobile emulation.

---

## 4. Return Artifacts Required to Clear macOS `Blocked`
1. `sw_vers`, `uname -m`, `rustc --version`, `node --version`, `pnpm --version`, `xcodebuild -version`
2. Exact `$OUT/startup-timings.csv` and `$OUT/platform-capabilities.json`
3. Hardware shortcut observation table (exact pass/fail for all 11 shortcuts on macOS)
4. `git status --short` after build + run
