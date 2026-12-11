# Independent Codex Targeted Review — M0 Wave 1 Track A Remediation

You are **Codex**, acting as the **independent code, architecture, security, and reliability reviewer** for Skiff.
You are running in an **isolated read-only Git worktree**. Do NOT edit or create any repository files.

## Mandatory Preconditions & Targeted Scope
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**.
2. Read the specification baselines (`SKIFF_FINAL_DESIGN/AGENTS.md`, `docs/02-architecture.md`, `docs/03-delivery.md`, `docs/04-acceptance.md`) as needed for this targeted review.
3. **Targeted Scope Rule**: Do **NOT** repeat a full Wave 1 review of previously passed, unchanged spikes (`Wave 0`, `SP-01`, `SP-02`, `ADR-001`, `ADR-002`). Review **ONLY** the Track A remediated findings and their direct regression surface in `SP-05`, `SP-03`, `ADR-003`, `ADR-004`, and `spikes/m0/provenance-manifest.json`:
   - **`CDX-021` (High, `SP-05`)**:
     - Inspect `BackupStoreLock` and `online_backup_with_blobs_internal` (`spikes/m0/SP-05/src/lib.rs`, `src/main.rs`).
     - Verify whether a backup-store-level canonicalized exclusive OS lock (`std::fs::canonicalize` + Windows `share_mode(0)`) serializes publish and failure cleanup across threads/processes and path aliases (junction/`..`/mixed case), releases cleanly on hard process abort/kill, and never deletes already-completed backups' blobs.
     - Judge resolution explicitly against the deterministic concurrency-failure & cross-process crash recovery tests in `spikes/m0/SP-05/tests/persistence_tests.rs`.
   - **`CDX-024` (Medium, `SP-05`)**:
     - Verify `--crash-probe backup_staging_abort` writes a durable pre-abort checkpoint file immediately before `std::process::abort()` and exits with distinct non-abort code `42` if execution returns prematurely, with both positive and negative tests.
   - **`CDX-006` (Medium, `SP-03`)**:
     - Inspect `classify-matrix.mjs` & `test-classifier.mjs` for Codex MCP structural `mcp_tool_call` + `agent_message` verification, Cancel non-zero/signal + no kill-error + no premature terminal completion verification, and AGY `classifyAgyStream` strict final `result` / no unclosed `ACTIVE` steps check.
   - **`CDX-014` (Medium, `SP-03` & Provenance)**:
     - Verify `run-probes.mjs` Claude `09-live-input` uses `formatCmd("claude", liArgs)` + `stdin_payload_sha256`, `provenance-manifest.json` accurately records hashes & `historical_evidence_limitations`, and `SP-03/report.md` honestly documents preserved Round 0/1 abbreviated logs without fabrication.
   - **`CLD-021` (Medium, `SP-03`)**:
     - Verify `sanitizeShareableLogContent()` (`sp03-allowlist-v1` + non-fixture Codex MCP redaction) stripped personal `mcp_servers`, `skills`, `plugins`, `slash_commands`, `memory_paths`, `powershell_path`, `messaging_socket_path`, and non-fixture Codex MCP warnings from `spikes/m0/SP-03/raw/`.

## Required Output Format
1. **Verification Header**: Verified `git rev-parse HEAD`, base comparison (`4a2e999`), OS/environment.
2. **Track A Finding Resolution Table**: `CDX-021`, `CDX-024`, `CDX-006`, `CDX-014`, `CLD-021` (`Resolved` / `Still Open` / `Regressed`) + exact file:line & test evidence.
3. **Direct Regression Assessment**: `SP-05`, `SP-03`, `ADR-003`, `ADR-004`, `provenance-manifest.json` (`Acceptable` / `Needs Rework`) + confirm `SKIFF_FINAL_DESIGN/` diff is empty.
4. **Structured Findings (if any open/new)**: If any blocking issue exists, include concrete design alternatives (no repeated auto-patching will occur on Track A).
5. **Targeted Gate Recommendation**: `APPROVE_TRACK_A_TARGETED` | `REWORK_REQUIRED` | `BLOCKED`.
