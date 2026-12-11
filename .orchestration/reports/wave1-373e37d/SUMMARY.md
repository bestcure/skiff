# M0 Wave 1 Independent Verification Summary (Round 3 / 3)

- **Candidate SHA**: `373e37d8afde23340110e8e3fb8bc65d4f096f3f`
- **Branch**: `spike/m0-wave1`
- **Generated At**: 2026-12-11T11:55:00+09:00
- **Auto-Rework Iteration**: `3 / 3` (Max limit reached — awaiting user decision)
- **Overall Gate Status**: **`REWORK_REQUIRED`** (`Codex`: `REWORK_REQUIRED` with 1 High & 4 Medium; `Claude Code`: **`PASS_WITH_CONSTRAINTS`** with 0 High, 1 Medium, 3 Low)

## 1. Execution Status & Integrity

| Stage | Status | Elapsed | Worktree Clean | Bypass Flags | Raw Artifact & SHA-256 |
|---|---|---|---|---|---|
| Codex Independent Review (`invoke-codex-review.ps1`) | `COMPLETED` (`REWORK_REQUIRED`) | `361.7s` (`361704ms`) | `true` | `false` (`-s read-only`) | [`codex/raw-report.md`](codex/raw-report.md) (`404e45b1b76f73f731f34379c9d4070a1db25bb7a8565ea52e44a99db8cdf1f4`) |
| Claude Code Independent Verification (`invoke-claude-verify.ps1`) | `COMPLETED` (`PASS_WITH_CONSTRAINTS`) | `878.0s` (`878041ms`) | `true` (`git status` empty) | `false` (`dontAsk + disallowedTools`) | [`claude/raw-report.md`](claude/raw-report.md) (`9db254a98f93a9875208ef4498f6a24607bd68f62813bc49da0fe5b20e8776fd`) |

> **Baseline & Hygiene Verification (`373e37d`)**: Both Codex (`git diff d23f7e8 HEAD -- SKIFF_FINAL_DESIGN`) and Claude Code verified zero changes to `SKIFF_FINAL_DESIGN/`, zero M1 root scaffolding (`apps/`, `crates/`, `packages/`), all four ADRs remaining `Proposed`, clean worktrees, and **zero PII/secrets in `HEAD`**.

## 2. Per-Artifact Status Summary Across Rounds

| Artifact | Codex (`373e37d`) | Claude Code (`373e37d`) | Notes |
|---|---|---|---|
| **Wave 0** | **Acceptable** | **Passed / Passed with Constraints** | Toolchain/MSVC helper works (paths machine-specific); spec unchanged |
| **SP-01** | **Acceptable** (`ADR-001` **Acceptable**) | **Passed with Constraints** (`run-sp01.ps1` Not Run; Windows-only) | `CDX-001..003`, `CDX-010`, `CLD-011` resolved; 8/8 unit tests + piped EOF verified; non-Windows stubs explicit |
| **SP-02 (Win / macOS)** | **Blocked / Incomplete** (`ADR-002` **Acceptable**) | **Win Passed with Constraints / macOS Blocked** | Warm > 500ms hypothesis (`567–620ms`), `native_accelerator_suppression_verified: false`, macOS Blocked |
| **SP-03** | **Needs Rework** (`ADR-003` **Needs Rework**) | **Passed with Constraints** (`CLD-017` Medium) | `CDX-022`/`CLD-017` AGY nested `result.status` mismatch & `CDX-020` preserved `05-file.log` |
| **SP-05** | **Needs Rework** (`ADR-004` **Needs Rework**) | **Passed with Constraints** (`CLD-019` Low) | `CDX-004`, `CDX-005`, `CLD-012` resolved; new `CDX-021` (High) shared blob dir cleanup + `CDX-023` host scoping |

## 3. Consolidated Findings (`373e37d` — Unmodified)

### 3.1 Blocking Finding (Critical: 0, High: 1 — Source: Codex)
- **`CDX-021`** (**High**, `data-integrity/recovery`, `codex`, `spikes/m0/SP-05/src/lib.rs:833,921`, `docs/adr/ADR-004-sqlite-persistence-event-log.md:14`): While `backup_db_path` refuses existing targets and uses a staging DB, `online_backup_with_blobs` registers destination blobs in `BackupStagingGuard` before copying into a shared `blobs_dst_dir`. If a backup sharing an existing `blobs_dst_dir` fails later (e.g., missing blob B), guard cleanup deletes blob A that may already belong to a prior backup. (Fix: stage blobs in an attempt-owned directory or track only newly created blob files / avoid overwriting existing verified blobs.)

