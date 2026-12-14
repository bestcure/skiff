# Skiff — Current Approved Task Scope

## Current Status: Wave 3 Disposition (`DEC-004`) Recorded, `SP-13` R4 & `SP-14` Wave 4 Bounded Cycles Completed, Public Sync Done

### Completed Scope
1. **Wave 3 Conditional Acceptance & Governance (`DEC-004`)**:
   - Conditionally accepted `SP-06`, `SP-07` (Desktop Emulation only), `SP-12`, `SP-08-security-probe`, `SP-10-gix-probe` on `f9d06f8c1f50bee1f4830b4b714e263e46a0d945`.
   - Designated **`gix` + Git CLI Hybrid Engine** as provisional primary Git candidate (`uluru` `MPL-2.0` attribution in `THIRD_PARTY_NOTICES.md`; `ADR-008` `Proposed` until Wave 5; Wave 2 `git2` benchmarks preserved).
   - Retained formal `SP-08` `REWORK_REQUIRED`, real-agent `L2`/`L3` `Not Verified`, unattended `Autonomous`/`Custom` `Denied`.
2. **`SP-13` Exceptional Single-Shot Round 4 (`spike/m0-wave3` @ `ff1e44b385619502b04d866e36b9708bc972da9e`)**:
   - Implemented unified `runtime.lock`, zero pre-deletion of `-wal`/`-shm`, `PRAGMA wal_checkpoint(TRUNCATE)` busy abort, Online Backup API rollback-journal restoration, and post-commit staging cleanup (`0` warnings, `3/3` pass).
   - Codex R4: `APPROVE_SP13_R4`; Claude R4: `FAIL_BLOCKING_FOUND` (`CLD-W3R4-001` committed test small DB/step proof gap, plus `CLD-W3R4-002` macOS `__errno_location`). Stopped at single-shot cap; `SP-13` stays `REWORK_REQUIRED` and excluded from `SP-14`.
3. **Wave 4 (`SP-14` Cross-Device Integration & MacBook/iPhone Kit @ `spike/m0-wave4` `3ee7740903cc21a3ded53c5f3c43197d063a40d1`)**:
   - Executed 3 bounded rounds (R1 `10aa3af` -> R2 `e51b220` -> R3 `3ee7740`), verifying Windows Release host + multi-client loopback harness (`2/2` pass, `0` warnings, `0` leftover temp dirs) and preparing `spikes/m0/SP-14/kit/`.
   - Stopped at Round 3/3 cap with `REWORK_REQUIRED` / `FAIL_BLOCKING_FOUND` due to `CDX-W4R3-001`/`CLD-W4R3-001` (`run-macbook-wave4.sh` heredoc stdin override) and `CDX-W4R3-002` (backpressure test).

### Hard Boundaries Still In Effect
- Do NOT auto-patch `SP-13` or `SP-14` further without explicit user approval.
- Do NOT run `run-macbook-wave4.sh` on MacBook before fixing the line-35 `python3 -c` heredoc stdin bug.
- Do NOT claim MacBook, physical iPhone, or Tailscale Direct/DERP cleared while hardware tests remain `Blocked`.
- Do NOT start Wave 5, lock ADRs (`ADR-001`..`ADR-014`), or start M1 (`apps/`, `crates/`, `packages/`).
