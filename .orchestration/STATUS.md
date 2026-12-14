# Skiff — Orchestration Status (`M0 Technical Validation`)

Single Entry Point for Skiff project validation status, independent verifier verdicts, and active user approval gates.

## 1. Current State Summary
- **Current Milestone**: `M0 — Technical Validation` (Product implementation `apps/`, `crates/`, `packages/`: **Not Started**)
- **Current Wave**: **Wave 3** (3-round bounded auto-rework cycle **Completed / Stopped at cap** — awaiting User Disposition)
- **Active Branch (`Wave 3`)**: `spike/m0-wave3` (Local branch pending push approval)
- **Latest Wave 3 Candidate SHA**: `f9d06f8c1f50bee1f4830b4b714e263e46a0d945`
- **Public Governance / Docs Entry Branch**: `main` / `develop` (`spike/m0-wave1` holds archived reports & prompts)
- **Wave 1 Gate (Windows)**: `Conditional Acceptance` (SHA `4db7271e81af3b1c656cee287650f5c992ca75bb`, [`DEC-002`](docs/verification/DECISIONS/DEC-002-wave1-conditional-closure.md))
- **Wave 2 Gate (Windows)**: `Conditional Acceptance` for `SP-04`, `SP-09` (Win), `SP-10`, `SP-11`; `SP-08` remains `REWORK_REQUIRED` (SHA `faa53f10b0cab8456c61a618a8ec89f9b5b141aa`, [`DEC-003`](docs/verification/DECISIONS/DEC-003-wave2-disposition.md))
- **Wave 3 Gate (Final Round 3 @ `f9d06f8`)**:
  - **Codex (`-s read-only`)**: `REWORK_REQUIRED` (sole residual Blocking finding: **`CDX-W3R3-001`** on `SP-13`)
  - **Claude Code (`dontAsk`)**: `PASS_WITH_CONSTRAINTS` (`0` Blocking, `5` Non-Blocking notes `CLD-W3R3-001`..`005`)
  - **Latest Summary**: [`.orchestration/reports/wave3-f9d06f8/SUMMARY.md`](.orchestration/reports/wave3-f9d06f8/SUMMARY.md)
  - **Finding Register**: [`.orchestration/FINDING_REGISTER.md`](.orchestration/FINDING_REGISTER.md)

## 2. Spike & Probe Status Overview

### Wave 3 & Targeted Probes (`spike/m0-wave3` @ `f9d06f8c1f50bee1f4830b4b714e263e46a0d945`)
| Item | Scope / ADR | Codex R3 Verdict | Claude Code R3 Verdict | Current Status / Key Constraints |
|---|---|---|---|---|
| `SP-08-security-probe` | Safe Handle-Based File Probe (`af49cd7`) | `Acceptable` | Covered in R1/R2 (`Acceptable`) | Proves `NtCreateFile(RootDirectory)` + `GetFinalPathNameByHandleW` + ADS `:stream` rejection + non-writable `FILE_SHARE_WRITE=0` fail-closed. **Note**: Formal `SP-08` remains `REWORK_REQUIRED`; real-agent `L2`/`L3` isolation remains `Not Verified`; unattended `Autonomous` denied (`CLD-W2-028`). |
| `SP-10-gix-probe` | `gix` vs `git2` vs Git CLI Probe | `Acceptable` | Covered in R1/R2 | Read-only status/history parity (0-byte Korean path exact); CLI retains worktree (`add_worktree`/`remove_worktree`) + mutations. `uluru` (`MPL-2.0`) attribution required if `gix` stays in dependency tree. |
| `SP-06` | Remote Protocol (`ADR-010` Proposed) | `Validated with Constraints` | `PASS_WITH_CONSTRAINTS` (`3/3`) | mTLS/TLS SPKI fingerprint pin + loopback/explicit remote mode + pairing token 1-use + lease + cursor/snapshot recovery verified (`TlsConnector::connect` `BadSignature` & match). Real Tailscale/Funnel header + POSIX runtime remain `Blocked`/`Pending Wave 4`. |
| `SP-07` | Mobile / PWA (`ADR-011` Proposed) | `Validated with Constraints` (Emulation) / `Blocked` (iPhone) | `PASS_WITH_CONSTRAINTS` (`1/1`, Edge `390x844`) | Mobile emulation verified (`#17171c`/`#c5c8ed`, pre-send `localStorage`, single-flight `flushOfflineDrafts` + concurrent abort guard). Real iPhone Safari/PWA TLS/install/background suspend remains `Blocked` (Wave 4). |
| `SP-12` | Performance Benchmark (`ADR-012` Proposed) | `Validated with Constraints` | `PASS_WITH_CONSTRAINTS` (`0` warnings) | Release idle `6.957 MB` WS / `1.910 MB` Private; 4-PTY delta `+0.156 MB` (`29.668 MB` children Private); bounded queue/semaphore + backpressure (`2552/2552` soak); visible `30.7ms` render; `0.018ms` ADE / `2.158ms` local TLS vs `77.342ms` 60ms-proxy. Initial `50MB`/`200MB`/`1.5s`/`500ms` targets preserved unchanged. |
| `SP-13` | Recovery / Resilience (`ADR-013` Proposed) | `REWORK_REQUIRED` (`CDX-W3R3-001`) | `PASS_WITH_CONSTRAINTS` (`2/2`) | 6-way `share_mode(0)` contention `1/5`, `--ui-client` survival, `--crash-mid-tx` kill/rollback, `MoveFileExW` sentinel replace pass. **Blocking (`CDX-W3R3-001`)**: `restore_from_backup` in `SP-13/src/lib.rs:489` deletes live target DB `-wal`/`-shm` sidecars *before* `MoveFileExW`, risking target DB corruption if replace fails. POSIX `flock`/`sysctl` blocked until Wave 4. |

