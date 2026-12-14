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

---

## Wave 3 Round 4 (`SP-13` Single-Shot Remediation @ `ff1e44b`) & `DEC-004`

| Finding ID | Source | Classification | Scope | Final Disposition (`ff1e44b`) | Follow-Up / Gate Impact | Reference |
|---|---|---|---|---|---|---|
| **`CDX-W3R3-001` (Fix)** | Codex (R4) | Closed (`APPROVE_SP13_R4`) | `SP-13` unified `runtime.lock`, zero target WAL pre-delete, verified checkpoint, Online Backup API rollback journal | **Approved by Codex R4 (`0` Blocking)** for Windows M0 remediation | Mechanism verified; `SP-13` still gated by `CLD-W3R4-001` | [`wave3-r4-ff1e44b/codex/raw-report.md`](reports/wave3-r4-ff1e44b/codex/raw-report.md) |
| **`CLD-W3R4-001`** | Claude (R4) | **Blocking (Evidence Defect)** | `SP-13` `--crash-mid-restore` / `FailAfterFirstStep` test (`pages_per_step=1`, small DB) left `-journal` header zeroed (`00`) before kill while report/JSON claimed empirical hot-journal proof | **OPEN (`SP-13` stays `REWORK_REQUIRED`, single-shot cap stopped)** — Claude proved mechanism works on 6,000-page DB (`pages_per_step=1500`, magic `d9 d5 05 f9 20 a1 63 d7`) | Increase test DB/step size & assert `-journal` magic + target file change before Wave 5 or M1 gate; excluded from Wave 4 (`SP-14`) | [`wave3-r4-ff1e44b/claude/raw-report.md`](reports/wave3-r4-ff1e44b/claude/raw-report.md) |
| **`CDX-W3R4-001`**, **`CLD-W3R4-002..006`** | Codex / Claude (R4) | Non-Blocking | `SP-13`: `libc::__errno_location()` missing on macOS (`CLD-W3R4-002`), pre-flight report wording (`CDX-W3R4-001`), orphan `-wal` on absent target, staging cleanup wording, `verify_artifacts` `..` traversal | **Open Non-Blocking Obligations** | Resolve `std::io::Error::last_os_error()` prior to macOS `SP-13` compile; harden M1 recovery broker | [`wave3-r4-ff1e44b/SUMMARY.md`](reports/wave3-r4-ff1e44b/SUMMARY.md) |

---

## Wave 4 Findings (`spike/m0-wave4`, Rounds 1–3: `10aa3af` -> `e51b220` -> `3ee7740`)

