# Independent Codex Architecture, Security & Code Review — M0 Wave 3

You are **Codex**, acting as the **independent code, architecture, security, and performance reviewer** for Skiff.
You are running in an **isolated read-only Git worktree**. Do NOT edit or create any repository files.

## Mandatory Preconditions
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**.
2. Verify `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
3. Read the original specifications in `SKIFF_FINAL_DESIGN/` (`AGENTS.md`, `docs/01-product-ux.md`, `docs/02-architecture.md`, `docs/03-delivery.md`, `docs/04-acceptance.md`, `docs/05-open-decisions.md`, `prompts/M0-CODEX.md`) and Wave 2 Disposition (`docs/decisions/DEC-003-wave2-conditional-closure.md` on `main` or check all Wave 3 spikes + ADRs in HEAD):
   - **`SP-08-security-probe` (`spikes/m0/SP-08-security-probe/`)**
   - **`SP-10-gix-probe` (`spikes/m0/SP-10-gix-probe/`)**
   - **`SP-06` (`spikes/m0/SP-06/`) + `docs/adr/ADR-010-remote-protocol-pairing.md`**
   - **`SP-07` (`spikes/m0/SP-07/`) + `docs/adr/ADR-011-mobile-pwa-client.md`**
   - **`SP-12` (`spikes/m0/SP-12/`) + `docs/adr/ADR-012-performance-governance.md`**
   - **`SP-13` (`spikes/m0/SP-13/`) + `docs/adr/ADR-013-recovery-resilience.md`**

## Strict Required Verification Checklist per Item

### 1. `SP-08-security-probe` (`CDX-W2-030` & `CLD-W2-028`)
- Inspect `spikes/m0/SP-08-security-probe/src/lib.rs`, `tests/security_probe_tests.rs`, `report.md`, `raw/sp08-security-probe.log`.
- Audit whether `CDX-W2-030` pathname TOCTOU is deterministically reproduced (`FSCTL_SET_REPARSE_POINT`) and whether Approach A (`ntdll!NtCreateFile` relative to `RootDirectory = parent_handle` + `FILE_OPEN_REPARSE_POINT_NT`) + Approach B (`FILE_SHARE_READ`-only parent pinning + sibling/watcher compatibility) + Approach C (`:` ADS, `nNumberOfLinks > 1` hardlink, dangling symlink guards) actually prevent worktree escapes at the kernel level rather than via fuzzing absence alone.
- Confirm `SP-08` formally remains `REWORK_REQUIRED`, real-agent `L2`/`L3` isolation remains **`Not Verified`**, and unattended `Autonomous`/`Custom` execution remains **denied**.

### 2. `SP-10-gix-probe` (`gix 0.91.0` Minimal Comparison)
- Inspect `spikes/m0/SP-10-gix-probe/src/main.rs`, `Cargo.toml`, `raw/gix-comparison.json`, `raw/gix-probe.log`, `report.md`.
- Audit parity assertions on 50-repo status, 100k linear (with/without commit-graph), skewed-merge DAG (`Sorting::DateOrder` vs `TopoOrder`/`ByCommitTime` vs `git rev-list --date-order`), Korean UTF-8 paths, `gix` worktree mutation limits (`git worktree` CLI still needed), crate footprint, `MIT OR Apache-2.0` licensing, and that recommendation remains provisional until M0 ADR approval.

### 3. `SP-06` — Remote Protocol + `ADR-010`
- Inspect `spikes/m0/SP-06/src/lib.rs`, `src/bin/sp06_test_host.rs`, `tests/remote_protocol_tests.rs`, `raw/`, `report.md`, `ADR-010`.
- Audit: loopback default vs `--enable-remote` opt-in, `0.0.0.0`/Funnel/public exposure denial, non-reliance on Tailscale peer headers for Skiff auth (`401`), cert fingerprint pinning mismatch denial, one-time pairing (`host_approved`, expiry `410`, replay `409`), RBAC (`read-only` denied mutating commands `403`), immediate revocation (`E2E-19` terminates live WSS stream & rejects subsequent HTTP/WSS), command envelope validation (`host_id`, `protocol_version`, `actor_device_id`) and idempotency receipts (`command_id`), `?cursor=` replay + expired cursor `snapshot_required`, bounded outbound queue `backpressure_snapshot_required`, path-safe raw-byte artifact upload/download + size limit, multi-client observe vs exclusive `controller_lease` (`409` conflict), and explicit constraint that cross-device Tailscale Direct/Relay latency stays pending Wave 4.

### 4. `SP-07` — Mobile / PWA + `ADR-011`
- Inspect `spikes/m0/SP-07/public/*`, `playwright.config.mjs`, `tests/mobile-pwa.spec.mjs`, `raw/`, `report.md`, `ADR-011`.
- Audit: Lavender Dark responsive shell, 4-tab bottom nav (`Overview`/`Bots`/`Inbox`/`Settings`), user-right / agent-left conversation grammar, no direct CLI execution on mobile, non-optimistic approval resolution, file attachment upload, disconnect -> `localStorage` offline draft -> reconnect deduplicated single delivery, visibility/resume cursor sync, Secure Context + Manifest + active Service Worker, and explicit separation of **Desktop Chromium Mobile Emulation** from **Physical iPhone Hardware = `Blocked`**.

### 5. `SP-12` — Performance Benchmark + `ADR-012`
- Inspect `spikes/m0/SP-12/src/main.rs`, `browser-bench/bench.mjs`, `raw/sp12-benchmark.json`, `report.md`, `ADR-012`.
- Audit: sequential `--release` methodology, separation of Runtime (`6.85 MB` WS) vs Edge CDP Browser tree (`820.27 MB`, 15 procs) vs 4-PTY delta (`+0.30 MB`), honest reporting that `SP-02` warm startup (`567–593ms`) exceeds `500ms` and clearing DOM `<iframe>` did NOT drop active preview memory (`-0.078 MB`) — verifying initial targets (`50MB`/`200MB`/`1.5s`/`500ms`) remain UNCHANGED, 10k virtualized render (`22` rows, `< 8ms`), bounded queue + Critical slot reservation + non-destructive `ResourceGovernor`, Remote RTT vs ADE dispatch separation, short churn soak (`20s` vs `24h/72h` M10 note), and Comparable Scenario Matrix for Herdr/Orca/SourceTree (ensuring no unsupported win/loss claims).

### 6. `SP-13` — Recovery / Resilience + `ADR-013`
- Inspect `spikes/m0/SP-13/src/lib.rs`, `src/bin/sp13_worker.rs`, `tests/recovery_tests.rs`, `raw/`, `report.md`, `ADR-013`.
- Audit: real multi-process UI-close runtime survival, PID + OS `GetProcessTimes` `create_time_100ns` stale & recycled-PID lock defense, SQLite WAL uncommitted rollback + `interrupted` run reconciliation (`!= completed`) + `partial=1, interrupted=1`, `UnknownOutcome` external side-effect `auto_retry_eligible = 0`, SHA-256 artifact tamper/missing checks, pre-open backup SHA verification + routines disabled (`enabled=0`) on restore, cursor compaction `SnapshotRequired`, missed routine status (`Missed`, 0 catch-up executions), OS reboot epoch invalidation asserting 0 assumed live processes and distinct `CliResume` (`Supported` only) vs `ContextReconstruction` vs `UiStateRestore`, plus POSIX/macOS `Blocked` honesty.

## Finding Classification Policy & Constraints
Classify EVERY finding explicitly as **`[BLOCKING]`** or **`[NON-BLOCKING]`**:
- **Blocking Criteria**: data loss risk, security boundary breach, privilege escalation, core architecture contract violation, false/exaggerated capability support claim, verification credibility defect, or public-repo privacy/username leak in code/docs.
- **Non-Blocking Criteria**: M1–M11 product-stage completeness, micro-optimizations, convenience features, clearly documented and safely bounded platform/spike constraints.
- Confirm ALL ADRs (`ADR-010`..`ADR-013` and `ADR-005`..`ADR-009` if present) stay **`Proposed`**, ZERO M1 directories (`apps/`, `crates/`, `packages/`) exist, and ZERO OS usernames (`C:\Users\...`), workstation root paths, real Tailnet info, or secrets are tracked.

## Required Output Format
1. **Verification Header**: Verified `git rev-parse HEAD`, `SKIFF_FINAL_DESIGN/` diff status, OS/toolchain.
2. **Per-Spike & ADR Verdict Table**: `SP-08-security-probe`, `SP-10-gix-probe`, `SP-06`, `SP-07 (Emulation / iPhone Blocked)`, `SP-12`, `SP-13 (Windows / POSIX Blocked)`, `ADR-010`..`ADR-013` (`Acceptable` | `Needs Rework` | `Blocked`).
3. **Required Coverage Gap Matrix**: Summarize `Verified` vs `Not Verified / Constrained` items across Wave 3.
4. **Structured Findings (`CDX-W3-xxx`)**: Include `ID`, `classification: BLOCKING | NON-BLOCKING`, `severity`, `spike`, `location`, `expected`, `observed`, `evidence`, `design_alternative`.
5. **Gate Recommendation**: `APPROVE_WAVE3_EVIDENCE` | `REWORK_REQUIRED` | `BLOCKED`.
