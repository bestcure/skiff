# SP-01 — Independent Runtime Spike Report (Round 4 Rework)

- **Spike ID**: SP-01
- **Provenance & Code Commit Policy**: Verified on `2026-12-11` (`spike/m0-wave1`); source/raw hashes and Candidate Code Commit vs Report Archive Commit separation are recorded in [`../provenance-manifest.json`](../provenance-manifest.json).
- **Branch**: `spike/m0-wave1` (Rework Round 4 addressing `CDX-014`, `CLD-018`)
- **Environment**: Windows 11 (`10.0.26300.0`, `x86_64`), Rust `1.100.1`, Cargo `1.100.1`, MSVC `14.44.35207`
- **Verdict**: **Validated with Constraints** (Windows-verified; non-Windows POSIX helpers remain unimplemented stubs)

## 1. Objective
Verify that Skiff's background runtime runs independently of any UI process (closing caller stdout/stderr pipe EOF promptly on detached launcher exit), enforces mutually exclusive OS-level runtime ownership with fail-closed lock inspection, creates unpredictable temporary lockfiles using `CREATE_NEW` + creation-time user-only DACLs before writing secret bytes, redacts bearer tokens from `Debug` output, assigns strictly monotonic event sequences with explicit buffer-truncation flags, emits consistent JSON output across exit-`2` lock contention branches, supports external verifier output directories (`-RawDir`, `-TmpDir`), and recovers safely from PID reuse and forced termination (`taskkill /F`).

## 2. Commands & Fixtures
- Fixture: Isolated Rust workspace [`spikes/m0/SP-01/`](.) (`runtime.exe`, `client.exe`), disposable lock file `.exclusivelock` + `.lock.json`. All paths resolved relative to `$PSScriptRoot`.
- Commands executed in this run:
  ```powershell
  . .\scripts\env-msvc.ps1
  cargo test --manifest-path .\spikes\m0\SP-01\Cargo.toml
  cargo build --release --manifest-path .\spikes\m0\SP-01\Cargo.toml
  # Tracked evidence capture:
  powershell -NoProfile -ExecutionPolicy Bypass -File .\spikes\m0\SP-01\run-sp01.ps1
  # External verifier execution (zero tracked file mutations, CLD-018):
  powershell -NoProfile -ExecutionPolicy Bypass -File .\spikes\m0\SP-01\run-sp01.ps1 -RawDir "$env:TEMP\sp01-ext-raw" -TmpDir "$env:TEMP\sp01-ext-tmp"
  ```

## 3. Expected vs Observed