| Finding ID | Source | Classification | Scope | Final Disposition (R3 @ `3ee7740`) | Follow-Up / Gate Impact | Reference |
|---|---|---|---|---|---|---|
| **`CDX-W4-001..008`**, **`CLD-W4-001..003`** | Codex / Claude (R1–R2) | Blocking -> Closed in R2–R3 | `PinnedHTTPSConnection` TLS pin + Keep-Alive RTT, detached Wave 1/2 worktrees, `funnel_guard_middleware`, `db.transaction()` structured JSON dedup + `409`, `lease_op_lock`, `since=0` & forced `Lagged` WSS `snapshot_required` w/ `approvals`, async `host.shutdown().await` w/ open WS & `0` leaked temp folders | **CLOSED in R2–R3** (verified across Codex R3 + Claude R3 execution matrices) | Closed on `3ee7740` | [`wave4-3ee7740/SUMMARY.md`](reports/wave4-3ee7740/SUMMARY.md) |
| **`CDX-W4R2-003..005`**, **`CLD-W4R2-001..006`** | Codex / Claude (R2) | Blocking -> Closed in R3 | Tuple dedup `("x:y")` vs `("send_message:x","y")`, `since=0` fallback, lag flood test, explicit dir cleanup assertion, `sed` delimiter crash fixed (`python3` regex passes fixtures), `sp14_host` `shutdown().await`, `busy_timeout=2000` | **CLOSED in R3** (except heredoc stdin wiring tracked in `CDX-W4R3-001`/`CLD-W4R3-001`) | Closed on `3ee7740` | [`wave4-3ee7740/claude/raw-report.md`](reports/wave4-3ee7740/claude/raw-report.md) |
| **`CDX-W4R3-001`**, **`CLD-W4R3-001`** | Codex & Claude (R3) | **Blocking (Open — Cap Reached)** | `spikes/m0/SP-14/kit/run-macbook-wave4.sh:35` `python3 - <<'PY'` consumes heredoc script from stdin, dropping piped log output (`0` bytes) | **OPEN (Auto-rework stopped at 3/3 cap)** | Switch `python3 - <<'PY'` to `python3 -c "..."` + test `bash` pipe before MacBook execution | [`wave4-3ee7740/SUMMARY.md`](reports/wave4-3ee7740/SUMMARY.md) |
| **`CDX-W4R3-002`** | Codex (R3) | **Blocking (Open — Cap Reached)** | `SP-14/tests/cross_device_tests.rs:636` 8 small messages fit in socket buffer; backpressure cancellation under blocked write not forced | **OPEN (Auto-rework stopped at 3/3 cap)** | Force blocked TCP sink / slow consumer during WSS revocation test upon user fix approval | [`wave4-3ee7740/codex/raw-report.md`](reports/wave4-3ee7740/codex/raw-report.md) |
| **`CDX-W4R3-003`**, **`CLD-W4R3-002..006`** | Codex & Claude (R3) | Non-Blocking | Shutdown completion vs observation timing, `sed` fallback gaps, short username/`fc00::`/overlap edge cases, explicit `lease_changed` event assertion, runbook lines 4/76 wording | **Resolved in R4 (`022fe51`)** (except runbook minor/iOS check carried below) | Closed on `022fe51` (`CLD-W4R3-002`/`003`/`005` unattributable pre-IDs mapped in R4) | [`wave4-r4-022fe51/SUMMARY.md`](reports/wave4-r4-022fe51/SUMMARY.md) |

---

## Wave 3 Round 5 (`SP-13` Targeted Closure @ `ef1e1e9`)

| Finding ID | Source | Classification | Scope | Final Disposition (`ef1e1e9`) | Follow-Up / Gate Impact | Reference |
|---|---|---|---|---|---|---|
| **`CLD-W3R4-001`** (lib hooks + large DB proof) & **`CLD-W3R4-002`** (macOS `__errno_location`) | Claude (R5) | **Closed (`PASS_WITH_CONSTRAINTS`)** | `SP-13/src/lib.rs` `last_os_error()` + hot-journal hook invariants (`3/3` x2, Experiments A/B/C) | **Verified by Claude R5 (`0` Blocking)** (`macOS` stays `Blocked`; `CLD-W3R5-004` minor `cfg` polish) | Closed for Claude R5 (`CLD-W3R5-001..006` Non-Blocking) | [`wave3-r5-ef1e1e9/claude/raw-report.md`](reports/wave3-r5-ef1e1e9/claude/raw-report.md) |
| **`CDX-W3R5-001`** | Codex (R5) | **Blocking (New — Single-Pass Cap Stopped)** | `SP-13/src/lib.rs:439` `validate_rel_path` misses `has_root()` on Windows root-relative paths (`\outside.txt`) | **OPEN (`SP-13` stays `REWORK_REQUIRED`)** — real boundary bypass on Windows | Add `!p.has_root()` + test (`Option A`) or enforce in M1 Broker (`Option B`) | [`wave3-r5-ef1e1e9/codex/raw-report.md`](reports/wave3-r5-ef1e1e9/codex/raw-report.md) |
| **`CDX-W3R5-002`** | Codex (R5) | **Blocking (Evidence Gap — Single-Pass Cap Stopped)** | `SP-13/tests/recovery_tests.rs:663` lacks direct target-DB hash check between `kill()`/`wait()` and SQLite reopen | **OPEN (`SP-13` stays `REWORK_REQUIRED`)** — Claude R5 proved externally in Experiment B | Add pre-open post-kill target SHA assertion before M0 Gate | [`wave3-r5-ef1e1e9/SUMMARY.md`](reports/wave3-r5-ef1e1e9/SUMMARY.md) |
| **`CDX-W3R5-003` / `CLD-W3R5-001`** & **`CLD-W3R5-002..006`** | Codex / Claude (R5) | Non-Blocking | Missing in-repo `OrphanTargetWalDetected` test vs `report.md:7`, pre-checkpoint baseline in test check, `raw_os_error()==Some(32)`/`cmd.exe` `cfg(windows)` | **Open Non-Blocking** (Claude Experiment A confirmed guard works externally) | Align test + `report.md` + `#[cfg(windows)]` in next SP-13 touch | [`wave3-r5-ef1e1e9/SUMMARY.md`](reports/wave3-r5-ef1e1e9/SUMMARY.md) |

