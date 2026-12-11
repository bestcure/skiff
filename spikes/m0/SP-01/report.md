# SP-01 — Independent Runtime Spike Report (Round 1 Rework)

- **Spike ID**: SP-01
- **Branch**: `spike/m0-wave1` (Rework addressing `CDX-001`, `CDX-002`, `CDX-003`, `CDX-008`, `CDX-010`, `CDX-014`)
- **Environment**: Windows 11 (`10.0.26300.0`, `x86_64`), Rust `1.100.1`, Cargo `1.100.1`, MSVC `14.44.35207`
- **Verdict**: **Validated**

## 1. Objective
Verify that Skiff's background runtime runs independently of any UI process, enforces mutually exclusive OS-level runtime ownership with fail-closed lock inspection and user-only lockfile ACLs, assigns strictly monotonic event sequences with explicit buffer-truncation flags, preserves background work across UI disconnect/reconnect, and recovers safely from PID reuse and forced termination (`taskkill /F`).

## 2. Commands & Fixtures
- Fixture: Isolated Rust workspace [`spikes/m0/SP-01/`](.) (`runtime.exe`, `client.exe`), disposable lock file `tmp/sp01-runtime.lock.json` + `.exclusivelock`. All paths resolved relative to `$PSScriptRoot`.
- Commands:
  ```powershell
  . .\scripts\env-msvc.ps1
  cargo test --manifest-path .\spikes\m0\SP-01\Cargo.toml
  cargo build --release --manifest-path .\spikes\m0\SP-01\Cargo.toml
  powershell -NoProfile -ExecutionPolicy Bypass -File .\spikes\m0\SP-01\run-sp01.ps1
  ```

## 3. Expected vs Observed

| Scenario | Expected | Observed | Evidence |
|---|---|---|---|
| Unit tests (`identity_tests.rs`) | Live/dead/PID-reuse detection, concurrent `ExclusiveRuntimeLock` exclusion, user-only protected DACL (`D:P` single ACE), 11,000-event overflow monotonicity + `truncated=true` | 5/5 unit tests passed (`0.02s`) | `cargo test` output |
| Test 1: Detached Launch & Exclusive Lock | `runtime.exe --detached` acquires `LockFileEx`, writes lockfile with user-only DACL (`F`), duplicate launch exits `2` | Started PID `28596` (`ipc_addr=127.0.0.1:55049`, `instance_id=01a262b0-7bde-77db-afb7-4367b52e852a`); duplicate launch returned `ALREADY_RUNNING` exit `2`; `icacls` confirmed single user ACE | [`raw/lifecycle.log`](raw/lifecycle.log), [`raw/process-identity.json`](raw/process-identity.json) |
| Test 2: UI Close / Reopen Survival | Wrong token gets `401`; closing `client1` (`LAST_SEQ=5`) leaves PID `28596` ticking; `client2` reattaches (`after_seq=5`) and receives `seq=6..17` | `UNAUTH_CHECK_STATUS=401`; after 1.5s sleep PID `28596` alive; `client2` reattached to same `instance_id` (`ticks=14`, `retained=15`, `latest=15` -> `LAST_SEQ=17`) | [`raw/reattach.log`](raw/reattach.log) |
| Test 3: Fail-Closed on Corrupt Lockfile | Unparseable lockfile refuses start (`exit=3`) and does NOT delete lockfile | `exit=3`, `FAIL_CLOSED: lock inspect error (refusing to delete)` | [`raw/crash-restart.log`](raw/crash-restart.log) |
| Test 4: PID Reuse / Stale Lock Protection | Forged lock pointing to live shell PID (`19804`) with mismatched `process_start_time_100ns` recovers cleanly without touching shell PID | Started PID `29816` (`instance_id=01a262b0-8c0f-70f7-b581-04c70bd10a1c`); shell PID `19804` untouched | [`raw/crash-restart.log`](raw/crash-restart.log) |
| Test 5: Forced Crash & Clean Restart | `taskkill /F /PID 29816` terminates runtime; subsequent launch recovers dead-PID lock and starts new `instance_id` | `taskkill` exit `0`; restarted PID `13584` (`instance_id=01a262b0-8f16-7149-a619-9c3ba6d61a08`); cleanup killed only test-owned PIDs | [`raw/crash-restart.log`](raw/crash-restart.log) |

## 4. Technical Constraints & Observations
1. **Windows Handle Inheritance**: Detached launcher uses `Stdio::null()` and `DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP`; test harnesses read redirected output files with `FileShare.ReadWrite` so parent exit detection does not contend with child handle release.
2. **Exclusive Lock + Identity Check**: Using OS-level `LockFileEx` (`LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY`) eliminates the check-then-publish race, while `(pid, GetProcessTimes)` protects against PID reuse after crashes/reboots.
3. **User-Only DACL**: Token-bearing lockfiles must explicitly apply a protected user-only DACL (`D:P(A;;FA;;;<USER_SID>)`) rather than relying on parent folder inheritance.
4. **Non-Windows Platforms**: macOS/Linux OS lock (`flock`) and process start-time probes remain unverified on those OSes.
