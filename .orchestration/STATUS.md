# Skiff Orchestration Status

- **Updated At**: 2026-12-11T19:00:00+09:00
- **Overall Wave 1 Gate**: **`CONDITIONAL_CLOSED_WINDOWS_SCOPE`** ([`DEC-002`](../docs/decisions/DEC-002-wave1-conditional-closure.md) — `REWORK_REQUIRED` Codex / `PASS_WITH_CONSTRAINTS` Claude preserved verbatim; `CDX-006` Option A+B bound to `SP-04`, `SP-08`, `M1 Agent Adapter`; POSIX & macOS remain unverified/Blocked)
- **Wave 2 (`spike/m0-wave2`) Final Bounded Status (`Round 3 / 3` Cap Reached)**:
  - **Candidate SHA**: **`faa53f10b0cab8456c61a618a8ec89f9b5b141aa`** (Iteration `3 / 3`, bounded auto-rework stopped per policy)
  - **Codex Gate Recommendation**: **`REWORK_REQUIRED`** (`SP-04`, `SP-09`, `SP-10`, `SP-11` + `ADR-005/007/008/009` = `Acceptable` / `Acceptable with constraints`; **1** static-analysis `[BLOCKING]` **`CDX-W2-030`** on `SP-08` parent dir `FILE_SHARE_WRITE` in-place reparse race)
  - **Claude Code Gate Verdict**: **`PASS_WITH_CONSTRAINTS`** (`0` `[BLOCKING]`; all Round 1/2 blockers resolved including adversarial P7/P8/P10 fuzz 33,628+25,927 attempts -> `0` outside writes; 7 `[NON-BLOCKING]`, real-agent `L2`/`L3` = `Not Verified`)
- **macOS Platform Verification**: **`Blocked`** ([docs/verification/macos-platform-repro.md](../docs/verification/macos-platform-repro.md); Windows results do NOT substitute for macOS)
- **Public Repository Readiness**: **Prepared Locally (Pending User Review & Approval — No Remote Created / No Push Executed)** ([public-repo-security-audit.md](../docs/verification/public-repo-security-audit.md))

---

## 1. Track A — Wave 1 Windows Conditional Closure (`spike/m0-wave1`)

- **Verified Candidate SHA (Pre-Rewrite / Post-Rewrite Equivalence)**: `ea1c7b1f814615f7aee38b1622bfd01ebf68693d` → **`4db7271e81af3b1c656cee287650f5c992ca75bb`** (exact tree `4180af4b7683b13d14b7c2a2ed037cec320c0081`)
- **Decision Record**: [`docs/decisions/DEC-002-wave1-conditional-closure.md`](../docs/decisions/DEC-002-wave1-conditional-closure.md)

| Stage | Status | Notes | Report Path |
|---|---|---|---|
| Rounds 0–4 (Baseline Wave 1) | `COMPLETED` (`REWORK_REQUIRED`) | Pre-Track-A base `4a2e999` → rewritten `c7e4738` | [wave1-4a2e999/SUMMARY.md](reports/wave1-4a2e999/SUMMARY.md) |
| Codex Targeted Review (Track A 1/1) | `COMPLETED` (`REWORK_REQUIRED`) | `CDX-021` (Win), `CDX-024`, `CDX-014`, `CLD-021` Resolved; `CDX-006` Open -> Option A+B accepted; `165.2s` | [trackA-ea1c7b1/codex/raw-report.md](reports/trackA-ea1c7b1/codex/raw-report.md) |
| Claude Code Targeted Verify (Track A 1/1) | `COMPLETED` (`PASS_WITH_CONSTRAINTS`) | `12/12` `SP-05` + Release bench + 5 mutations + provenance `--verify`; `CLD-024..027` registered; `797.6s` | [trackA-ea1c7b1/claude/raw-report.md](reports/trackA-ea1c7b1/claude/raw-report.md) |
| Git History Cleanup & SHA Map (`CLD-015` / `CLD-021`) | `COMPLETED` (Local) | Rewrote `d23f7e8..spike/m0-wave1` (`FULL_HISTORY_HITS=0`); Author rewrite pending Public Repo approval | [sha-migration-map.csv](reports/sha-migration-map.csv) |

---

## 2. Track B — Wave 2 Independent Verification Rounds 1–3 (`spike/m0-wave2`)