---

## Wave 4 Round 4 (`SP-14` Targeted Closure @ `022fe51`)

| Finding ID | Source | Classification | Scope | Final Disposition (`022fe51`) | Follow-Up / Gate Impact | Reference |
|---|---|---|---|---|---|---|
| **`CDX-W4R3-001` / `CLD-W4R3-001`**, **`CDX-W4R3-003`**, **`CLD-W4R3-004`** | Codex / Claude (R4) | **Closed in R4** | Standalone UTF-8 `sanitize_log.py` + `test-kit-sanitizer.sh`, single `1.5s` combined shutdown+Close/EOF deadline, explicit `lease_changed` `None` assertion | **CLOSED** (`SP14_KIT_SANITIZER_ALL_PASS`, `2x` `4/4` Release pass, `0` warnings, `0` temp leaks) | Closed on `022fe51` | [`wave4-r4-022fe51/SUMMARY.md`](reports/wave4-r4-022fe51/SUMMARY.md) |
| **`CDX-W4R4-002` / `CLD-W4R4-001`** | Codex & Claude (R4) | **Blocking (New Regression — Cap Stopped)** | `SP-14/src/lib.rs:1321` synchronous `try_send` backlog replay into `64`-slot queue overflows at `> 64` events (Claude reproduced `0/3` delivered @ `260` events) | **OPEN (`SP-14` stays `REWORK_REQUIRED`)** | Use cancellation-aware `out_tx.send` replay or `snapshot_required` fallback (`Option A`) | [`wave4-r4-022fe51/SUMMARY.md`](reports/wave4-r4-022fe51/SUMMARY.md) |
| **`CDX-W4R4-001`** | Codex (R4) | **Blocking (New Race — Cap Stopped)** | `SP-14/src/lib.rs:1258` `if !*rx.borrow()` guard in inner `select!` skips signal raised between dequeue and send poll | **OPEN (`SP-14` stays `REWORK_REQUIRED`)** | Replace guarded `changed()` with `wait_for(|v| *v)` + deterministic test (`Option A`) | [`wave4-r4-022fe51/codex/raw-report.md`](reports/wave4-r4-022fe51/codex/raw-report.md) |
| **`CDX-W4R4-003` / `CDX-W4R4-004`** (`CLD-W4R4-004`) | Codex (Blocking) / Claude (Non-Blocking) | **Blocking (New Launcher Defects — Cap Stopped)** | `kit/start-windows-host.ps1:85,44` deletes caller `-DataDir` directly on exit; `Start-Process` fails if path has spaces | **OPEN (`SP-14` stays `REWORK_REQUIRED`)** — Workaround: omit `-DataDir` or pass empty space-free path | Isolate owned subdir cleanup (`-LiteralPath`) + quote args before general release (`Option A`) | [`wave4-r4-022fe51/SUMMARY.md`](reports/wave4-r4-022fe51/SUMMARY.md) |
| **`CDX-W4R4-005..006` / `CLD-W4R4-002..005`** | Codex & Claude (R3–R4) | Non-Blocking | Assert `ws_queue_overflow_drops >= 1`, parent-shell `MISSING_TOOLS` in `run-macbook-wave4.sh`, physical iPhone `rcgen` TLS trust check | **CLOSED in R5 (`52bce20`)** (`CLD-W4R4-005` original text unlocated in repo) | Closed on `52bce20` (`CLD-W4R4-005` iOS check tracked under Physical Gate) | [`wave4-r5-52bce20/SUMMARY.md`](reports/wave4-r5-52bce20/SUMMARY.md) |

---

## Wave 3 Round 6 (`SP-13` Option A Remediation @ `99f01f2`)

