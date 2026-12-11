# SP-01 — Independent Runtime Spike Report (Round 2 Rework)

- **Spike ID**: SP-01
- **Branch**: `spike/m0-wave1` (Rework Round 2 addressing `CDX-010`/`CLD-006`, `CDX-014`, `CLD-004`, `CLD-005`, `CLD-009`, `CLD-010`)
- **Environment**: Windows 11 (`10.0.26300.0`, `x86_64`), Rust `1.100.1`, Cargo `1.100.1`, MSVC `14.44.35207`
- **Verdict**: **Validated with Constraints** (Windows-verified; non-Windows POSIX helpers remain unimplemented stubs)

## 1. Objective
Verify that Skiff's background runtime runs independently of any UI process, enforces mutually exclusive OS-level runtime ownership with fail-closed lock inspection, applies user-only DACLs at file creation time before writing auth tokens, redacts bearer tokens from `Debug` output, assigns strictly monotonic event sequences with explicit buffer-truncation flags, emits consistent JSON output across exit-`2` lock contention branches, and recovers safely from PID reuse and forced termination (`taskkill /F`).

## 2. Commands & Fixtures
- Fixture: Isolated Rust workspace [`spikes/m0/SP-01/`](.) (`runtime.exe`, `client.exe`), disposable lock file `tmp/sp01-runtime.lock.json` + `.exclusivelock`. All paths resolved relative to `$PSScriptRoot`.
- Commands executed in this run:
  ```powershell
  . .\scripts\env-msvc.ps1
  cargo test --manifest-path .\spikes\m0\SP-01\Cargo.toml
  cargo build --release --manifest-path .\spikes\m0\SP-01\Cargo.toml
  powershell -NoProfile -ExecutionPolicy Bypass -File .\spikes\m0\SP-01\run-sp01.ps1
  ```

## 3. Expected vs Observed

| Scenario | Expected | Observed | Evidence |
|---|---|---|---|
| Unit tests (`identity_tests.rs`) | Live/dead/PID-reuse detection, concurrent `ExclusiveRuntimeLock` exclusion, creation-time user-only protected DACL (`D:P` single ACE), `RuntimeLockRecord` `Debug` token redaction, 11,000-event overflow monotonicity + `truncated=true` | Passed (`6 passed; 0 failed` in `0.04s`; 0 compiler warnings) | [`raw/unit-tests.log`](raw/unit-tests.log) |
| Test 1: Detached Launch & Exclusive Lock | `runtime.exe --detached` acquires `LockFileEx`, creates temp lockfile via `CreateFileW` + `SECURITY_ATTRIBUTES` (`D:P(A;;FA;;;<SID>)`) before writing `auth_token`, duplicate launch exits `2` with JSON stdout | Started PID `35016` (`ipc_addr=127.0.0.1:54128`, `instance_id=01a262d4-3334-756b-823f-3a70a221eb39`); duplicate launch returned `ALREADY_RUNNING` exit `2`; `icacls` confirmed single user ACE | [`raw/lifecycle.log`](raw/lifecycle.log), [`raw/process-identity.json`](raw/process-identity.json) |
| Test 2: UI Close / Reopen Survival | Wrong token gets `401`; closing `client1` (`LAST_SEQ=8`) leaves PID `35016` ticking; `client2` reattaches (`after_seq=8`) and receives `seq=9..20` | `UNAUTH_CHECK_STATUS=401`; after 1.5s sleep PID `35016` alive; `client2` reattached to same `instance_id` (`ticks=17`, `retained=18`, `latest=18` -> `EVENT seq=9..20`, `LAST_SEQ=20`) | [`raw/reattach.log`](raw/reattach.log) |
| Test 3: Fail-Closed on Corrupt Lockfile | Unparseable lockfile refuses start (`exit=3`) and preserves lockfile | `exit=3`, `FAIL_CLOSED: lock inspect error (refusing to delete): key must be a string at line 1 column 2` | [`raw/crash-restart.log`](raw/crash-restart.log) |
| Test 4: PID Reuse / Stale Lock Protection | Forged lock pointing to live shell PID (`34204`) with mismatched `process_start_time_100ns` recovers cleanly without touching shell PID | Started PID `25648` (`instance_id=01a262d4-45d0-7764-9e1b-a5685183d54f`); shell PID `34204` untouched | [`raw/crash-restart.log`](raw/crash-restart.log) |
| Test 5: Forced Crash & Clean Restart | `taskkill /F /PID 25648` terminates runtime; subsequent launch recovers dead-PID lock and starts new `instance_id` | `taskkill` exit `0`; restarted PID `30328` (`instance_id=01a262d4-4930-73a9-8f92-fbb507a27e37`); cleanup killed only test-owned PIDs | [`raw/crash-restart.log`](raw/crash-restart.log) |

## 4. Technical Constraints, Fail-Closed Recovery & Non-Windows Status
1. **Creation-Time Protected DACL & Token Redaction**: Windows writes temp lockfiles using `CreateFileW` with `SECURITY_ATTRIBUTES` (`D:P(A;;FA;;;<USER_SID>)`, zero sharing) before writing `auth_token` bytes, cleaning up temp files on any error. `RuntimeLockRecord` implements manual `Debug` printing `<REDACTED>` for `auth_token`.
2. **Fail-Closed Recovery Procedure (`exit=3`)**: When `inspect_lock` fails due to corrupt JSON or an unopenable system/elevated PID (`ERROR_ACCESS_DENIED` / OS error 5, e.g. forged PID `4`), the runtime fails closed (`exit=3`) and preserves the lockfile. Operator recovery: verify no legitimate Skiff `runtime` process is running for that workspace, inspect or archive the corrupt lockfile for diagnostics, then manually remove the corrupt `.lock.json` file before restarting the runtime.
3. **Structured Contention Output (`exit=2`)**: Concurrent `AlreadyLocked` launches emit JSON on stdout (`ALREADY_RUNNING` when lock metadata is readable, or `ALREADY_LOCKED` before publication completes) so callers can parse JSON reliably on every exit `2`.
4. **Non-Windows Platform Constraint**: `#[cfg(not(windows))]` implementations in `spikes/m0/SP-01/src/lib.rs` (`ExclusiveRuntimeLock::try_acquire`, `apply_user_only_acl`, `write_file_with_user_only_dacl`, `query_process_start_time_100ns`) are currently unimplemented stubs (`Ok(())` / `Ok(None)`). Real POSIX `flock`, `0600` (`OpenOptionsExt::mode`), and process start-time verification remain to be implemented and tested on macOS/Linux.
