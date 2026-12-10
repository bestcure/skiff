# SP-01 — Independent Runtime Spike Report

- **Spike ID**: SP-01
- **Branch**: `spike/m0-wave1` (base `d23f7e8`)
- **Environment**: Windows 11 (`10.0.26300.0`, `x86_64`), Rust `1.100.1`, Cargo `1.100.1`, MSVC `14.44.35207`
- **Verdict**: **Validated**

## 1. Objective
Verify that Skiff's background runtime runs independently of any UI process, enforces single-instance locking with PID-reuse protection, preserves background work and event history across UI disconnect/reconnect, and recovers cleanly from forced termination (`taskkill /F`).

## 2. Commands & Fixtures
- Fixture: Isolated Rust workspace [`spikes/m0/SP-01/`](.) (`runtime.exe`, `client.exe`), temporary lock file `tmp/sp01-runtime.lock.json` (disposable, cleaned up).
- Commands:
  ```powershell
  . <REPO_ROOT>\scripts\env-msvc.ps1
  cargo test --manifest-path <REPO_ROOT>\spikes\m0\SP-01\Cargo.toml
  cargo build --release --manifest-path <REPO_ROOT>\spikes\m0\SP-01\Cargo.toml
  powershell -NoProfile -ExecutionPolicy Bypass -File <REPO_ROOT>\spikes\m0\SP-01\run-sp01.ps1
  ```

## 3. Expected vs Observed

| Scenario | Expected | Observed | Evidence |
|---|---|---|---|
| Unit tests (`identity_tests.rs`) | Detect live process, dead PID, and forged PID-reuse start time mismatch | 2/2 unit tests passed (`0.08s`) | `cargo test` output |
| Test 1: Detached Launch & Single-Instance Lock | `runtime.exe --detached` starts background process, writes PID + Win32 `GetProcessTimes` + UUIDv7 `runtime_instance_id` + localhost IPC + bearer token; duplicate launch exits `2` | Started PID `19140`, `process_start_time_100ns=134413719078729000`, `ipc_addr=127.0.0.1:61643`; duplicate launch returned `ALREADY_RUNNING` with exit `2` | [`raw/lifecycle.log`](raw/lifecycle.log), [`raw/process-identity.json`](raw/process-identity.json) |
| Test 2: UI Close / Reopen Survival & Auth Check | Unauthorized request returns `401`; closing `client1` keeps PID `19140` and background worker ticking; `client2` reattaches after `seq=16` with same `runtime_instance_id` and receives missed events | `UNAUTH_CHECK_STATUS=401`; `client1` saw `LAST_SEQ=16`; after 1.5s UI close `client2` reattached to same `instance_id` (`ticks=25`, `events=26`) and fetched `seq=17..27` | [`raw/reattach.log`](raw/reattach.log) |
| Test 3: PID Reuse / Stale Lock Protection | Forged lock pointing to live unrelated shell PID (`19728`) with mismatched `process_start_time_100ns` is detected without killing unrelated process | Logged `RECOVERED_STALE_LOCK: reason=pid_reused pid=19728`, left shell PID untouched, started PID `18112` | [`raw/crash-restart.log`](raw/crash-restart.log) |
| Test 4: Forced Crash & Clean Restart | `taskkill /F /PID 18112` terminates runtime abruptly; subsequent launch detects dead PID, cleans stale lock, starts new `runtime_instance_id` | `taskkill` exit `0`; restart logged `RECOVERED_STALE_LOCK: reason=dead_pid old_pid=18112` and started new PID `26448` | [`raw/crash-restart.log`](raw/crash-restart.log) |

## 4. Technical Constraints & Observations
1. **Windows Handle Inheritance Trap**: When invoking `runtime.exe --detached` inside PowerShell pipelines (`& exe 2>&1 | Out-String`) or `Start-Process -Wait`, Windows inherits pipe/job handles into the detached child unless handles are explicitly uninherited or waited only on the launcher PID (`WaitForExit` on `Process.Handle`). Production launcher must avoid passing inheritable stdout/stderr pipes to detached background daemons.
2. **UTF-8 BOM Tolerance**: Lock/state JSON readers should strip optional UTF-8 BOM (`\u{feff}`) because Windows tools may emit BOMs.
3. **Process Identity**: `(pid, process_start_time_100ns)` via `GetProcessTimes` reliably prevents OS PID-reuse false positives on Windows.

## 5. Alternatives Considered
- **Windows Named Pipes vs Loopback HTTP/Axum**: Loopback TCP (`127.0.0.1:0`) + per-instance Bearer token + Axum worked immediately and shares the exact contract model needed for remote HTTPS/WSS (`02-architecture.md`). Named Pipes remain an optional local transport enhancement in M1+.
- **PID-only lockfile vs Start-time + Instance UUIDv7**: PID-only fails under PID reuse; `(pid, start_time)` + UUIDv7 is mandatory.