| Finding ID | Source | Classification | Scope | Final Disposition (`99f01f2`) | Follow-Up / Gate Impact | Reference |
|---|---|---|---|---|---|---|
| **`CDX-W3R5-001`**, **`CDX-W3R5-002`**, **`CDX-W3R5-003`** | Codex & Claude (R6) | **Closed in R6** | `validate_artifact_rel_path` (`has_root()`, drive-rel, UNC, ADS, reparse/`mklink /J`), 3-state hot-journal SHA proof, direct orphan `-wal` & escape tests | **CLOSED** (`APPROVE_SP13_WINDOWS` Codex; `2x` `5/5` Release pass, `0` warnings, `0` temp leaks) | Closed on `99f01f2` | [`wave3-r6-99f01f2/SUMMARY.md`](reports/wave3-r6-99f01f2/SUMMARY.md) |
| **`CLD-W3R6-001`** | Claude (R6) | **Blocking (`Security / Data Loss`)** | Absent `<target>` guard checks `<target>-wal` (`lib.rs:862-869`) but omits orphan `<target>-journal`, allowing SQLite to replay stale journal onto newly restored DB | **OPEN (`SP-13` stays `REWORK_REQUIRED` — Single-Pass Cap Stopped)** — Isolated from `SP-14` physical tests | Add `<target>-journal` & `-shm` absent-target guard before Wave 5 / M1 Persistence Broker | [`wave3-r6-99f01f2/claude/raw-report.md`](reports/wave3-r6-99f01f2/claude/raw-report.md) |
| **`CDX-W3R6-001` / `CLD-W3R6-002..004`** | Codex & Claude (R6) | Non-Blocking (`Invalid Technical Evidence` / `Maintainability` / `Product Hardening`) | `SP-13/report.md:25` wording/attribution, stale R4/R5 text in `ADR-013`, verify-to-read TOCTOU & failed post-ckpt `DELETE` mode | **Deferred to M1 / Next Doc Sync** | Tracked for M1 Security & Persistence Broker | [`wave3-r6-99f01f2/SUMMARY.md`](reports/wave3-r6-99f01f2/SUMMARY.md) |

---

## Wave 4 Round 5 (`SP-14` Option A Remediation @ `52bce20`)

