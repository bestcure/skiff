# M0 Wave 3 Round 4 (`SP-13` Focused Single-Shot Remediation) Summary

- **Target Branch / Candidate SHA**: `spike/m0-wave3` @ **`ff1e44b385619502b04d866e36b9708bc972da9e`**
- **Scope**: Exceptional single-shot focused remediation for `CDX-W3R3-001` (`SP-13`, `docs/adr/ADR-013-recovery-resilience.md`, `THIRD_PARTY_NOTICES.md`). Unaffected Wave 3 spikes (`SP-06`, `SP-07`, `SP-12`, `SP-08-security-probe`, `SP-10-gix-probe`) were NOT re-run or modified.
- **Policy Enforcement**: Single-shot Round 4 remediation **STOPPED** cleanly (no Round 5 without explicit user approval). All ADRs remain **`Proposed`**.

---

## 1. Original Independent Gate Verdicts (`ff1e44b`)

| Verifier | Original Gate Verdict | Blocking Findings | Non-Blocking Findings | Notes |
|---|---|---|---|---|
| **Codex CLI (`-s read-only`)** | **`APPROVE_SP13_R4`** | `0` (`CDX-W3R3-001` closed for Windows scope) | `CDX-W3R4-001` (`report.md:20` pre-flight test coverage wording) | Confirmed unified `runtime.lock`, zero pre-deletion of `-wal`/`-shm`, `PRAGMA wal_checkpoint(TRUNCATE)` busy abort, SQLite Online Backup API rollback-journal protection, and post-commit staging cleanup. |
| **Claude Code CLI (`dontAsk`)** | **`FAIL_BLOCKING_FOUND`** | **`CLD-W3R4-001`** (Evidence/test defect, **not** a code flaw) | `CLD-W3R4-002`..`006` (incl. macOS `libc::__errno_location()` compile gap) | Compiled `sp13_worker` (`0` warnings) and ran `3/3` Release tests (`0` warnings, 5 runs). Independently tested a ~6,000-page DB (`pages_per_step=1500`), confirming hot `-journal` magic `d9 d5 05 f9 20 a1 63 d7` rollback restores 100% of committed WAL+main rows; however, the committed test (`pages_per_step=1`, small DB) exited before `-journal` synced, overstating that test's hot-journal proof. |

---

## 2. Final Disposition & Remaining Risk

- **`SP-13` Status**: **`REWORK_REQUIRED`** (held out of Wave 4 `SP-14` normal dependencies until closed).
- **Root Cause & Fix Options for `CLD-W3R4-001` (+ `CLD-W3R4-002`..`006`)**:
  1. Seed the `--crash-mid-restore` / `FailAfterFirstStep` test DB in `spikes/m0/SP-13/tests/recovery_tests.rs` past SQLite's page-cache spill threshold (~6,000 pages / larger step size `1500`), assert `-journal` header magic `d9 d5 05 f9 20 a1 63 d7` AND partial target file digest mutation before `child.kill()`, then assert 100% WAL+main restoration after reopen.
  2. Replace `libc::__errno_location()` with cross-platform `std::io::Error::last_os_error().raw_os_error()` so `SP-13` compiles cleanly on macOS (`CLD-W3R4-002`), normalize `verify_artifacts` relative paths (`CLD-W3R4-006`), guard orphan `-wal` on absent targets (`CLD-W3R4-004`), and tighten `report.md` pre-flight coverage wording (`CDX-W3R4-001`).

---

## 3. Evidence Paths (`spike/m0-wave1` & `spike/m0-wave3`)

- Code / Test / Raw Evidence (`spike/m0-wave3` @ `ff1e44b`): [`spikes/m0/SP-13/`](../../../spikes/m0/SP-13/), [`ADR-013`](../../../docs/adr/ADR-013-recovery-resilience.md)
- Codex R4 Report (`spike/m0-wave1`): [`.orchestration/reports/wave3-r4-ff1e44b/codex/raw-report.md`](codex/raw-report.md)
- Claude R4 Report (`spike/m0-wave1`): [`.orchestration/reports/wave3-r4-ff1e44b/claude/raw-report.md`](claude/raw-report.md)