| Scenario | Expected | Observed | Evidence |
|---|---|---|---|
| Unit tests (`identity_tests.rs`) | Live/dead/PID-reuse detection, concurrent `ExclusiveRuntimeLock` exclusion, `CREATE_NEW` user-only protected DACL rejection of pre-existing temp files (`CDX-010`), `RuntimeLockRecord` `Debug` token redaction, detached launcher piped-stdout EOF while daemon survives (`CLD-011`), 11,000-event overflow monotonicity + `truncated=true` | Passed (`8 passed; 0 failed` in `0.20s`; 0 compiler warnings) | [`raw/unit-tests.log`](raw/unit-tests.log) |
| Test 1: Detached Launch & Exclusive Lock | `runtime.exe --detached` acquires `LockFileEx`, creates `<lock>.tmp.<pid>.<uuid>` via `CreateFileW` (`CREATE_NEW`) + `SECURITY_ATTRIBUTES` (`D:P(A;;FA;;;<SID>)`) before writing `auth_token`, duplicate launch exits `2` with JSON stdout | Started PID `32224` (`ipc_addr=127.0.0.1:64718`, `instance_id=01a262ef-d0cf-76c6-814f-32e015fd4dfe`); duplicate launch returned `ALREADY_RUNNING` exit `2`; `icacls` confirmed single user ACE | [`raw/lifecycle.log`](raw/lifecycle.log), [`raw/process-identity.json`](raw/process-identity.json) |
| Test 2: UI Close / Reopen Survival | Wrong token gets `401`; closing `client1` (`LAST_SEQ=22`) leaves PID `32224` ticking; `client2` reattaches (`after_seq=22`) and receives `seq=23..33` | `UNAUTH_CHECK_STATUS=401`; after 1.5s sleep PID `32224` alive; `client2` reattached to same `instance_id` (`ticks=31`, `retained=32`, `latest=32` -> `EVENT seq=23..33`, `LAST_SEQ=33`) | [`raw/reattach.log`](raw/reattach.log) |
| Test 3: Fail-Closed on Corrupt Lockfile | Unparseable lockfile refuses start (`exit=3`) and preserves lockfile | `exit=3`, `FAIL_CLOSED: lock inspect error (refusing to delete): key must be a string at line 1 column 2` | [`raw/crash-restart.log`](raw/crash-restart.log) |
| Test 4: PID Reuse / Stale Lock Protection | Forged lock pointing to live shell PID (`37444`) with mismatched `process_start_time_100ns` recovers cleanly without touching shell PID | Started PID `33096` (`instance_id=01a262ef-ee41-73e7-8938-567ecc627f3f`); shell PID `37444` untouched | [`raw/crash-restart.log`](raw/crash-restart.log) |
| Test 5: Forced Crash & Clean Restart | `taskkill /F /PID 33096` terminates runtime; subsequent launch recovers dead-PID lock and starts new `instance_id` | `taskkill` exit `0`; restarted PID `6892` (`instance_id=01a262ef-f183-7655-8852-905f3e647770`); cleanup killed only test-owned PIDs | [`raw/crash-restart.log`](raw/crash-restart.log) |
| External Output Portability (`-RawDir`, `CLD-018`) | Running `run-sp01.ps1 -RawDir ... -TmpDir ...` exits `0` writing all 4 evidence files externally without modifying tracked `raw/` | Passed (`SP-01 ALL SCENARIOS PASSED`, wrote 4 files externally, tracked `raw/` lifecycle/reattach/crash/identity files untouched) | [`run-sp01.ps1`](run-sp01.ps1) |

## 4. Technical Constraints, Fail-Closed Recovery & Non-Windows Status
1. **Creation-Time `CREATE_NEW` Protected DACL & Token Redaction (`CDX-010`)**: Windows writes unpredictable `<lock>.tmp.<pid>.<uuid>` temp files using `CreateFileW(..., CREATE_NEW, ...)` + `SECURITY_ATTRIBUTES` (`D:P(A;;FA;;;<USER_SID>)`, zero sharing) so pre-existing permissive files are rejected rather than opened (`AlreadyExists`), preventing secret exposure before DACL enforcement; `RuntimeLockRecord` implements manual `Debug` redacting `auth_token` to `<REDACTED>`.
2. **Detached Pipe EOF Isolation (`CLD-011`)**: `spawn_detached_child` clears `HANDLE_FLAG_INHERIT` on `stdin`/`stdout`/`stderr` handles via `SetHandleInformation` before `cmd.spawn()` so callers capturing stdout/stderr pipes via `wait_with_output()` receive immediate EOF when the launcher exits while the detached runtime stays alive.
3. **Fail-Closed Recovery Procedure (`exit=3`)**: When `inspect_lock` fails due to corrupt JSON or an unopenable system/elevated PID (`ERROR_ACCESS_DENIED` / OS error 5, e.g. forged PID `4`), the runtime fails closed (`exit=3`) and preserves the lockfile. Operator recovery: verify no legitimate Skiff `runtime` process is running for that workspace, inspect/archive the corrupt lockfile if needed, and manually remove `.lock.json` before relaunch.
4. **Structured Contention Output (`exit=2`)**: Concurrent `AlreadyLocked` launches emit JSON on stdout (`ALREADY_RUNNING` when lock metadata is readable, or `ALREADY_LOCKED` before publication completes) so callers can parse JSON reliably on every exit `2`.
5. **Non-Windows Platform Constraint**: `#[cfg(not(windows))]` implementations in `spikes/m0/SP-01/src/lib.rs` (`ExclusiveRuntimeLock::try_acquire`, `apply_user_only_acl`, `query_process_start_time_100ns`) are currently unimplemented stubs (`Ok(())` / `Ok(None)`). Real POSIX `flock`, `0600` mode, and process start-time verification remain to be implemented and tested on macOS/Linux.