### Prior Waves Baseline
- **Wave 1 (`spike/m0-wave1` @ `4db7271`)**: `SP-01`, `SP-02` (Windows), `SP-03` (w/ `CDX-006` contracts), `SP-05` -> **Conditionally Accepted (Windows)**; macOS/POSIX `Blocked`.
- **Wave 2 (`spike/m0-wave2` @ `faa53f1`)**: `SP-04`, `SP-09` (Windows), `SP-10`, `SP-11` -> **Conditionally Accepted (Windows)**; `SP-08` -> **`REWORK_REQUIRED`** (`CDX-W2-030`, `CLD-W2-028`, M1 Security Broker + L2/L3 isolation pending).
- **Proposed ADRs (`ADR-001`..`ADR-013`)**: All remain **Proposed** (none finalized).

## 3. Residual Constraints & Blocking Root Cause
- **Sole Wave 3 Blocking Finding — `CDX-W3R3-001` (`SP-13/src/lib.rs:489`)**:
  - **Root Cause**: `restore_from_backup` unlinks live `<target>-wal` and `<target>-shm` before atomic file replacement, so a failed `MoveFileExW` leaves the existing main DB paired with discarded WAL frames.
  - **Recommended Design Fix**: Verify/stage backup DB + companion `-wal`/`-shm` into an isolated pre-swap staging area (or open-exclusively snapshot/backup), perform atomic swap/rename of the primary DB cleanly, and clean sidecars **only after** commit/swap succeeds (plus clean rollback on swap failure).
- **Platform & Validation Constraints**:
  - **macOS & Physical iPhone**: `Blocked` until Wave 4 physical hardware execution (`SP-01..SP-14`, est. `~50–70 min` per [`docs/verification/macos-platform-repro.md`](docs/verification/macos-platform-repro.md)).
  - **Physical Tailnet / DERP / Funnel**: `Blocked` until cross-device Wave 4 run.
  - **Real Agent `L2`/`L3` OS Sandboxing (`SP-08`)**: `Not Verified`; unattended `Autonomous` & unverified `Custom` execution disabled by policy.

## 4. Pending User Decisions / Approval Gates
1. **Wave 3 (`CDX-W3R3-001`) Disposition**:
   - **Option A**: Conditionally Accept Wave 3 (`SP-06/07/12` + probes) and register `CDX-W3R3-001` as a mandatory M1 Recovery Engine contract (matching Wave 1/2 precedent); OR
   - **Option B**: Authorize a targeted 1-shot `SP-13` R4 patch + focused re-verification before closing Wave 3.
2. **Branch Push (`spike/m0-wave3`)**:
   - Currently kept local pending explicit user approval (`main`, `develop`, `spike/m0-wave1` host synced docs/reports cleanly).
3. **Wave 4 (`SP-14` + MacBook / iPhone Hardware Verification)**:
   - Do **NOT** start until user approves Wave 4 launch and schedules physical MacBook + iPhone test session (`~50–70 min`).
