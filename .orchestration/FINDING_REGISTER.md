# Skiff M0 Finding Register

Tracks independent verification findings from Codex CLI and Claude Code CLI, their classification, conditional acceptance decisions, and downstream engineering obligations (`SP-04`, `SP-08`, `M1+`).

---

## Wave 1 Findings (`spike/m0-wave1` @ `4db7271e` / pre-rewrite `ea1c7b1f`)

| Finding ID | Source | Severity | Scope | Status / Disposition | Follow-Up Target | Reference |
|---|---|---|---|---|---|---|
| **`CDX-021`** | Codex | High | `SP-05` Backup Publish Race | **Conditionally Accepted (Windows)** via `BackupStoreLock`; POSIX `flock` deferred | `M1` POSIX Lock / MacBook | [`DEC-002`](../docs/decisions/DEC-002-wave1-conditional-closure.md) |
| **`CDX-024`** | Codex | Medium | `SP-05` Crash Probe Checkpoint | **Accepted** (durable checkpoint + exit `42`) | Closed | [`DEC-002`](../docs/decisions/DEC-002-wave1-conditional-closure.md) |
| **`CDX-014`** | Codex | Medium | `SP-03` Command Metadata & Provenance | **Conditionally Accepted** (`Historical Evidence Limitation` disclosed) | Closed (`CLD-027` Minor) | [`DEC-002`](../docs/decisions/DEC-002-wave1-conditional-closure.md) |
| **`CLD-021`** | Claude | Medium | `SP-03` Shareable Log Allowlist | **Accepted** (`sp03-allowlist-v1` + Wave 1 history cleaned) | `CLD-026` Pre-Push | [`DEC-002`](../docs/decisions/DEC-002-wave1-conditional-closure.md) |
| **`CDX-006`** | Codex | Medium | `SP-03` Classifier Edge Cases (`result.isError`, `turn.failed` cancel, AGY missing `step_index`/`state`) | **Open — Combined Policy Accepted (`Option A + B`)**: keep unverified states `Unknown`/`Error`; align `ADR-003`; enforce strict runner/classifier contracts | `SP-04`, `SP-08`, `M1 Agent Adapter` | [`DEC-002`](../docs/decisions/DEC-002-wave1-conditional-closure.md) |
| **`CLD-024`** | Claude | Medium | `SP-05` Backup 0 preservation assertion precision | **Follow-Up Registered** (code safe; strengthen no-follow-up-copy test assertion) | `M1 Persistence Suite` | [Track A `SUMMARY.md`](reports/trackA-ea1c7b1/SUMMARY.md) |
| **`CLD-025`** | Claude | Low | `SP-03` `kill_exit` & synthetic cancel edge cases | **Merged into `CDX-006` Policy** | `SP-04`, `SP-08`, `M1 Agent Adapter` | [`DEC-002`](../docs/decisions/DEC-002-wave1-conditional-closure.md) |
| **`CLD-026`** | Claude | Low | `test-classifier.mjs` residual sample strings + pre-`4a2e999` history | **History Fixed (`CLD-015` locally cleaned)**; replace 2 fixture sample strings before Public Repo push | Pre-Push Public Repo Hygiene | [`public-repo-security-audit.md`](../docs/verification/public-repo-security-audit.md) |
| **`CLD-027`** | Claude | Low | `SP-03` provenance label alignment & `formatCmd` empty arg formatting | **Follow-Up Registered** | Next Provenance Regeneration | [Track A `SUMMARY.md`](reports/trackA-ea1c7b1/SUMMARY.md) |
| **`CLD-015`** | Claude | Medium | Wave 1 Git history PII blobs (`2c0982f..7b28fdd`) | **Resolved Locally** (`d23f7e8..spike/m0-wave1` rewritten; `ALL_BRANCHES_HISTORY_HITS=0`); Author metadata rewrite pending Public Repo approval | Author Migration Plan (Pre-Push) | [`sha-migration-map.csv`](reports/sha-migration-map.csv) |

---

## Wave 2 Findings (`spike/m0-wave2`, Candidate `faa53f10` — `DEC-003` Disposition)

- **Wave 2 Decision Record**: [`DEC-003`](../docs/decisions/DEC-003-wave2-conditional-closure.md) (`SP-04`, `SP-09` Windows, `SP-10`, `SP-11` Conditionally Accepted; **`SP-08` `REWORK_REQUIRED` Retained**).

