# M0 Wave 3 Verification & Remediation Summary

- **Target Branch / Final Candidate SHA**: `spike/m0-wave3` @ **`f9d06f8c1f50bee1f4830b4b714e263e46a0d945`**
- **Rounds Executed**: **3 of 3** (bounded auto-rework cap reached cleanly: Round 1 `ba91b417` -> Round 2 `7efb57ce` -> Round 3 `f9d06f8c`)
- **Independent Original Gate Verdicts (Round 3 @ `f9d06f8c`)**:
  - **Codex CLI (`-s read-only`)**: **`REWORK_REQUIRED`** *(sole residual Blocking finding: `CDX-W3R3-001` in `SP-13` restore publication WAL cleanup; `SP-08-security-probe`, `SP-10-gix-probe`, `SP-06`/`ADR-010`, `SP-07`/`ADR-011` Emulation, and `SP-12`/`ADR-012` all accepted/validated within constraints)*
  - **Claude Code CLI (`dontAsk`, disallowed write tools)**: **`PASS_WITH_CONSTRAINTS`** *(`0` Blocking findings; `5` Non-Blocking notes `CLD-W3R3-001`..`005`)*
- **Policy Enforcement**: Automatic rework loop **STOPPED** at Round 3 per Section 4 (`<= 3` cap). All ADRs (`ADR-001`..`ADR-013`) remain **`Proposed`**. Formal **`SP-08` remains `REWORK_REQUIRED`**, real-agent `L2`/`L3` isolation remains **`Not Verified`**, unattended `Autonomous`/`Custom` remain **Denied**, and M1 (`apps/`, `crates/`, `packages/`) remains **Unstarted**.

---

## 1. Per-Spike & ADR Outcome Matrix

| Spike / Probe | Candidate Ref | Final Verdict | Codex Verdict (R3) | Claude Verdict (R3) | Platform / Scope Qualification |
|---|---|---|---|---|---|
| **`SP-08-security-probe`** (`CDX-W2-030` + `CLD-W2-028`) | `spike/m0-wave3` (`af49cd7`, unchanged in R3) | **Feasibility Probe Accepted (`SP-08` formally `REWORK_REQUIRED`)** | **Acceptable** | **Unchanged (`3/3` in R1)** | Kernel `NtCreateFile(RootDirectory + FILE_OPEN_REPARSE_POINT_NT)` (`NTSTATUS=0xc0000280`), `FILE_SHARE_READ`-only parent pinning, and `:ADS`/hardlink/symlink checks verified on Windows fixture. Real-agent `L2`/`L3` remains `Not Verified`. |
| **`SP-10-gix-probe`** (`gix 0.91.0` comparison) | `spike/m0-wave3` (`7efb57c` / `f9d06f8`) | **Provisional Comparison Complete** | **Acceptable** | **Doc check clean (re-verified in R2)** | Verified `gix` `50`-repo status (`346.76 ms` quiet / `~602 ms` loaded vs `2856 ms` CLI), `100k` w/ commit-graph (`9.49 ms` vs `57.21 ms` CLI, 500-OID parity before & after asserted), skewed-merge `DateOrder` parity, Korean UTF-8 path, `add_worktree`/`remove_worktree(Force::Never)`, and conditional `MPL-2.0` (`uluru`) notice if chosen. `git` CLI remains needed before commit-graph & for `prune`/`move`/`repair`. |
| **`SP-06` + `ADR-010`** (Remote Protocol) | `spike/m0-wave3` (`f9d06f8`) | **Validated with Constraints (Windows Loopback)** | **Validated with Constraints** | **Passed `3/3` (`0` warnings)** | Loopback default, public IP/`0.0.0.0`/Funnel-header guard across routes, `rustls` cryptographic signature verification (`BadSignature` + matching-key control), `Tailnet != Auth` (`401`), collision-free full UUIDv4 concurrent pairing, `ReadOnly` RBAC, `<1s` WSS close under `4s` slow-writer stall (`E2E-19`), `command_id` idempotency, cursor/snapshot fallback, bounded queue backpressure, exclusive `controller_lease`. Real Tailnet Direct/DERP & official Funnel ingress stay **`Blocked`** (Wave 4). |
| **`SP-07` + `ADR-011`** (Mobile / PWA) | `spike/m0-wave3` (`f9d06f8`) | **Validated on Desktop Emulation / iPhone `Blocked`** | **Validated with Constraints** (Emulation) / **`Blocked`** (iPhone) | **Passed `1/1` (`6.3s`)** (Emulation) / **`Blocked`** (iPhone) | Normative `#17171c`/`#c5c8ed`, user-right/agent-left layout, no mobile CLI (`NOT_SUPPORTED_ON_MOBILE`), `textContent` approvals, pre-send `localStorage` draft survival across real `route.abort` + overlapping in-flight flush (`CDX-W3R2-001` fixed), Service Worker (`--ignore-certificate-errors` on local self-signed host). Physical iPhone Safari/PWA TLS/lifecycle remains **`Blocked`** (Wave 4). |
| **`SP-12` + `ADR-012`** (Perf & Governor) | `spike/m0-wave3` (`f9d06f8`) | **Validated with Constraints (Targets Unchanged)** | **Validated with Constraints** | **Passed (`0` warnings)** | Runtime idle `6.96 MB` WS / `1.91 MB` Private (`<= 50MB`), 4-PTY delta `+0.16 MB` (`29.67 MB` shell children accounted separately), concurrent flood `TruncationMarker(17995)`, `Semaphore` admission (`4->1->paused`, `12/12` joined), E2E separated ADE (`0.018ms`) vs loopback TLS (`2.16ms`) vs per-connection `60ms` relay (`77.34ms`), `JoinSet` `2552/2552` soak (`-0.043 MB`), 22-row virtualized visible update double-rAF (`30.7ms`). Initial targets (`50MB`/`200MB`/`1.5s`/`500ms`) unchanged (`SP-02` warm `567–593ms` & `827.6MB` Edge CDP tree disclosed). |
| **`SP-13` + `ADR-013`** (Recovery / Resilience) | `spike/m0-wave3` (`f9d06f8`) | **`REWORK_REQUIRED` (`CDX-W3R3-001` Restore WAL Window)** | **`REWORK_REQUIRED`** (`CDX-W3R3-001`) | **Passed `2/2` (`0` warnings)** (`CLD-W3R3-001` Non-Blocking note) | Kernel `share_mode(0)` 6-way contention (`1` winner/`5` losers), separate `--ui-client` survival, `--crash-mid-tx` (`BEGIN IMMEDIATE`) worker hard-kill recovery, PID-reuse defense, `UnknownOutcome` `1->0`, `MoveFileExW` replacement over existing sentinel DBs verified. Sole blocker: deleting `target_db`'s `-wal`/`-shm` before `MoveFileExW` risks losing uncheckpointed WAL commits if publication fails. POSIX/macOS `flock`/reboot stay **`Blocked`** (Wave 4). |