### 3.2 Medium Findings (Medium: 4 Codex + 1 Claude [overlapping `CDX-022`/`CLD-017`])
- **`CDX-022` / `CLD-017`** (Medium, `SP-03/classify-matrix.mjs:31-37,351`, `capability-matrix.json:139-142`, `report.md:28`, `ADR-003:14`): `getStrictAgySuccess` looks only for top-level `status === "SUCCESS"`, whereas `raw/agy/03-stream.log` wraps completion inside `{"event":"result","result":{"status":"SUCCESS","response":"STREAM_OK\n"}}`. Thus the regenerated matrix marked `agy.stream` as `"error"` while `report.md` and `ADR-003` claim `"supported"`.
- **`CDX-020`** (Medium, `SP-03/classify-matrix.mjs:199,371`, `report.md:42`, `raw/claude/05-file.log:1`, `raw/agy/05-file.log:1`): Although `run-probes.mjs` was fixed not to disclose `SKIFF_SP03_FILE_TOKEN_9481`, preserved Round 0 raw logs (`claude/05-file.log`, `agy/05-file.log`) came from the old prompt with `COMMAND: ...`, so non-disclosure requires either re-probing with an undisclosed token or downgrading Claude/AGY `file` until re-probed.
- **`CDX-023`** (Medium, `SP-05/src/lib.rs:628,650,721,762`): `events`, `host_state`, and `command_receipts` filter by `host_id`, whereas `conversations`/`messages` and snapshot queries filter only by `created_seq <= watermark` (reproduced via SQL test where host B seq 1 + host A seq 2 returned host B state under host A's snapshot). Either persist/enforce one authoritative `host_id` per store DB or scope `conversations`/`messages`/snapshot queries by `host_id`.
- **`CDX-014`** (Medium, `SP-01/report.md:4`, `SP-03/report.md:43`, `SP-05/report.md:4`): Reports reference parent revision `e41ff49 -> Round 3` rather than a full source-content manifest matching tested dirty trees; Codex sandbox still uses descriptive display string, live-input logs omit stdin payload provenance, and 16 preserved Round 0 SP-03 headers retain `...`.

### 3.3 Low Findings & Carryover Notes (Source: Claude Code)
- **`CLD-018`** (Low, `SP-01/run-sp01.ps1`): Fixed output path `raw/` modifies tracked files when invoked directly (independent verifier cannot run `run-sp01.ps1` without dirtying worktree; consider optional `-RawDir`).
- **`CLD-019`** (Low, `SP-05`): Opening `backup.db` with `PersistenceStore::open` creates `.writelock` and updates WAL metadata, mutating `db_sha256` after backup; `db_sha256` restore check should run before read-write store open.
- **`CLD-020`** (Low, `SP-02/report.md:3-7`): `SP-02/report.md` omits tested revision SHA.
- **`CLD-015`** (Low carryover, `security/PII`): `HEAD` (`373e37d`) and `e41ff49` contain 0 PII hits, while earlier ancestor commits (`2c0982f`, `abd7f23`, `7b28fdd`) retain personal Windows profile paths in local Git history (history rewrite requires explicit user approval before any push).

### 3.4 Blocked Items (Unverified)
- **SP-02 macOS Shell & Native Cmd Shortcuts**: **`Blocked`** (no macOS host accessible locally; step-by-step reproduction instructions in `claude/raw-report.md` §5).
- **SP-01 / SP-05 Non-Windows POSIX Locks & ACLs**: Unimplemented stubs (`#[cfg(not(windows))]`) documented in `ADR-001` & `ADR-004`.

## 4. Next Action (User Decision Required)
- Round 3/3 auto-rework limit has been reached; **no Wave 2 or M1 work, no ADR approval, and no Git push/merge** is executed automatically.
- User approval/direction is requested on:
  1. Whether to authorize a targeted final patch (`CDX-021`, `CDX-022`/`CLD-017`, `CDX-023`, `CDX-020` downgrade/re-probe, `CDX-014` manifest) + clean single verification pass, OR accept scoped constraints on `SP-01`/`SP-02(Win)` while fixing only `SP-03`/`SP-05`.
  2. Running the macOS reproduction steps on an actual MacBook to close **Blocked** `SP-02` macOS verification.
  3. Whether to sanitize local ancestor commit history (`CLD-015`) prior to any future remote push.
