# Skiff M0 Finding Register

Tracks independent verification findings from Codex CLI and Claude Code CLI, their classification, conditional acceptance decisions, and downstream engineering obligations (`SP-04`, `SP-08`, `M1+`).

---

## Wave 1 Findings (`spike/m0-wave1` @ `4db7271e` / pre-rewrite `ea1c7b1f`)

| Finding ID | Source | Severity | Scope | Status / Disposition | Follow-Up Target | Reference |
|---|---|---|---|---|---|---|
| **`CDX-021`** | Codex | High | `SP-05` Backup Publish Race | **Conditionally Accepted (Windows)** via `BackupStoreLock`; POSIX `flock` deferred | `M1` POSIX Lock / MacBook | [`DEC-002`](../docs/decisions/DEC-002-wave1-conditional-closure.md) |
| **`CDX-024`** | Codex | Medium | `SP-05` Crash Probe Checkpoint | **Accepted** (durable checkpoint + exit `42`) | Closed | [`DEC-002`](../docs/decisions/DEC-002-wave1-conditional-closure.md) |
| **`CDX-014`** | Codex | Medium | `SP-03` Command Metadata & Provenance | **Conditionally Accepted** (`Historical Evidence Limitation` disclosed) | Closed (`CLD-027` Minor) | [`DEC-002`](../docs/decisions/DEC-002-wave1-conditional-closure.md) |
| **`CLD-021`** | Claude | Medium | `SP-03` Shareable Log Allowlist | **Accepted** (`sp03-allowlist-v1` + Wave 1 history cleaned) | Closed (`Public Launch`) | [`DEC-002`](../docs/decisions/DEC-002-wave1-conditional-closure.md) |
| **`CDX-006`** | Codex | Medium | `SP-03` Classifier Edge Cases (`result.isError`, `turn.failed` cancel, AGY missing `step_index`/`state`) | **Open — Combined Policy Accepted (`Option A + B`)**: keep unverified states `Unknown`/`Error`; align `ADR-003`; enforce strict runner/classifier contracts | `SP-04`, `SP-08`, `M1 Agent Adapter` | [`DEC-002`](../docs/decisions/DEC-002-wave1-conditional-closure.md) |
| **`CLD-024..027`** | Claude | Low–Med | `SP-03` / `SP-05` assertion & log polish | **Resolved / Registered for M1** (`CLD-026` cleaned prior to public launch) | `M1 Persistence Suite` | [Track A `SUMMARY.md`](reports/trackA-ea1c7b1/SUMMARY.md) |
| **`CLD-015`** | Claude | Medium | Wave 1 Git history PII blobs (`2c0982f..7b28fdd`) | **Resolved (`4db7271e` + `0` gitleaks findings)** | Closed | [`sha-migration-map.csv`](reports/sha-migration-map.csv) |

---

## Wave 2 Findings (`spike/m0-wave2`, Candidate `9b948c4` / pre-rewrite `faa53f10` — `DEC-003`)

- **Wave 2 Decision Record**: [`DEC-003`](../docs/decisions/DEC-003-wave2-conditional-closure.md) (`SP-04`, `SP-09` Windows, `SP-10`, `SP-11` Conditionally Accepted; **`SP-08` `REWORK_REQUIRED` Retained**).

| Finding ID | Source | Severity | Scope | Status / Disposition | Follow-Up Target | Reference |
|---|---|---|---|---|---|---|
| **`CDX-W2-001..015`**, **`CLD-W2-001..006`**, **`CLD-W2-024`** | Codex / Claude | Blocking / Non-Blocking | `SP-04`, `SP-08` (R1–R2), `SP-09`, `SP-10`, `SP-11` | **ALL RESOLVED** in Wave 2 Rounds 2–3 | Closed (`DEC-003`) | `spike/m0-wave1`: `wave2-faa53f1/SUMMARY.md` |
| **`CDX-W2-030`** | Codex | **Blocking (`SP-08` Unresolved)** | `SP-08` pathname open w/ `FILE_SHARE_WRITE` | **Kernel Confinement Probe (`SP-08-security-probe` @ `af49cd7`) Accepted; Formal `SP-08` stays `REWORK_REQUIRED`** until real M1 broker integration | `M1 Security Broker` & Agent `L2`/`L3` Validation | [wave3 `SUMMARY.md`](reports/wave3-f9d06f8/SUMMARY.md) |
| **`CLD-W2-028`** | Claude | **Mandatory Contract** | `SP-08` NTFS ADS (`.env:x`) | **Verified in `SP-08-security-probe` (`af49cd7`)** (`:` ADS, hardlink `>1`, dangling symlink blocked); carried into M1 Broker contract | `M1 Security Broker` | [wave3 `SUMMARY.md`](reports/wave3-f9d06f8/SUMMARY.md) |
| **`SP08-L2L3-REQ`** | Spec / `SP-08` | **Mandatory Policy Contract** | Real Agent CLI `L2`/`L3` Isolation | Real-agent (`claude`/`codex`/`agy`) `L2`/`L3` = `Not Verified`; **unattended `Autonomous` and related `Custom` remain Denied** | `M1 Security Broker` | [`DEC-003`](../docs/decisions/DEC-003-wave2-conditional-closure.md) |
| **`SP10-GIX-LIC`** | Spec / `SP-10` | **Evaluation Item** | `git2` vs `gix` | **Completed in `SP-10-gix-probe` (`f9d06f8`, Codex `Acceptable` / Claude `Passed`)**; final choice awaits M0 ADR vote | `Wave 5 Final ADR` | [wave3 `SUMMARY.md`](reports/wave3-f9d06f8/SUMMARY.md) |

