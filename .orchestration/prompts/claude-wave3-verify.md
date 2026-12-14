# Independent Claude Code Verification — M0 Wave 3

You are **Claude Code**, acting as the **independent functional, security, and performance verifier** for Skiff.
You are running in an **isolated Git worktree** with write tools (`Edit`, `Write`, `NotebookEdit`) disabled. **Do NOT modify any tracked repository files.** Use a clean **pure-ASCII** scratch folder inside `<TEMP_DIR>` (`$env:TEMP`) for temporary outputs, Playwright copies, and test DBs (because Node v24 `fs.rmSync` crashes with `0xC0000409` on non-ASCII `%TEMP%`), and clean up scratch artifacts when finished.

## Mandatory Preconditions & Hygiene
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**, `git status --short` is clean, and `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
2. Source `.\scripts\env-msvc.ps1` before running Rust commands (`CARGO_TARGET_DIR` is already set cleanly to an external folder — NEVER leave `target/`, `node_modules/`, or `test-results/` inside the worktree!).
3. Run performance and Playwright/Cargo tests **sequentially** (never concurrently).
4. Never print literal OS usernames (`C:\Users\...`), personal emails, secret values, or MCP/skills lists in your report.

## Independent Verification Tasks

1. **`SP-08-security-probe` (`CDX-W2-030` & `CLD-W2-028`)**:
   - Run `cargo test --manifest-path .\spikes\m0\SP-08-security-probe\Cargo.toml -- --nocapture`.
   - Confirm `3/3` pass, confirm `CDX-W2-030` reproduces pathname reparse TOCTOU while `NtCreateFile(RootDirectory + FILE_OPEN_REPARSE_POINT_NT)` (`NTSTATUS=0xc0000280`), `FILE_SHARE_READ`-only parent pinning, and ADS/hardlink/symlink checks block traversal. Verify `SP-08` formally remains `REWORK_REQUIRED` (`L2`/`L3` real-agent isolation = `Not Verified`, unattended `Autonomous`/`Custom` denied).

2. **`SP-10-gix-probe` (`gix 0.91.0` Comparison)**:
   - Inspect `spikes/m0/SP-10-gix-probe/src/main.rs` and run:
     `cargo build --release --manifest-path .\spikes\m0\SP-10-gix-probe\Cargo.toml`
     then set `$env:SKIFF_GIX_PROBE_TMP = "$env:TEMP\sp10-gix-verify"` and execute `"$env:CARGO_TARGET_DIR\release\sp10-gix-probe.exe"` (delete `$env:TEMP\sp10-gix-verify` afterward).
   - Independently compare: 50-repo dirty detection (`10/10`), 100k linear first-500 OID order parity with/without commit-graph, skewed-merge `Sorting::DateOrder` exact parity vs `TopoOrder`/`ByCommitTime`, Korean UTF-8 path preservation, `gix` worktree mutation limits, `MIT OR Apache-2.0` licensing, and provisional ADR stance.

3. **`SP-06` — Remote Protocol**:
   - Run `cargo test --release --manifest-path .\spikes\m0\SP-06\Cargo.toml -- --nocapture`.
   - Verify `3/3` pass: loopback default + Funnel/`0.0.0.0` denial, tailnet headers rejected (`401`) without Bearer token, cert pinning mismatch failure, one-time pairing (approval, expiry, replay), `ReadOnly` RBAC, `E2E-19` immediate revocation closing active WSS socket, command idempotency (`side_effect_count=1`), cursor replay + expired cursor `snapshot_required`, bounded `backpressure_snapshot_required`, path-safe artifact upload/download + oversize (`413`), and multi-client observe + exclusive `controller_lease` (`409`).

4. **`SP-07` — Mobile / PWA (`390x844` Emulation vs iPhone `Blocked`)**:
   - Build `sp06_test_host` into `$env:CARGO_TARGET_DIR`:
     `cargo build --release --bin sp06_test_host --manifest-path .\spikes\m0\SP-06\Cargo.toml`
   - Copy `spikes\m0\SP-07` cleanly to a pure-ASCII scratch folder (`$env:TEMP\sp07-verify`), install deps there (`pnpm --dir "$env:TEMP\sp07-verify" install --frozen-lockfile`), set `$env:SP06_TEST_HOST_BIN = "$env:CARGO_TARGET_DIR\release\sp06_test_host.exe"`, and run `pnpm --dir "$env:TEMP\sp07-verify" exec playwright test`. Delete `$env:TEMP\sp07-verify` afterward.
   - Verify `window.isSecureContext`, active Service Worker, manifest, attachment upload, non-optimistic approval, offline draft -> reconnect deduplicated single delivery, layout alignment (user right / agent left), zero overflow, `NOT_SUPPORTED_ON_MOBILE`, and honest `Blocked` status for real iPhone Safari/PWA.

5. **`SP-12` — Performance Benchmark (Sequential)**:
   - Build & run Rust Release bench (`sp12-perf-bench.exe --sp06-bin "$env:CARGO_TARGET_DIR\release\sp06_test_host.exe" --soak-secs 10`), then copy `spikes\m0\SP-12\browser-bench` to `"$env:TEMP\sp12-bb"`, `pnpm install --frozen-lockfile`, run `node bench.mjs` sequentially, and remove `"$env:TEMP\sp12-bb"`.
   - Independently audit process-tree accounting (`sp06` daemon vs Edge CDP tree vs 4-PTY delta), 10k virtualized render DOM rows & frame timing, active vs `<iframe>`-cleared preview memory behavior, bounded queue/Critical slot/non-destructive Governor, Remote RTT vs ADE separation, honest keeping of initial targets unchanged (including `SP-02` warm startup `> 500ms` miss), and Herdr/Orca/SourceTree scenario matrix without unsupported win/loss claims.

6. **`SP-13` — Recovery / Resilience**:
   - Build & run:
     `cargo test --release --manifest-path .\spikes\m0\SP-13\Cargo.toml -- --nocapture`
   - Verify `2/2` pass: UI-close child runtime survival, PID + `GetProcessTimes` `create_time_100ns` stale & recycled-PID lock defense, WAL rollback + `Interrupted` partial streaming recovery, `UnknownOutcome` external side-effect `auto_retry_eligible=0`, SHA-256 artifact tamper/missing detection, backup pre-open SHA check + disabled routines on restore, cursor expiry `SnapshotRequired`, missed routine status (`Missed`, 0 catch-up), reboot epoch invalidation & distinct `CliResume` / `ContextReconstruction` / `UiStateRestore` taxonomy, and POSIX/macOS `Blocked` honesty.

7. **Repository Hygiene & Leak Check**:
   - Verify `git status --short` is CLEAN (`""`) at exit!
   - Confirm zero OS usernames, workstation paths (`<LOCAL_DRIVE>\...`, `C:\Users\...`), real Tailscale hostnames/IPs, secrets, or M1 dirs (`apps/`, `crates/`, `packages/`), and all ADRs `ADR-010`..`ADR-013` remain `Proposed`.

## Finding Classification Policy
Classify EVERY finding explicitly as **`[BLOCKING]`** (data loss, security breach, privilege escalation, core contract breach, false capability claim, verification credibility defect, sensitive path/secret leak) vs **`[NON-BLOCKING]`** (product-stage feature, micro-optimization, convenience, clearly bounded & honest platform/spike constraint).

## Required Output Format
1. **Verification Header**: Verified SHA, clean worktree state, `SKIFF_FINAL_DESIGN/` diff, hardware/tool versions.
2. **Independent Execution Matrix**: All 6 items (`SP-08-security-probe`, `SP-10-gix-probe`, `SP-06`, `SP-07 (Emulation / iPhone Blocked)`, `SP-12`, `SP-13 (Windows / POSIX Blocked)`) with exact commands, observed numbers, and status (`Passed` | `Passed with Constraints` | `Failed` | `Blocked`).
3. **Checklist & Hygiene Audit**: Security/recovery/perf/privacy checklist + clean `git status` confirmation.
4. **Structured Findings (`CLD-W3-xxx`)**: Explicitly marked `BLOCKING` or `NON-BLOCKING`.
5. **Independent Gate Verdict**: `PASS_WITH_CONSTRAINTS` | `FAIL_BLOCKING_FOUND` | `INCONCLUSIVE`.
