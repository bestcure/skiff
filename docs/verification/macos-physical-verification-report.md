# M0 macOS Physical Verification & Remediation Report (`Awaiting Physical MacBook Re-execution`)

- **Verification Track**: M0 Wave 4 Physical Readiness & macOS Platform Closure
- **MacBook Baseline Hardware Profile (Run 1 — Sanitized)**:
  - OS: `macOS 26.4.1` (`arm64` / Apple Silicon)
  - Toolchain observed present & unmodified: Xcode (Installed), Rust `1.95.0`, Cargo `1.95.0`, Node.js `25.9.0`, `pnpm 11.0.8`, Python `3.9.6`, Git `2.50.1`, Tailscale (Installed / Online), Missing Tools: `None`
- **Current Hardware Status**: **`Blocked / Awaiting Physical MacBook Re-execution`**
  *(All 7 MacBook Run 1 failures have been code-remediated, Windows-regressed, and independently reviewed through Round 3 across verified Tree SHAs matching public branches `2d5a5fb`, `33d7ecc`, `9b3aaad`, and `49d041e`; physical Apple Silicon execution remains required before claiming macOS PASS.)*

---

## 1. MacBook Run 1 Baseline Observations (`26.4.1` / `arm64`)

| Spike / Probe | MacBook Run 1 Outcome | Observed Root Cause |
|---|---|---|
| `SP-01` | **FAIL (`4/6`)** | `detects_live_self_and_pid_reuse_mismatch` (`self exists` stub `Ok(None)`) & `exclusive_lock_prevents_concurrent_owners` (missing POSIX lock implementation) |
| `SP-02` | **FAIL** | `[ERR_PNPM_IGNORED_BUILDS] Ignored build scripts: esbuild@0.25.12` under `pnpm 11.0.8` strict dependency build policy |
| `SP-04` | **FAIL (`E0432`)** | Unconditional `use sp04_pty_host::PaneJobObject` import in `tests/conpty_tests.rs` |
| `SP-05` | **FAIL (`11/12`)** | `second_open_on_same_db_is_rejected_and_unlocked_after_close` (`/var` vs `/private/var` canonicalization mismatch before DB file creation + missing kernel `flock`) |
| `SP-08` | **PASS (`2/2`, limited scope)** | Passed minimal probe only; **formal `SP-08` stays `REWORK_REQUIRED`**, real-agent `L2`/`L3` = `Not Verified`, unattended `Autonomous`/`Custom` = `Denied` |
| `SP-09` | **FAIL** | `[ERR_PNPM_IGNORED_BUILDS] Ignored build scripts: esbuild@0.25.12` under `pnpm 11.0.8` |
| `SP-12` | **FAIL (`E0425`)** | `sample_process_by_pid` gated under `#[cfg(windows)]` with no macOS sampler |
| `SP-13` | **FAIL (`4/5`)** | `multi_process_ui_close_exclusive_lock_contention_and_pid_reuse_defense` (`ONLY ONE runtime process may hold exclusive lock!` from fixed `350ms` sleep + missing POSIX start-time check) |
| `SP-14` HTTPS Probe | **PASS (Single Probe Only)** | `tls_pin_enforced_per_connection: true`, Device Pairing: `Success`, Keep-Alive RTT: `6.291ms`, ADE Processing: `78μs`, Remote Command: `Applied` (`sequence: 1`, `duplicate: false`). **Direct/DERP mapping unconfirmed**; does NOT imply full cross-device clearance. |

---

## 2. Remediations Implemented & Candidate SHAs