---

## Wave 3 Findings (`spike/m0-wave3`, Rounds 1–3: `ba91b41` -> `7efb57c` -> `f9d06f8`)

| Finding ID | Source | Classification | Scope | Final Disposition (R3 @ `f9d06f8`) | Follow-Up / M1 Obligation | Reference |
|---|---|---|---|---|---|---|
| **`CDX-W3-001..004`** | Codex (R1) | Blocking | `SP-06` UUID collisions, TLS sig delegation, public IP/Funnel guard, slow-writer WSS revocation | **CLOSED in R2–R3** (incl. `CDX-W3R2-003` direct `TlsConnector::connect` `BadSignature` & matching-key control) | Closed on `f9d06f8` | [`wave3-f9d06f8/codex/raw-report.md`](reports/wave3-f9d06f8/codex/raw-report.md) |
| **`CDX-W3-005`**, **`CDX-W3R2-001`** | Codex (R1–R2) | Blocking | `SP-07` pre-send draft save & overlapping `flushOfflineDrafts` overwrite race | **CLOSED in R3** (`isFlushing` guard + filter acknowledged `command_id` from latest queue + `localStorage` direct assertion) | Closed on `f9d06f8` | [`wave3-f9d06f8/codex/raw-report.md`](reports/wave3-f9d06f8/codex/raw-report.md) |
| **`CDX-W3-006`**, **`CDX-W3-008`** | Codex (R1) | Blocking | `SP-13` kernel-exclusive `share_mode(0)` lock, 6-way contention, separate `--ui-client` & `--crash-mid-tx` hard kill | **CLOSED in R2–R3** | Closed on `f9d06f8` | [`wave3-7efb57c/codex/raw-report.md`](reports/wave3-7efb57c/codex/raw-report.md) |
| **`CDX-W3-007`**, **`CDX-W3R2-002`**, **`CDX-W3R3-001`** | Codex (R1–R3) | **Blocking (Open — Sole R3 Blocker)** | `SP-13` `restore_from_backup` deleting `target_db` `-wal`/`-shm` before `MoveFileExW` (`lib.rs:489-491`; also noted non-blocking `CLD-W3R3-001`) | **OPEN (`SP-13` stays `REWORK_REQUIRED`)**: `.restore.lock`, single-read SHA verification, unique staging, and `MoveFileExW` on main DB fixed, but `-wal`/`-shm` unlinks before publication risk losing uncheckpointed WAL frames if `MoveFileExW` fails | Require exclusive DB ownership (`runtime.lock`) + pre-replace WAL checkpoint/preserved rollback bundle in M1 Persistence / Wave 3 disposition | [`wave3-f9d06f8/SUMMARY.md`](reports/wave3-f9d06f8/SUMMARY.md) |
| **`CDX-W3-009..010`**, **`CDX-W3R2-004`**, **`CLD-W3-002..006`** | Codex / Claude (R1–R2) | Blocking -> Closed | `SP-12` concurrent flood/Critical/Semaphore throttling, E2E TLS vs 60ms proxy delay, visible-row double-rAF (`0` warnings) | **CLOSED in R2–R3** (`SP-12` / `ADR-012` `Validated with Constraints` / `Acceptable`) | Closed on `f9d06f8` | [`wave3-f9d06f8/codex/raw-report.md`](reports/wave3-f9d06f8/codex/raw-report.md) |
| **`CDX-W3-011..012`**, **`CLD-W3-001`**, **`CLD-W3-007`** | Codex / Claude (R1) | Blocking / Non-Blocking | `SP-10-gix-probe` `add_worktree`/`remove_worktree`, commit-graph parity, transitive licenses | **CLOSED in R2–R3** | Closed (`uluru` notice conditional if selected) | [`wave3-f9d06f8/codex/raw-report.md`](reports/wave3-f9d06f8/codex/raw-report.md) |
| **`CLD-W3-012`** (Round 1 `wave3-ba91b41`) | Claude (R1) | Non-Blocking | `SP-13` non-atomic lock, same-process UI close/TX drop, `auto_retry_eligible` seeded `0` (`ba91b41/claude/raw-report.md:119-122`) | **Code Fixes Verified Closed** (atomic `share_mode(0)`, separate UI/crash workers, `1->0` transition); target WAL window tracked separately under **`CDX-W3R3-001`** | Linked to `CDX-W3R3-001` | [`wave3-ba91b41/claude/raw-report.md`](reports/wave3-ba91b41/claude/raw-report.md) |
| **`CLD-W3-008..011`**, **`013..014`**, **`CLD-W3R3-002..005`** | Claude (R1–R3) | Non-Blocking | M1 protocol hardening (`command_id` payload hash, WS token header vs query, `localStorage` creds, Funnel official header, reload draft check, `0xc0000280` assert, `gix` R3 wording sync) | **Carried Over as Explicit M1 / Final ADR Obligations** (`CLD-W3-009` & `CLD-W3-014` Closed) | M1 Protocol/Client/Broker & Final M0 ADR Prep | [`wave3-f9d06f8/claude/raw-report.md`](reports/wave3-f9d06f8/claude/raw-report.md) |
