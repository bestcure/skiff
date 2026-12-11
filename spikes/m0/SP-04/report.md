# SP-04 — ConPTY / xterm.js / CLI PTY Spike Report

- **Spike ID**: SP-04
- **Branch / Worktree**: `spike/m0-wave2` (`.orchestration/worktrees/wave2`, isolated from Track A)
- **Environment**: Windows 11 (`x86_64`), Rust `1.100.1`, `portable-pty 0.8.1`, Vite `6.4.6`, `@xterm/xterm 5.5.0`, `@xterm/addon-fit 0.10.0`, `@xterm/addon-webgl 0.18.0`, Microsoft Edge `158.0.4370.61`
- **Verdict**: **Validated with Constraints** (Real ConPTY multi-pane, Korean UTF-8/ANSI, dynamic resize, detach/reattach, exclusive control lease/revoke, `@xterm/xterm` WebGL rendering, and real interactive CLI ConPTY probes verified on Windows; macOS/Linux POSIX PTY adapters and long-turn interactive TUI input automation remain to be verified in M1/M4/macOS)

## 1. Objective
Compare terminal/PTY adapter candidates, validate Windows ConPTY concurrency, ANSI/Korean UTF-8 rendering, dynamic resize, bounded ring-buffer scrollback, UI detach/reattach without process termination, remote observe-vs-control exclusive leases, `@xterm/xterm` + `FitAddon` + `WebglAddon`, and test whether the installed `claude`, `codex`, and `agy` CLIs boot and respond under genuine ConPTY (resolving `SP-03`'s `TERM=dumb` / non-TTY pipe blind spot).

## 2. Commands & Fixtures
- Host crate: [`pty-host/`](pty-host/) (`Cargo.toml`, `src/lib.rs`, `src/main.rs`, `tests/conpty_tests.rs`)
- Frontend harness: [`xterm-harness/`](xterm-harness/) (`index.html`, `src/main.ts`, `verify-xterm.mjs`)
- Executed commands:
  ```powershell
  . .\scripts\env-msvc.ps1
  cargo test --manifest-path .\spikes\m0\SP-04\pty-host\Cargo.toml
  cargo run --release --manifest-path .\spikes\m0\SP-04\pty-host\Cargo.toml -- --probe-clis .\spikes\m0\SP-04\raw\conpty-cli-probes.json
  pnpm --dir .\spikes\m0\SP-04\xterm-harness install
  pnpm --dir .\spikes\m0\SP-04\xterm-harness build
  node .\spikes\m0\SP-04\xterm-harness\verify-xterm.mjs
  ```

## 3. Adapter Comparison

| Candidate | Architecture | Multi-Pane / Detach / Lease Fit | Observed Trade-off |
|---|---|---|---|
| **`portable-pty` (ConPTY) + custom Rust ring host** | Embedded in Skiff runtime (`sp04-pty-host` model), OS ConPTY / POSIX PTY unified crate | High: direct `Arc<Mutex>` chunk seq log, remote lease gate before `master.write()`, zero Node native addon build step | Requires `Box<dyn MasterPty + Send>` / blocking read thread pool; verified `3/3` tests on Windows |
| `conpty` crate (Windows-only) | Thin Win32 `CreatePseudoConsole` wrapper | Medium: Windows-only, requires separate `nix`/`pty` implementation on macOS/Linux | Rejected as primary because macOS (`M3`) needs single cross-platform trait |
| `node-pty` (Node/Electron ecosystem) | Native C++ N-API module | Low for Skiff runtime: Skiff daemon is Rust (SP-01); coupling PTY to Node breaks UI-close survival | Not selected |
| Standalone Herdr PTY wrapper pattern | External helper process | Architectural reference only (keep PTY ownership in Skiff independent runtime daemon) | Skiff keeps runtime-owned PTY + typed WebSocket stream |

## 4. Expected vs Observed

| Test / Probe | Expected | Observed | Evidence |
|---|---|---|---|
| 4 Concurrent ConPTY Panes + Korean UTF-8 + ANSI SGR | 4 concurrent `cmd.exe` ConPTY sessions emit `\x1b[32mPANE_X_한글테스트` | Passed (`3/3` in `1.74s`; ANSI + Korean UTF-8 verified across all 4 panes) | [`raw/pty-host-tests.log`](raw/pty-host-tests.log) |
| Dynamic Resize, Detach/Reattach & Remote Control Lease/Revoke | Resize `80x24 -> 110x35` reflected by PowerShell `RawUI.WindowSize`; unauthorized writer rejected; detach keeps process alive and reattach replays missed `WHILE_DETACHED_TOKEN_88`; revoke blocks prior controller | Passed (`conpty_dynamic_resize_detach_reattach_and_remote_lease_revoke`) | [`raw/pty-host-tests.log`](raw/pty-host-tests.log) |
| Bounded Ring-Buffer Overflow | 2KB cap bounds live memory on 120-line burst while incrementing `dropped_bytes` explicitly | Passed (`ring_buffer_scrollback_bounds_memory_on_high_volume_output`) | [`raw/pty-host-tests.log`](raw/pty-host-tests.log) |
| Installed CLI Real ConPTY Probes (`claude`, `codex`, `agy`) | All 3 CLIs boot cleanly inside `TERM=xterm-256color` ConPTY without `TERM=dumb` refusal, accept `100x30` resize, emit live ANSI bytes, and terminate cleanly | Passed (`claude`: `3,383` bytes ANSI; `codex`: `6,249` bytes ANSI alt-screen `\x1b[?1049h`; `agy`: `2,427` bytes ANSI; all `resize_accepted=true`, redacted) | [`raw/conpty-cli-probes.json`](raw/conpty-cli-probes.json) |
| `@xterm/xterm` + `FitAddon` + `WebglAddon` (Edge `158`) | Renders Lavender palette, ANSI + Korean text, activates WebGL (with `onContextLoss` DOM fallback), updates grid on `FitAddon.fit()` | Passed (`webglActive: true`, `115x28 -> 135x32`, Korean text read back cleanly) | [`raw/xterm-harness.json`](raw/xterm-harness.json) |

## 5. Technical Constraints & Limitations
1. Windows ConPTY translates terminal state updates into VT escape sequences; exact byte-for-byte replay on late reattach requires storing serialized VT chunks + screen size metadata rather than expecting deterministic redraw without resize synchronization.
2. Live `claude --no-session-persistence` exited with error when invoked interactively without `-p` (`--no-session-persistence only works with --print`); interactive ConPTY runs must omit `-p`-only flags.
3. POSIX `portable-pty` behavior on macOS and interactive Korean IME composition across Desktop Tauri WebView2 / mobile Safari remain to be verified on target devices.
