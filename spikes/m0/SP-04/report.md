# SP-04 — ConPTY / xterm.js / CLI PTY Spike Report

- **Spike ID**: SP-04
- **Branch / Worktree**: `spike/m0-wave2` (`.orchestration/worktrees/wave2`, isolated from Track A)
- **Environment**: Windows 11 (`x86_64`), Rust `1.100.1`, `portable-pty 0.8.1`, Vite `6.4.6`, `@xterm/xterm 5.5.0`, `@xterm/addon-fit 0.10.0`, `@xterm/addon-webgl 0.18.0`, Microsoft Edge `158.0.4370.61`
- **Verdict**: **Validated with Constraints** (Real ConPTY multi-pane, incremental streaming UTF-8 Korean/ANSI decoding, dynamic resize, detach/reattach with explicit `truncated` flag + `raw_bytes`, authorized `revoke_control_lease`, natural exit + `KillOnCloseJob` grandchild termination, `@xterm/xterm` WebGL rendering, and real CLI ConPTY startup ANSI + resize IPC verified on Windows; full interactive TUI prompt loops, Korean IME composition, UI-close runtime survival, and macOS/Linux POSIX PTY adapters remain to be verified)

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
| **`portable-pty` (ConPTY) + custom Rust ring host** | Embedded in Skiff runtime (`sp04-pty-host` model), OS ConPTY / POSIX PTY unified crate + Win32 `PaneJobObject` | High: fail-closed `PaneJobObject::create_and_assign`, persistent `RingStreamBuffer` UTF-8 state across snapshots, tail retention on oversized chunks, authorized `revoke_control_lease`, zero Node native addon step | `portable-pty` assigns Job immediately post-spawn (M1 `CreatePseudoConsole` + `CREATE_SUSPENDED` eliminates even microsecond window); verified `5/5` tests on Windows |
| `conpty` crate (Windows-only) | Thin Win32 `CreatePseudoConsole` wrapper | Medium: Windows-only, requires separate `nix`/`pty` implementation on macOS/Linux | Rejected as primary because macOS (`M3`) needs single cross-platform trait |
| `node-pty` (Node/Electron ecosystem) | Native C++ N-API module | Low for Skiff runtime: Skiff daemon is Rust (SP-01); coupling PTY to Node breaks UI-close survival | Not selected |
| Standalone Herdr PTY wrapper pattern | External helper process | Architectural reference only (keep PTY ownership in Skiff independent runtime daemon) | Skiff keeps runtime-owned PTY + typed WebSocket stream |

## 4. Expected vs Observed

| Test / Probe | Expected | Observed | Evidence |
|---|---|---|---|
| 4 Concurrent ConPTY Panes + Persistent Cross-Snapshot Hangul Decoding | 4 concurrent `cmd.exe` ConPTY sessions emit `\x1b[32mPANE_X_한글테스트`; consecutive cursor snapshots spanning `[0xED, 0x95]` + `[0x9C]` reconstruct `"한"` with zero `U+FFFD` | Passed (`5/5` in `1.91s`; consecutive cursor snapshot Hangul continuity verified) | [`raw/pty-host-tests.log`](raw/pty-host-tests.log) |
| Dynamic Resize, Detach/Reattach & Authorized Lease Revoke | Resize `80x24 -> 110x35` reflected by PowerShell `RawUI.WindowSize`; unauthorized writer/revoker rejected; detach keeps process alive and reattach replays missed `DETACH_TOKEN_88`; authorized revoke transfers control | Passed (`conpty_dynamic_resize_detach_reattach_and_remote_lease_revoke`) | [`raw/pty-host-tests.log`](raw/pty-host-tests.log) |
| Bounded Ring-Buffer Overflow & Oversized Chunk Tail Retention | 2KB cap bounds live memory on 120-line burst (`truncated=true`); single 4KB read into 2KB buffer retains bounded 2KB tail, sets `dropped_bytes=2048` and `truncated=true` | Passed (`ring_buffer_scrollback_bounds_memory_and_reports_truncation`, `consecutive_snapshots_preserve_split_hangul_and_oversized_chunk_truncates`) | [`raw/pty-host-tests.log`](raw/pty-host-tests.log) |
| Fail-Closed Job, Exited-Parent Grandchild Kill & Natural Exit | Invalid PID fails Job creation closed; natural exit flips `exited=true`; if parent exits first while sleeping PowerShell grandchild lives, `kill_pane` drops `PaneJobObject` and kills grandchild cleanly | Passed (`job_fail_closed_exited_parent_grandchild_cleanup_and_natural_exit`) | [`raw/pty-host-tests.log`](raw/pty-host-tests.log) |
| Installed CLI Real ConPTY Smoke Probes (`claude`, `codex`, `agy`) | All 3 CLIs boot inside `TERM=xterm-256color` ConPTY, accept `100x30` resize IPC, emit live ANSI bytes, and terminate with `process_tree_kill_ok=true` (scope strictly limited to startup ANSI & resize IPC) | Passed (`claude`: `3,383B`; `codex`: `6,192B`; `agy`: `2,763B`; all `resize_accepted=true` and `process_tree_kill_ok=true`, redacted) | [`raw/conpty-cli-probes.json`](raw/conpty-cli-probes.json) |
| `@xterm/xterm` + `FitAddon` + `WebglAddon` (Edge `158`) | Renders Lavender palette, ANSI + Korean UTF-8 output (separate from IME input), activates WebGL (with `onContextLoss` DOM fallback), updates grid on `FitAddon.fit()` | Passed (`webglActive: true`, `115x28 -> 135x32`, Korean UTF-8 output read back cleanly; Korean IME composition deferred to M1/M4 focus tests) | [`raw/xterm-harness.json`](raw/xterm-harness.json) |

## 5. Technical Constraints & Limitations
1. Windows ConPTY translates terminal state updates into VT escape sequences; exact byte-for-byte replay on late reattach requires storing serialized VT chunks + screen size metadata rather than expecting deterministic redraw without resize synchronization.
2. Live `claude --no-session-persistence` exited with error when invoked interactively without `-p` (`--no-session-persistence only works with --print`); interactive ConPTY runs must omit `-p`-only flags.
3. This Wave 2 spike validates ConPTY **startup ANSI emission, resize IPC, streaming UTF-8 output decoding, detach/reattach ring buffer, and process-tree kill (`5/5` tests)**; full long-turn interactive TUI keyboard/prompt roundtrips, interactive Korean IME composition across Desktop WebView2 / mobile Safari, long-run RSS soak limits, and macOS/Linux POSIX PTY parity remain outside this smoke probe and must be tested in M1/M4 and on macOS hardware.
