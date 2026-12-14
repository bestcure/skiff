# DEC-004: Wave 3 Disposition, Security Direction, Primary Git Engine Candidate & SP-13 R4 Status

- **Date**: `2026-12-14`
- **Baseline Reference Candidate (`Wave 3` Validated Scope)**: `spike/m0-wave3` @ `f9d06f8c1f50bee1f4830b4b714e263e46a0d945`
- **Focused `SP-13` R4 Candidate**: `spike/m0-wave3` @ `ff1e44b385619502b04d866e36b9708bc972da9e`
- **Original Gate Verdicts Preserved**:
  - Wave 3 R3 (`f9d06f8`): Codex `REWORK_REQUIRED` (`CDX-W3R3-001` only) · Claude Code `PASS_WITH_CONSTRAINTS` (`0` Blocking)
  - Wave 3 R4 (`ff1e44b`, `SP-13` only): Codex `APPROVE_SP13_R4` · Claude Code `FAIL_BLOCKING_FOUND` (`CLD-W3R4-001`)

---

## 1. Conditional Acceptance (`f9d06f8`, Verified Windows / Emulation Scope Only)

Within the tested Windows and desktop browser emulation scope, the following items are **Conditionally Accepted** for M0 progression without altering original Codex/Claude gate verdicts:
- **`SP-06` Remote Protocol (`ADR-010` Proposed)** — Windows loopback & synthetic Funnel guard verified; real Tailscale Direct/DERP, official Funnel ingress, M1 OS socket peer checks, payload-hash dedup, and header token hardening remain `Blocked`/M1 obligations.
- **`SP-07` Mobile / PWA (`ADR-011` Proposed)** — Desktop Edge (`390x844`) emulation only; **real iPhone Safari/PWA TLS, Home Screen Standalone, keyboard overlap, and background lifecycle remain `Blocked` until Wave 4**.
- **`SP-12` Performance Benchmark (`ADR-012` Proposed)** — Windows Release metrics collected; initial targets (`Runtime Idle 50MB`, `Desktop Idle 200MB`, `Cold Startup 1.5s`, `Warm Startup 500ms`) and `24h`/`72h` soak requirements remain unchanged (`SP-02` warm startup & Edge preview memory excesses remain disclosed).
- **`SP-08-security-probe` (`af49cd7`)** — Windows safe handle feasibility probe accepted.
- **`SP-10-gix-probe` (`7efb57c`/`f9d06f8`)** — Provisional Rust Git comparison accepted.

---

## 2. Security Policy (`SP-08`)

- **Probe Accepted (`af49cd7`)**: Kernel `NtCreateFile(RootDirectory + FILE_OPEN_REPARSE_POINT_NT)` (`0xc0000280`), `FILE_SHARE_READ`-only parent pinning, and NTFS `:ADS`/hardlink/symlink escape defense are accepted as the Windows handle-broker feasibility baseline (**resolving `CDX-W2-030` design direction**).
- **Mandatory Retained Restrictions**:
  - Formal **`SP-08`** remains **`REWORK_REQUIRED`** (`DEC-003`).
  - Real Agent CLI **`L2`/`L3` OS Sandboxing** remains **`Not Verified`** (`CLD-W2-028`).
  - Unattended **`Autonomous` and unverified `Custom` execution remain `Denied`** until actual agent-process L2/L3 enforcement & M1 Security Broker contracts pass verification.

---

## 3. Primary Git Engine Candidate (`gix` + Git CLI Hybrid Engine)

- **Selected Primary Candidate (Provisional — `ADR-008` stays `Proposed` until Wave 5)**: **`gix` + Git CLI Hybrid Engine**:
  - **`gix`** (+ File Watcher): Multi-repo workspace status, commit history (w/ commit-graph parity & UTF-8 paths), and watch/status queries.
  - **`Git CLI`**: Commit-graph generation/pre-graph fallback where needed, `fetch` / `pull` / `push`, all worktree mutations (`add`, `remove`, `prune`, `move`, `repair`), `merge` / `rebase`, and OS credential/SSH management.
- **Preserved Wave 2 Reference & Measurement Distinction**:
  - Wave 2 `git2` (`libgit2`) benchmarks on `spike/m0-wave2` (`sp10-benchmark.json`) remain preserved unmodified (`153.64ms` 50-repo status; `690.04ms` 100k linear w/o commit-graph). Note that `SP-10-gix-probe` ran in a separate sequential Wave 3 Windows 11 environment (`gix 0.91.0` w/ `git` CLI commit-graph measurements vs Wave 2 baseline), so direct Wave 2-to-Wave 3 absolute timing deltas carry cross-run environmental variance.
- **License Attribution**: `gix` (`MIT OR Apache-2.0`) avoids `libgit2`'s `GPL-2.0-only WITH GCC-exception-3.1` linking review; transitive dependency `uluru 3.1.0` (`MPL-2.0`) and `git2`/`libgit2` remain explicitly documented in [`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md).

---

## 4. `SP-13` Round 4 Status (`ff1e44b`)

- **`SP-13` Remains `REWORK_REQUIRED` (Single-Shot R4 Cap Reached)**:
  - **Code Achievement**: Unified `runtime.lock`, zero manual target `-wal`/`-shm` deletion, checked `PRAGMA wal_checkpoint(TRUNCATE)`, and SQLite Online Backup API rollback-journal restoration all passed Codex (`APPROVE_SP13_R4`) and Claude (`3/3` tests + independent 6,000-page hot-journal verification).
  - **Remaining Blocker (`CLD-W3R4-001`)**: Committed `recovery_tests.rs` used a small DB + `pages_per_step=1` where `-journal` stayed un-synced (`00` header) at kill time while `report.md`/`sp13-report.json`/`ADR-013` claimed empirical hot-journal proof. `CLD-W3R4-002` also flagged `libc::__errno_location()` blocking macOS compilation.
  - **Wave 4 Containment**: Auto-rework stopped cleanly per single-shot cap. **`SP-14` cross-device integration MUST NOT depend on `SP-13` restore**, and MacBook Wave 4 skips `SP-13` POSIX recovery until user authorizes closing `CLD-W3R4-001`/`002` (either prior to Wave 5 or as an M1 recovery gate).