| Finding ID | Source | Classification | Scope | Final Disposition (`52bce20`) | Follow-Up / Gate Impact | Reference |
|---|---|---|---|---|---|---|
| **`CDX-W4R4-001`**, **`CDX-W4R4-003`..`006`**, **`CLD-W4R4-001`..`004`** | Codex & Claude (R5) | **Closed in R5** | `wait_flag_true` (`wait_for`), bounded `out_tx.reserve().await` (`260+10` contiguous `1..=270` w/ `0` overflow), `Quote-Win32Arg` + owned `skiff-run-*` subdir cleanup, parent-shell `MISSING_TOOLS`, `overflow_drops >= 1` | **CLOSED** (`PASS_WITH_CONSTRAINTS` Claude **10x** `5/5`, `SP14_KIT_SANITIZER_ALL_PASS`, `SP14_WINDOWS_LAUNCHER_ALL_PASS`, `0` warnings, `0` temp leaks) | Closed on `52bce20` | [`wave4-r5-52bce20/SUMMARY.md`](reports/wave4-r5-52bce20/SUMMARY.md) |
| **`CDX-W4R5-001`** | Codex (R5) | **Blocking (`Core Capability Failure`)** | `append_event` / `handle_commands` release DB mutex before `events_tx.send()`, allowing concurrent multi-thread handlers to broadcast live events out of `seq` order | **OPEN (`SP-14` stays `REWORK_REQUIRED` — Single-Pass Cap Stopped)** | Serialize commit+broadcast under lock or use ordered DB cursor in **M1 Host Outbox** (or Wave 5 prep) | [`wave4-r5-52bce20/codex/raw-report.md`](reports/wave4-r5-52bce20/codex/raw-report.md) |
| **`CDX-W4R5-002` / `CLD-W4R5-001..004`** | Codex & Claude (R5) | Non-Blocking (`Product Hardening` / `Invalid Technical Evidence` / `Maintainability`) | `LIMIT 2001` replay query, `-DataDir` trailing `\` leaves `skiff-run-*` behind safely, empty `skiff-sp14-live-host` note in `MACBOOK_RUNBOOK.md:71`, busy-port message assertion | **Deferred to M1 / Next Kit Polish** | Do not pass trailing `\` to `-DataDir`; fix in M1 Host & Kit | [`wave4-r5-52bce20/SUMMARY.md`](reports/wave4-r5-52bce20/SUMMARY.md) |

---

## M0 macOS Platform Closure (`R1`–`R3`: `2d5a5fb`, `33d7ecc`, `9b3aaad`, `49d041e` — Tree-identical to `c99446f`, `88c2390`, `5cc6e61`, `ac93713`)

| Finding ID | Source | Classification | Scope | Final Disposition (Public `2d5a5fb`/`33d7ecc`/`9b3aaad`/`49d041e`) | Follow-Up / Gate Impact | Reference |
|---|---|---|---|---|---|---|
| **`CDX-MAC-001`..`005`** | Codex (R1 `acc8440`) | **Blocking -> CLOSED (Static & Windows R2/R3)** | `SP-05` leaf DB symlinks, `SP-04` `Drop for PtyHostManager` & `ESRCH` fail-closed `getpgid`, `SP-12` fail-closed child sampling (`Option<f64>`, `exit(1)`), `SP-14/kit` `--dry-run` live-probe guard | **CLOSED** (`SP-05` 12/12, `SP-04` 6/6, `SP-12` exit 0, `SP-14` 5/5 + `test-kit-sanitizer.sh`); macOS runtime awaits physical MacBook | Physical MacBook rerun required | [`macos-closure-r2-b76bea1/SUMMARY.md`](reports/macos-closure-r2-b76bea1/SUMMARY.md) |
| **`CDX-MAC-006..009`**, **`CDX-MAC2-001`**, **`CLD-MAC-002..005`** | Codex & Claude (R1–R2) | Non-Blocking -> Closed (R2–R3) | `ENV_FAIL` rerun selection, immutable SHA worktree binding + Section 7e test, any-entry populated `OUT_DIR` nesting, `O_NOFOLLOW` + checked `fchmod(0o600)` in `SP-01`/`SP-05`/`SP-13`, `latest.txt` dry-run/prereq/explicit guard, `.gitattributes` LF + bash 3.2 empty arrays | **CLOSED** (`SP14_KIT_SANITIZER_ALL_PASS`, `SP-01` 8/8, LF `0` CR; bash 3.2 runtime awaits MacBook) | Physical MacBook rerun required | [`macos-closure-r3-ac93713/SUMMARY.md`](reports/macos-closure-r3-ac93713/SUMMARY.md) |
| **`CLD-MAC-001`** | Claude (R2 `b76bea1`) | **Blocking (`Core Capability Failure`) -> CLOSED in R3 (`33d7ecc` / `88c2390`)** | `SP-04` interactive PTY job-control (`-m`) background children getting separate PGIDs and surviving `kill(-pgid)` | **CLOSED** (`PosixProcessGroup` session-wide `(pgid, sid)` enumeration `proc_listallpids`/`getsid` & `-pgid` kill; Claude R3 WSL model **10/10** non-`setsid` cases `0` survivors; Codex R3 `PASS_WITH_CONSTRAINTS`) | Physical Apple Silicon verification pending | [`macos-closure-r3-ac93713/SUMMARY.md`](reports/macos-closure-r3-ac93713/SUMMARY.md) |
| **`CDX-MAC3-001`**, **`CLD-MAC3-001..005`** | Codex & Claude (R3) | Non-Blocking (`Product Hardening` / `Invalid Technical Evidence`) | `latest.txt` positive-write test, `setsid`-detached descendant isolation vs M1 OS sandbox, post-SIGKILL exit check, late post-reap PID reuse on `terminate_all`, bash 3.2 process substitution in `test-kit-sanitizer.sh`, atomic `create_new` lock JSON write | **Deferred to M1 Product Hardening** | M1 PTY/Runtime Sandbox & Kit | [`macos-closure-r3-ac93713/SUMMARY.md`](reports/macos-closure-r3-ac93713/SUMMARY.md) |