| Track | Spike(s) | Branch / Public SHA *(Pre-cleanup SHA, Same Tree)* | Key Changes & Independent Verification | macOS Runtime Status |
|---|---|---|---|---|
| **Track A** | `SP-01`, `SP-05`, `SP-13` | `spike/m0-wave1` @ `2d5a5fb` *(`c99446f`)*<br>`spike/m0-wave3` @ `9b3aaad` *(`5cc6e61`)* | `libc::proc_pidinfo(PROC_PIDTBSDINFO)` w/ `SZOMB = 5` start-time identity; canonical parent directory resolution before nonexistent lock/DB creation; leaf symlink DB rejection (`symlink_metadata`); `libc::flock(LOCK_EX \| LOCK_NB)` + in-process `HashSet` + `O_NOFOLLOW` + checked `libc::fchmod(fd, 0o600)`; `8s` bounded poll in `SP-13` contention test (`CLD-W3R6-001` untouched) | **`Awaiting Physical MacBook Re-execution`** *(Windows R3: `SP-01` `8/8`, R2: `SP-05` `12/12`, `SP-13` `5/5`, `0` warn)* |
| **Track B** | `SP-02`, `SP-09` | `spike/m0-wave1` @ `2d5a5fb` *(`c99446f`)*<br>`spike/m0-wave2` @ `33d7ecc` *(`88c2390`)* | Project-local `pnpm-workspace.yaml` (`packages: ['.']`, `allowBuilds: { esbuild: true }`); no wildcard build allowance, no `pnpm-lock.yaml` diff, no global pnpm mutation | **`Awaiting Physical MacBook Re-execution`** *(Windows R2 `pnpm 10.33.0`: `install --frozen-lockfile && build` passed)* |
| **Track C** | `SP-04` | `spike/m0-wave2` @ `33d7ecc` *(`88c2390`)* | Windows `PaneJobObject`/ConPTY gated to `#[cfg(windows)]`; `PosixProcessGroup` tracks `(pgid, sid)`, fails closed on `getpgid`/`getsid` negative/`ESRCH` and non-isolated caller PID, enumerates session members (`proc_listallpids`/`getsid` on macOS, `/proc` on Linux) + distinct PGIDs for `SIGTERM -> 150ms -> SIGKILL` (`CLD-MAC-001` fix), `Drop for PtyHostManager`, and full `#[cfg(unix)] mod posix_pty_tests` | **`Awaiting Physical MacBook Re-execution`** *(Windows R3: `6/6` `0` warn; Claude R3 WSL Linux interactive PTY model: `10/10` non-`setsid` cases `0` survivors)* |
| **Track D** | `SP-12` | `spike/m0-wave3` @ `9b3aaad` *(`5cc6e61`)* | Added `#[cfg(target_os = "macos")] sample_process_by_pid` (`libc::mach_timebase_info` + `libc::proc_pid_rusage(RUSAGE_INFO_V4)` -> `resident_size_mb`, `phys_footprint_mb`, Mach CPU %); fail-closed `Result` & fail-closed child aggregation (`Option<f64>`, `pty_child_sampling_errors`, exit `1`); semantic separation (`windows_working_set_and_private_bytes` vs `macos_rss_and_physical_footprint`); `/bin/sh` Unix PTY bench; targets `50MB`/`200MB`/`1.5s`/`500ms` unchanged | **`Awaiting Physical MacBook Re-execution`** *(Windows R2: `--soak-secs 3` exit `0`, `0` warn, `pty_children_sampled: 4`)* |
| **Kit (`SP-14`)** | `run-macbook-wave4.sh` | `spike/m0-wave4` @ `49d041e` *(`ac93713`)* | Selective modes (`--all`, `--spike`, `--failed-only` incl. `ENV_FAIL`, `--from-dir`, `--live-probe-only`, `--prereqs-only`, `--dry-run`); shared `CARGO_TARGET_DIR`; non-overwriting timestamped folders & populated `OUT_DIR` nesting; `latest.txt` preserved on `--dry-run`/`--prereqs-only`/explicit `OUT_DIR`; immutable SHA worktree checkout; pass/fail/skipped counts & `COMPILE_FAIL`/`TEST_FAIL`/`ENV_FAIL` classification; `.gitattributes` `*.sh eol=lf` & bash 3.2 array guards | **`Awaiting Physical MacBook Re-execution`** *(Windows R3: `SP-14` `5/5`, `test-kit-sanitizer.sh` Sections 1–7 `SP14_KIT_SANITIZER_ALL_PASS`, LF `0` CR)* |

---

## 3. Independent Verification & Preserved Constraints
- **Round 1 (`acc8440`)**: Codex `REWORK_REQUIRED` (`CDX-MAC-001..005` Blocking, `CDX-MAC-006..009` Non-Blocking) — [`.orchestration/reports/macos-closure-acc8440/SUMMARY.md`](../../.orchestration/reports/macos-closure-acc8440/SUMMARY.md)
- **Round 2 (`b76bea1`)**: Codex `PASS_WITH_CONSTRAINTS` (`0` Blocking) / Claude Code `FAIL_BLOCKING_FOUND` (`CLD-MAC-001` Blocking, Windows regressions all pass) — [`.orchestration/reports/macos-closure-r2-b76bea1/SUMMARY.md`](../../.orchestration/reports/macos-closure-r2-b76bea1/SUMMARY.md)
- **Round 3 (`49d041e` / pre-cleanup `ac93713`, Cap `3/3`)**: Codex **`PASS_WITH_CONSTRAINTS`** (`0` Blocking) / Claude Code **`PASS_WITH_CONSTRAINTS`** (`0` Blocking; Windows & WSL PTY model passed) — [`.orchestration/reports/macos-closure-r3-ac93713/SUMMARY.md`](../../.orchestration/reports/macos-closure-r3-ac93713/SUMMARY.md) *(Author metadata cleaned on unpushed commits with bit-for-bit identical Tree SHAs: `2d5a5fb`/`c99446f`, `33d7ecc`/`88c2390`, `9b3aaad`/`5cc6e61`, `49d041e`/`ac93713`.)*
- **Unchanged Residual Blockers / Policies**:
  - `SP-08` stays **`REWORK_REQUIRED`** (`L2`/`L3` `Not Verified`, unattended `Autonomous`/`Custom` `Denied`).
  - `CLD-W3R6-001` (`SP-13` absent-target orphan `-journal`) stays **OPEN**; `SP-13` restore remains excluded from `SP-14`.
  - `CDX-W4R5-001` (`SP-14` concurrent broadcast ordering outside DB mutex) stays **OPEN**.
  - Physical MacBook (`sp01`, `sp02`, `sp04`, `sp05`, `sp09`, `sp12`, `sp13`), physical iPhone Safari/PWA, and Tailscale Direct/DERP remain **`Blocked / Pending Hardware Execution`**.

---

## 4. MacBook Selective Re-execution Command (Run Against Updated Origin Branches)

No re-clone required; preserves any already-paired device on the live Windows Host and reuses `CARGO_TARGET_DIR`:

```bash
git fetch origin spike/m0-wave1 spike/m0-wave2 spike/m0-wave3 spike/m0-wave4
git checkout spike/m0-wave4 && git pull --ff-only origin spike/m0-wave4
chmod +x ./spikes/m0/SP-14/kit/run-macbook-wave4.sh ./spikes/m0/SP-14/kit/sanitize_log.py
./spikes/m0/SP-14/kit/run-macbook-wave4.sh --spike sp01,sp02,sp04,sp05,sp09,sp12,sp13
```
*(Or pass `--failed-only` to auto-read the previous `02-matrix.txt`, and run `--live-probe-only` separately with a fresh unused pairing code only if re-testing live HTTPS pairing.)*