| Round | Candidate SHA | Codex Gate | Claude Code Gate | Summary |
|---|---|---|---|---|
| Round 1 (`1 / 3`) | `639237b18142b8eef36203b04d74f3b8019341bf` | `REWORK_REQUIRED` (`273.7s`, 10 `[BLOCKING]`) | `FAIL_BLOCKING_FOUND` (`1199.5s`, 6 `[BLOCKING]`) | [wave2-639237b/SUMMARY.md](reports/wave2-639237b/SUMMARY.md) |
| Round 2 (`2 / 3`) | `4d44a803fd550e3b60b648476b7d94797b49184f` | `REWORK_REQUIRED` (`263.3s`, `SP-08/09/11` Acceptable; 4 `[BLOCKING]`) | `FAIL_BLOCKING_FOUND` (`1335.7s`, `SP-04/09/10/11` Pass; 1 `[BLOCKING]`) | [wave2-4d44a80/SUMMARY.md](reports/wave2-4d44a80/SUMMARY.md) |
| **Round 3 (`3 / 3`, Final)** | **`faa53f10b0cab8456c61a618a8ec89f9b5b141aa`** | **`REWORK_REQUIRED`** (`127.8s`, `SP-04/10` Acceptable; **`CDX-W2-030` [BLOCKING]** on `SP-08`) | **`PASS_WITH_CONSTRAINTS`** (`456.2s`, **0 `[BLOCKING]`**, `3/3` SP-08 + fuzz pass) | [wave2-faa53f1/SUMMARY.md](reports/wave2-faa53f1/SUMMARY.md) |

### Final Wave 2 Per-Spike Status (`faa53f10` & Carried-Forward `SP-09/SP-11`)

| Spike | Codex Verdict | Claude Code Verdict | Proposed ADR | Key Technical Constraints & Decision Items |
|---|---|---|---|---|
| `SP-04` | `Acceptable with constraints` | `PASS_WITH_CONSTRAINTS` (`5/5`) | `ADR-005` (`Proposed`) | M1 `CreatePseudoConsole` + `CREATE_SUSPENDED` required to eliminate microsecond spawn window; IME composition & macOS POSIX PTY untested |
| `SP-08` | `Rework required` (`CDX-W2-030`) | `PASS_WITH_CONSTRAINTS` (`3/3` + fuzz) | `ADR-006` (`Proposed`) | Host broker must adopt `NtCreateFile(RootDirectory)` / drop `FILE_SHARE_WRITE` (`CDX-W2-030`) + strip `:stream` ADS (`CLD-W2-028`) for M1; real-agent `L2`/`L3` = **`Not Verified`** (`Autonomous`/`Custom` unattended denied) |
| `SP-09` | `Acceptable` (Win) / `Blocked` (macOS) | `PASS_WITH_CONSTRAINTS` (Win) / `Blocked` (macOS) | `ADR-007` (`Proposed`) | Programmatic IPC & visible fallback verified (`SP09_EXIT=0`); Tauri `unstable` feature pinning (`2.13.x`), M4 visual compositor/focus & macOS `WKWebView` `Blocked` |
| `SP-10` | `Acceptable with constraints` | `PASS_WITH_CONSTRAINTS` (`5/5` parity `true`) | `ADR-008` (`Proposed`) | Hybrid `git2` + commit-graph CLI; requires **`libgit2` `GPL-2.0-with-linking-exception` vs `Apache-2.0`** compatibility decision (`gix` backup option) |
| `SP-11` | `Acceptable` | `PASS_WITH_CONSTRAINTS` (`3/3` + `unexpected: 1`) | `ADR-009` (`Proposed`) | Full-box `20,350` pixel redaction + `VisualFeedbackBundle` exclusion; Node v24 non-ASCII `%TEMP%` requires ASCII temp dir; macOS Safari/WebKit `Blocked` |

---

## 3. Next Approval Gates (Waiting on User Decision)

1. Decide **`SP-08` `CDX-W2-030` disposition**: accept conditionally as an M1 architectural requirement (`NtCreateFile(RootDirectory)` + L2/L3 confinement) before opening **Wave 3 (`SP-06`, `SP-07`, `SP-12`, `SP-13`)**, or request dedicated targeted closure on `SP-08` first.
2. Approve **Public GitHub Repository pre-push steps** (`Apache-2.0` License confirmation, `libgit2` linking exception or `gix` direction, `CLD-026` 2 sample strings cleanup, `gitleaks` check, Author/Committer metadata rewrite to `bestcure <142371692+bestcure@users.noreply.github.com>`, and `gh repo create bestcure/skiff --public` + push).
3. **Locked Boundary**: Wave 3–5, M1 (`apps/`, `crates/`, `packages/`), ADR final approval, remote creation, and `git push` remain **NOT STARTED / BLOCKED** awaiting explicit user approval.
