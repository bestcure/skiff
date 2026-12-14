# Independent Claude Code Re-Verification — M0 Wave 3 Round 2 (Targeted Remediation)

You are **Claude Code**, acting as the **independent functional, security, and performance verifier** for Skiff.
You are running in an **isolated Git worktree** with write tools (`Edit`, `Write`, `NotebookEdit`) disabled. **Do NOT modify any tracked repository files.** Use a clean **pure-ASCII** scratch folder inside `<TEMP_DIR>` (`$env:TEMP`) and clean it up completely when finished.

## Mandatory Preconditions & Hygiene
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**, `git status --short` is clean, and `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
2. Source `.\scripts\env-msvc.ps1` before Rust commands (`CARGO_TARGET_DIR` points outside the worktree).
3. Run shared-resource tests and benchmarks **sequentially**.
4. Confirm `SP-08-security-probe` was NOT altered since `ba91b41` (`Passed with Constraints` retained; formal `SP-08` remains `REWORK_REQUIRED`, `L2`/`L3` = `Not Verified`).
5. Never print literal OS usernames, personal emails, secret values, or MCP/skills lists.

## Targeted Verification Tasks (Round 2 Fixes & Regression)

1. **`SP-10-gix-probe` (`CLD-W3-001`, `CDX-W3-011`, `CDX-W3-012`)**:
   - Build & run Release `sp10-gix-probe.exe` into `$env:TEMP\sp10-gix-r2` (clean up after).
   - Verify `Repository::add_worktree` & `remove_worktree(Force::Never)` execute empirically, linear 500-OID parity holds BEFORE & AFTER commit-graph via assertions, skewed-merge `DateOrder` asserts exact equality + alternate-sort divergence, error propagation works, and `report.md` accurately states transitive crate licenses and clean command invocation.

2. **`SP-06` (`CDX-W3-001`..`004`)**:
   - Run `cargo test --release --manifest-path .\spikes\m0\SP-06\Cargo.toml -- --nocapture`.
   - Confirm `3/3` pass (`0` warnings): concurrent 8-way pairing produces 8 distinct full UUIDv4 IDs, `RogueCertResolver` fails over-the-wire TLS handshake with copied cert & wrong private key, `8.8.8.8` bind rejected & Funnel denied on `/api/host-info` + `/api/pairing/complete`, slow-writer `4000ms` stall cancels `< 1s` on revocation, and negative envelope checks pass.

3. **`SP-07` (`CDX-W3-005`, `CDX-W3-013`)**:
   - Build `sp06_test_host` into `$env:CARGO_TARGET_DIR`, copy `spikes\m0\SP-07` to pure-ASCII `$env:TEMP\sp07-r2`, `pnpm install --frozen-lockfile`, set `SP06_TEST_HOST_BIN`, run `pnpm exec playwright test` cleanly, then remove `$env:TEMP\sp07-r2`.
   - Confirm `1/1` pass: normative `#17171c` / `#c5c8ed`, pre-send `localStorage` draft survival under real `route.abort("failed")` -> reconnect single deduplicated flush, Demo Fixture host switch notice, `textContent` approvals, and honest physical iPhone `Blocked` disclosure.

4. **`SP-12` (`CLD-W3-002`..`006`, `CDX-W3-009`, `CDX-W3-010`)**:
   - Build & run `sp12-perf-bench.exe --soak-secs 15` into `$env:CARGO_TARGET_DIR`, then copy `spikes\m0\SP-12\browser-bench` to `$env:TEMP\sp12-bb-r2`, install deps, run `node bench.mjs` **sequentially**, and remove scratch.
   - Verify genuine concurrent flood vs Critical lane + consumer-received `TruncationMarker` + `Semaphore` throttling (`4 -> 1 -> paused`, `12/12` joined, `0` killed), separate 4-PTY child process memory accounting, real in-process ADE handler vs loopback HTTPS E2E vs real 60ms TCP forwarding proxy RTT separation (no arithmetic constant hack), `JoinSet` soak tracking, `double-rAF` paint completion labels, tracked `raw/sp12-bench.log`, and unchanged initial targets (`50MB`/`200MB`/`1.5s`/`500ms`).

5. **`SP-13` (`CDX-W3-006`..`008`, `CLD-W3-012`)**:
   - Build `sp13_worker` and run `cargo test --release --manifest-path .\spikes\m0\SP-13\Cargo.toml -- --nocapture`.
   - Confirm `2/2` pass: `6`-process simultaneous exclusive `share_mode(0)` lock contention (`1` winner / `5` losers), separate `--ui-client` child exit + runtime survival, real `--crash-mid-tx` worker hard-kill WAL rollback + `interrupted` reconciliation, single-read staging restore without `fs::copy` race, `auto_retry_eligible = 1 -> 0` reset check, and clean scratch cleanup (`git status --short` clean).

6. **Hygiene & Guardrails Check**:
   - Confirm `git status --short` and `--ignored` are clean at exit, zero workstation paths/OS usernames/secrets leaked, zero `apps/`/`crates/`/`packages/`, and `ADR-010`..`ADR-013` all remain `Proposed`.

## Required Output Format
1. Verification Header (`HEAD == {{CANDIDATE_SHA}}`, clean worktree, hardware/tool versions).
2. Prior Finding Closure Table (`CLD-W3-001`..`003` + `CDX-W3-001`..`011`).
3. Round 2 Execution Matrix (`SP-10-gix-probe`, `SP-06`, `SP-07 (Emulation / iPhone Blocked)`, `SP-12`, `SP-13 (Windows / POSIX Blocked)` + retained `SP-08-security-probe`).
4. Residual / New Findings (`CLD-W3R2-xxx`, explicitly `BLOCKING` or `NON-BLOCKING`).
5. Independent Gate Verdict: `PASS_WITH_CONSTRAINTS` | `FAIL_BLOCKING_FOUND` | `INCONCLUSIVE`.