| Finding ID | Source | Severity | Scope | Status / Disposition | Follow-Up Target | Reference |
|---|---|---|---|---|---|---|
| **`CDX-W2-001..010`**, **`CDX-W2-011..015`** | Codex | Blocking / Non-Blocking | `SP-04`, `SP-08` (R1–R2), `SP-09`, `SP-10`, `SP-11` | **ALL RESOLVED** across Rounds 2 & 3 (`4d44a80`, `faa53f1`) | Closed (`SP-04/09/10/11` Conditionally Accepted in `DEC-003`) | [wave2-faa53f1/SUMMARY.md](reports/wave2-faa53f1/SUMMARY.md) |
| **`CLD-W2-001..006`**, **`CLD-W2-024`** | Claude | Blocking | `SP-04`, `SP-08`, `SP-09`, `SP-10`, `SP-11` | **ALL RESOLVED** in Claude Round 3 (`PASS_WITH_CONSTRAINTS`, `0` blocking) | Closed in Claude (`faa53f1`) | [claude/raw-report.md](reports/wave2-faa53f1/claude/raw-report.md) |
| **`CDX-W2-030`** | Codex | **Blocking (Static Analysis — Unresolved)** | `SP-08` `open_confined_write_file` parent `FILE_SHARE_WRITE` | **NOT RESOLVED (`SP-08` `REWORK_REQUIRED`)**: 59,555 empirical fuzz attempts (`0` escapes) do NOT substitute for structural proof against concurrent `FSCTL_SET_REPARSE_POINT` parent mutation. Mandatory pre-M0 security probe + M1 contract comparing `NtCreateFile(RootDirectory)`, parent handle lock without `FILE_SHARE_WRITE`, and reparse-junction race defense. | **`SP-08` Security Probe (Pre-M0 Gate)** & `M1 Security Broker` | [`DEC-003`](../docs/decisions/DEC-003-wave2-conditional-closure.md) |
| **`CLD-W2-028`** | Claude | Non-Blocking -> **Mandatory Contract** | `SP-08` NTFS ADS (`.env:x`) | Block Windows Alternate Data Stream (`:stream`) bypasses in secret matcher & broker | **`SP-08` Security Probe** & `M1 Security Broker` | [`DEC-003`](../docs/decisions/DEC-003-wave2-conditional-closure.md) |
| **`SP08-L2L3-REQ`** | Spec / `SP-08` | **Mandatory Policy Contract** | Real Agent CLI `L2`/`L3` + Creation Isolation + Delegation Cap | Real-agent (`claude`/`codex`/`agy`) `L2`/`L3` isolation = `Not Verified`; enforce creation-time isolation & delegation ceiling; **unattended `Autonomous` and related `Custom` remain denied** until verified | **`SP-08` Follow-Up** & `M1 Security Broker` | [`DEC-003`](../docs/decisions/DEC-003-wave2-conditional-closure.md) |
| **`SP10-GIX-LIC`** | Spec / `SP-10` | **Evaluation Item** | `git2`/`libgit2` vs `gix` | Keep `git` CLI primary + Hybrid direction; run minimal `gix` probe (50-repo status, history, sort parity, Korean path, worktree, footprint, MIT/Apache-2.0 license) before M0 lock | **Git Engine Probe (`Wave 3` / Track A)** | [`THIRD_PARTY_NOTICES.md`](../THIRD_PARTY_NOTICES.md) |
| **`CDX-W2-016` / `CLD-W2-025`** | Codex / Claude | Non-Blocking | `SP-09` `App.tsx` move counter timing | Increment completion counter post-`invoke` fulfillment | `M4` Desktop Workspace | [wave2-4d44a80/SUMMARY.md](reports/wave2-4d44a80/SUMMARY.md) |
| **`CDX-W2-031..032`**, **`CLD-W2-025..031`** | Codex / Claude | Non-Blocking | `SP-04`, `SP-08`, `SP-10` | Regression coverage edge cases (`P8` explicit skip logging, `spawn_pane` injection, `assert_eq!` macro phrasing, temp dir cleanup) | `M1` Hardening Suite | [wave2-faa53f1/SUMMARY.md](reports/wave2-faa53f1/SUMMARY.md) |