---

## 2. Residual Blocking Root Cause & Design Alternative (`CDX-W3R3-001`)

- **Root Cause (`SP-13/src/lib.rs:489-491`)**: `restore_from_backup` acquires `.restore.lock` (excluding other restores, NOT normal DB writers) and deletes `target_db`'s `-wal` and `-shm` sidecars right before `MoveFileExW(staging, target_db)`. If the prior target contained committed transactions only in its WAL and failure/power loss occurs after deleting `-wal` but before `MoveFileExW` finishes, the surviving main file loses those committed WAL frames.
- **Design Alternative for M1 Persistence / Restore Gate**:
  1. Require **exclusive database ownership** (acquire `runtime.lock` / stop all host DB writers before calling restore).
  2. Before deleting sidecars or replacing the main file, open the existing `target_db` safely to run `PRAGMA wal_checkpoint(TRUNCATE)` cleanly (flushing committed WAL frames into main or recovering safely) OR move `<target_db>`, `<target_db>-wal`, `<target_db>-shm` together into a timestamped `<target>.pre-restore-backup` folder and execute recovery-verified `MoveFileExW` publication so interrupted restores can roll back or complete deterministically.
  3. Add a crash/publication-failure test with uncheckpointed target WAL frames verifying old committed state survives on aborted restore.

---

## 3. Evidence Paths (`spike/m0-wave1` & `spike/m0-wave3`)

- Wave 3 code/ADRs/raw logs (`spike/m0-wave3` @ `f9d06f8`, local pending user push approval): `spikes/m0/{SP-08-security-probe,SP-10-gix-probe,SP-06,SP-07,SP-12,SP-13}/`, `docs/adr/ADR-010..013`
- Round 1 Reports (`ba91b41`): `spike/m0-wave1`: `.orchestration/reports/wave3-ba91b41/{codex,claude}/raw-report.md`
- Round 2 Reports (`7efb57c`): `spike/m0-wave1`: `.orchestration/reports/wave3-7efb57c/{codex,claude}/raw-report.md`
- Round 3 Reports (`f9d06f8`): `spike/m0-wave1`: `.orchestration/reports/wave3-f9d06f8/{codex,claude}/raw-report.md`
