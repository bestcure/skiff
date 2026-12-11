# M0 Wave 1 Track A Targeted Verification Summary (`ea1c7b1f814615f7aee38b1622bfd01ebf68693d`)

- **Candidate SHA Verified**: `ea1c7b1f814615f7aee38b1622bfd01ebf68693d` (Branch `spike/m0-wave1`, Base `4a2e999231486baea66951f8f100bb0b2e5e7572`)
- **Verification Mode**: Targeted 1x remediation & verification (no full re-run of unchanged passing `Wave 0`, `SP-01`, `SP-02`, `ADR-001`, `ADR-002`)
- **Agent Execution Policy**: Non-bypass read-only Codex (`-s read-only`) + non-bypass read-only Claude Code (`dontAsk`, `--disallowedTools Edit,Write,NotebookEdit`), sequential in isolated worktrees
- **Track A Overall Gate**: **`REWORK_REQUIRED`** (or accept documented exceptions / design alternatives at User Gate)
  - **Codex Gate Recommendation**: **`REWORK_REQUIRED`** (`af64cca1a60a3595af1aeec6dc60949cc45507d2c7e45c6dba4f30b243ff3c0c`, `165.2s`, exit `0`) — 4 of 5 findings resolved; `CDX-006` (Medium) remains open.
  - **Claude Code Gate Verdict**: **`PASS_WITH_CONSTRAINTS`** (`61c062336e4513e9cacbc9627a96ff2057347e1276033b7eafa2a571b41ba052`, `797.6s`, exit `0`, denials `0`) — all 5 items passed/passed with constraints; 4 non-blocking findings (`CLD-024`, `CLD-025`, `CLD-026`, `CLD-027`) + pre-`4a2e999` history cleanup (`CLD-015`).

---

## 1. Per-Finding Resolution Status

| Finding ID | Target | Codex Verdict | Claude Code Verdict | Independent Evidence & Notes |
|---|---|---|---|---|
| **`CDX-021`** (High) | `SP-05` Backup Publish Race | **Resolved — Windows scope** | **Passed with Constraints (`CLD-024`)** | `BackupStoreLock` (`std::fs::canonicalize` + Windows `share_mode(0)`) serializes publish & cleanup (`PublishCleanupGuard` dropped before `_store_lock`). Deterministic concurrency failure test & cross-process junction/`..` alias crash recovery passed (`12/12` `cargo test`). Claude mutation testing caught lock-bypass mutation, but noted `persistence_tests.rs:1026-1030` relies on Backup 2 re-copying blob A if deleted (`CLD-024`, test assertion gap while actual code preserved blob A in Claude's extra test). Non-Windows locking remains an in-process stub. |
| **`CDX-024`** (Medium) | `SP-05` Crash Probe Checkpoint | **Resolved** | **Passed** | `crash_probe_backup_staging_abort` syncs `REACHED_BACKUP_STAGING_ABORT_CHECKPOINT\n` before `std::process::abort()`; premature return exits `42`. Both positive and negative tests pass; Claude verified both code mutations fail the test suite. |
| **`CDX-006`** (Medium) | `SP-03` Matrix Classifier Edge Cases | **Still Open (Medium)** | **Passed with Constraints (`CLD-025`)** | Previously cited 3 cases pass (`test-classifier.mjs`), **but Codex & Claude both reproduced remaining classifier gaps on synthetic inputs**: (1) `mcp_tool_call` with `status: "completed"`, `error: null`, and `result.isError: true` containing the echo text; (2) non-zero cancel log with terminal `turn.failed` / AGY `error` + `killedAtMs`, plus `run-probes.mjs` suppressing `taskkill` errors instead of recording `kill_exit`; (3) AGY `ACTIVE` step omitting `step_index` or `state` before `result`. |
| **`CDX-014`** (Medium) | `SP-03` Command Metadata & Provenance | **Resolved with disclosed historical limitations** | **Passed with Constraints (`CLD-027`)** | `run-probes.mjs` fixed for `09-live-input` + `stdin_payload_sha256`; `provenance-manifest.json` (`--verify` passed: 50 sources, 54 raw files) & `SP-03/report.md` §4-4 honestly list 19 preserved Round 0/1 partial logs without fabrication. Claude noted minor low-severity gaps (`formatCmd` empty arg `""`, 3 `pty` header descriptions, 4 provenance label mismatches `CLD-027`). |
| **`CLD-021`** (Medium) | `SP-03` Shareable Log Allowlist | **Resolved** | **Passed with Constraints (`CLD-026`)** | `sanitizeShareableLogContent()` (`sp03-allowlist-v1` + non-fixture Codex MCP redaction) cleaned all committed `raw/` logs (`0` leaks across all 37 raw logs). Pre-`4a2e999` history cleanup (`CLD-015`) executed separately after Track A; 2 synthetic sample names noted in `test-classifier.mjs` (`CLD-026`). |

---

## 2. Unpatched Open / Non-Blocking Findings & Design Alternatives (1x Loop Limit Observed)

Per the approved **Track A 1x limit**, no automatic patch loop is run after this review. Open items and recommended design paths for user decision / M1 follow-up:

1. **`CDX-006` + `CLD-025` (Medium — `classify-matrix.mjs` / `run-probes.mjs` / `ADR-003`)**:
   - **Option A (Targeted M0/SP-04 contract refinement)**: Update `run-probes.mjs` to log actual `taskkill` outcome (`kill_exit=<code>`), tighten `verifyCodexMcpSuccess` to reject `item.result?.isError === true`, reject `turn.failed` / malformed step events without `step_index`/`state`, and narrow `ADR-003` wording to match exact verified contracts.
   - **Option B (Downgrade unverified cancel/MCP cases)**: Classify `cancel` as `unknown` across all 3 CLIs until `SP-04` ConPTY/job-object termination proves process-tree exit cleanly.
2. **`CLD-024` (Medium — `SP-05` test assertion precision)**:
   - Code is confirmed safe; add a no-follow-up-copy pre-existing-blob assertion (`FailBackupWithoutBackup2`) + `copied_blob_count == 1` check in M1 persistence test suite (or pre-M0 integration).
3. **`CLD-026` / `CLD-027` (Low — hygiene & provenance metadata labels)**:
   - Replace sample connector/skill strings in `test-classifier.mjs` with synthetic strings, normalize empty args in `formatCmd`, and align provenance labels at the next provenance regeneration.

---

## 3. Raw Artifacts (Unmodified)

- Codex Raw Report: [`codex/raw-report.md`](codex/raw-report.md) (`sha256: af64cca1a60a3595af1aeec6dc60949cc45507d2c7e45c6dba4f30b243ff3c0c`)
- Codex Metadata: [`codex/meta.json`](codex/meta.json)
- Claude Code Raw Report: [`claude/raw-report.md`](claude/raw-report.md) (`sha256: 61c062336e4513e9cacbc9627a96ff2057347e1276033b7eafa2a571b41ba052`)
- Claude Code Metadata: [`claude/meta.json`](claude/meta.json)
