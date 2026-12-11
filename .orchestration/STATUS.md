# Skiff Orchestration Status

- **Updated At**: 2026-12-11T13:12:00+09:00
- **Overall Wave 1 Gate**: **`REWORK_REQUIRED`** (Track A Targeted Remediation reached 1x loop limit: 4 of 5 findings resolved; `CDX-006` Medium remains open with design alternatives)
- **macOS Platform Verification**: **`Blocked`** (consolidated runbook preserved in [docs/verification/macos-platform-repro.md](../docs/verification/macos-platform-repro.md); Windows results do NOT substitute for macOS)

---

## Track A — Wave 1 Targeted Remediation (`spike/m0-wave1`)

- **Latest Candidate SHA**: `4db7271e81af3b1c656cee287650f5c992ca75bb` (rewritten from `ea1c7b1f814615f7aee38b1622bfd01ebf68693d`, exact tree `4180af4b7683b13d14b7c2a2ed037cec320c0081`; Target 1x limit completed)
- **Track A Summary**: [trackA-ea1c7b1/SUMMARY.md](reports/trackA-ea1c7b1/SUMMARY.md)

| Stage | Status | Notes | Report Path |
|---|---|---|---|
| Rounds 0–4 (Baseline Wave 1) | `COMPLETED` (`REWORK_REQUIRED`) | Pre-Track-A base candidate `4a2e999`; loop terminated at Round 4 | [wave1-4a2e999/SUMMARY.md](reports/wave1-4a2e999/SUMMARY.md) |
| Codex Targeted Review (Track A 1/1) | `COMPLETED` (`REWORK_REQUIRED`) | `CDX-021` (Windows), `CDX-024`, `CDX-014`, `CLD-021` Resolved; **`CDX-006` Still Open (Medium)**; `165.2s` | [trackA-ea1c7b1/codex/raw-report.md](reports/trackA-ea1c7b1/codex/raw-report.md) |
| Claude Code Targeted Verify (Track A 1/1) | `COMPLETED` (`PASS_WITH_CONSTRAINTS`) | `12/12` `SP-05` tests + Release bench + 5 mutation checks + provenance `--verify`; non-blocking `CLD-024..027`; `797.6s` | [trackA-ea1c7b1/claude/raw-report.md](reports/trackA-ea1c7b1/claude/raw-report.md) |
| Track A Cleanup & History Rewrite Gate | `COMPLETED` (Local) | Rewrote `d23f7e8..spike/m0-wave1` (`4db7271` == `ea1c7b1^{tree}` exact match; `FULL_HISTORY_HITS=0` across all branches); local safety bundle `..\skiff-pre-rewrite-backup.bundle`; SHA map recorded | [sha-migration-map.csv](reports/sha-migration-map.csv) |

---

## Track B — Wave 2 Conditional Spikes (`spike/m0-wave2`)

- **Branch / Worktree**: `spike/m0-wave2` at `.orchestration/worktrees/wave2` (branched cleanly off `main`, zero dependency on unresolved Wave 1 defects)
- **Note**: Wave 2 execution does NOT waive or pass the Wave 1 Gate.

| Spike ID | Scope | Status | Raw Evidence | Proposed ADR |
|---|---|---|---|---|
| `SP-04` | ConPTY / xterm.js / CLI PTY | `IN_PROGRESS` | — | Pending |
| `SP-08` | OS Isolation / Security | `NOT_STARTED` | — | Pending |
| `SP-09` | Dockview / Native WebView | `NOT_STARTED` (macOS `Blocked`) | — | Pending |
| `SP-10` | Native Git Engine | `NOT_STARTED` | — | Pending |
| `SP-11` | Visual Review / Playwright | `NOT_STARTED` | — | Pending |
