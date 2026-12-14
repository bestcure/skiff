# Skiff — Current Approved Task Scope

## Current Status: Option A Final M0 Focused Remediation Completed (`SP-13` R6 `99f01f2`, `SP-14` R5 `52bce20`); Ready for Physical Device Execution with Known Residual Boundaries

### Completed Scope
1. **Wave 3 Conditional Acceptance & Governance (`DEC-004`)**:
   - Conditionally accepted `SP-06`, `SP-07` (Desktop Emulation only), `SP-12`, `SP-08-security-probe`, `SP-10-gix-probe` on `f9d06f8c1f50bee1f4830b4b714e263e46a0d945`.
   - Designated **`gix` + Git CLI Hybrid Engine** as provisional primary Git candidate (`uluru` `MPL-2.0` attribution in `THIRD_PARTY_NOTICES.md`; `ADR-008` `Proposed` until Wave 5; Wave 2 `git2` benchmarks preserved).
   - Retained formal `SP-08` `REWORK_REQUIRED`, real-agent `L2`/`L3` `Not Verified`, unattended `Autonomous`/`Custom` `Denied`.
2. **Track A — `SP-13` R6 Option A Remediation (`spike/m0-wave3` @ `99f01f2ed8fd25229c63debfb5a2f7962540d652`)**:
   - Closed `CDX-W3R5-001` (`validate_artifact_rel_path` + symlink/`FILE_ATTRIBUTE_REPARSE_POINT` + `#[cfg(windows)]` lock error), `CDX-W3R5-002` (3-state byte-exact hot-journal SHA proof), and `CDX-W3R5-003` (direct `absent_target_orphan_wal_rejected_without_touching_wal` & `artifact_path_escape_and_reparse_point_guards` regressions; `5/5` Release pass, `0` warnings, `0` temp leaks).
   - Codex R6: `APPROVE_SP13_WINDOWS`; Claude R6: `FAIL_BLOCKING_FOUND` (`CLD-W3R6-001` orphan `<target>-journal` replay on absent target). Stopped at single-pass cap ([`wave3-r6-99f01f2/SUMMARY.md`](.orchestration/reports/wave3-r6-99f01f2/SUMMARY.md)); isolated from `SP-14`.
3. **Track B — `SP-14` R5 Option A Remediation (`spike/m0-wave4` @ `52bce208262ab1ec86b83096fade1463ddb2d968`)**:
   - Closed `CDX-W4R4-001` (`wait_for()` race-free cancellation + `PrePollRevokeSink`), `CDX-W4R4-002`/`CLD-W4R4-001` (`out_tx.reserve().await` bounded `64`-cap replay tested on `260` DB + `10` live events, `0` overflow), `CDX-W4R4-003`/`004` (`Quote-Win32Arg` + owned `skiff-run-*` subdir cleanup preserving space+Korean caller `-DataDir` & sentinel files), `CDX-W4R4-005` (`overflow_drops >= 1` asserted), and `CDX-W4R4-006` (parent-shell `MISSING_TOOLS` verified in Step `4b`).
   - Claude R5: `PASS_WITH_CONSTRAINTS` (`10x` `5/5` Release, `test-kit-sanitizer.sh`, `test-windows-launcher.ps1`, `0` warnings, `0` temp leaks); Codex R5: `REWORK_REQUIRED` (`CDX-W4R5-001` concurrent broadcast ordering outside DB mutex). Stopped at single-pass cap ([`wave4-r5-52bce20/SUMMARY.md`](.orchestration/reports/wave4-r5-52bce20/SUMMARY.md)).

### Hard Boundaries Still In Effect
- Do NOT run further automatic patch loops (single-pass cap reached per Section 3).
- Do NOT pass trailing `\` on custom `-DataDir` to `start-windows-host.ps1` (otherwise `skiff-run-*` stays cleanly isolated but isn't auto-removed, per `CLD-W4R5-001`).
- Do NOT claim MacBook, physical iPhone, or Tailscale Direct/DERP cleared while hardware tests remain `Blocked`.
- Do NOT activate Tailscale Public Funnel, merge `spikes/*` into `main`/`develop`, use `--force` push, start Wave 5, lock ADRs (`ADR-001`..`ADR-014`), or start M1 (`apps/`, `crates/`, `packages/`).
