# Skiff Orchestration Status

- **Updated At**: 2026-12-11T17:16:00+09:00
- **Overall Wave 1 Gate**: **`REWORK_REQUIRED`** (Track A Targeted Remediation reached 1x loop limit: 4 of 5 findings resolved; `CDX-006` Medium remains open with design alternatives)
- **Wave 2 Track B Gate**: **`PENDING_INDEPENDENT_VERIFICATION`** (All 5 Wave 2 spikes implemented & empirically tested on Windows on separate branch `spike/m0-wave2`; awaits independent Codex & Claude Code Wave 2 review/verification)
- **macOS Platform Verification**: **`Blocked`** (consolidated runbook preserved in [docs/verification/macos-platform-repro.md](../docs/verification/macos-platform-repro.md); Windows results do NOT substitute for macOS)

---

## Track A — Wave 1 Targeted Remediation (`spike/m0-wave1`)

- **Verified Candidate SHA (Pre-Rewrite / Post-Rewrite Equivalence)**: `ea1c7b1f814615f7aee38b1622bfd01ebf68693d` → rewritten as **`4db7271e81af3b1c656cee287650f5c992ca75bb`** (exact tree `4180af4b7683b13d14b7c2a2ed037cec320c0081`)
- **Track A Summary**: [trackA-ea1c7b1/SUMMARY.md](reports/trackA-ea1c7b1/SUMMARY.md)

| Stage | Status | Notes | Report Path |
|---|---|---|---|
| Rounds 0–4 (Baseline Wave 1) | `COMPLETED` (`REWORK_REQUIRED`) | Pre-Track-A base candidate `4a2e999` → rewritten `c7e4738` | [wave1-4a2e999/SUMMARY.md](reports/wave1-4a2e999/SUMMARY.md) |
| Codex Targeted Review (Track A 1/1) | `COMPLETED` (`REWORK_REQUIRED`) | `CDX-021` (Windows), `CDX-024`, `CDX-014`, `CLD-021` Resolved; **`CDX-006` Still Open (Medium)**; `165.2s` | [trackA-ea1c7b1/codex/raw-report.md](reports/trackA-ea1c7b1/codex/raw-report.md) |
| Claude Code Targeted Verify (Track A 1/1) | `COMPLETED` (`PASS_WITH_CONSTRAINTS`) | `12/12` `SP-05` tests + Release bench + 5 mutation checks + provenance `--verify`; non-blocking `CLD-024..027`; `797.6s` | [trackA-ea1c7b1/claude/raw-report.md](reports/trackA-ea1c7b1/claude/raw-report.md) |
| Git History Cleanup & SHA Map (`CLD-015` / `CLD-021`) | `COMPLETED` (Local) | Rewrote `d23f7e8..spike/m0-wave1` (`FULL_HISTORY_HITS=0` across all branches); local safety bundle `..\skiff-pre-rewrite-backup.bundle`; **no GitHub remote/push performed** | [sha-migration-map.csv](reports/sha-migration-map.csv) |

---

## Track B — Wave 2 Conditional Spikes (`spike/m0-wave2`)

- **Branch / Commit SHA**: `spike/m0-wave2` @ **`639237b18142b8eef36203b04d74f3b8019341bf`** (branched cleanly off `main`, zero dependency on unresolved Wave 1 defects)
- **Verification Scope**: Implementer (AGY) empirical Windows runs only (`Pending Independent Wave 2 Codex/Claude Gate`); Wave 2 execution does NOT waive or pass the Wave 1 Gate.

| Spike ID | Scope | AGY Empirical Verdict (Windows) | Key Observed Evidence | Proposed ADR |
|---|---|---|---|---|
| `SP-04` | ConPTY / xterm.js / CLI PTY | `Validated with Constraints` (Pending Codex/Claude) | `portable-pty` `3/3` tests; real ConPTY ANSI on `claude` (`3,383B`), `codex` (`6,249B`), `agy` (`2,427B`); `xterm.js` WebGL + Korean | `ADR-005` (`Proposed`, on `spike/m0-wave2`) |
| `SP-08` | OS Isolation / Security | `Validated with Constraints` (Pending Codex/Claude) | `3/3` tests (NTFS junction escape, Win32 Job Object `0` orphans, single-use approval); L2 `icacls` deny & L3 Docker `alpine:3.22` enforced | `ADR-006` (`Proposed`, on `spike/m0-wave2`) |
| `SP-09` | Dockview / Native WebView | Windows `Validated with Constraints` / **macOS `Blocked`** | Release Tauri `2.13.0` (`async fn` IPC), 5-pane `dockview` JSON roundtrip, `add_child` WebView2 attach/move/hide/show, fallback window | `ADR-007` (`Proposed`, on `spike/m0-wave2`) |
| `SP-10` | Native Git Engine | `Validated with Constraints` (Pending Codex/Claude) | 100k-commit (`fast-import`) + 50-repo bench: `git2` 50-repo status `175.3ms` (`14.3x` faster than CLI), CLI `rev-list -n 500` `51.9ms`, dirty guard + max-2 fetch | `ADR-008` (`Proposed`, on `spike/m0-wave2`) |
| `SP-11` | Visual Review / Playwright | `Validated with Constraints` (Pending Codex/Claude) | Edge `158` `2/2` (`1440x900`/`1280x720`/`390x844@2x`), scrolled DPR-2 coord error `0px`, PNG pixel mask `[17,17,21,255]`, `honest-failure` exit `1` | `ADR-009` (`Proposed`, on `spike/m0-wave2`) |
