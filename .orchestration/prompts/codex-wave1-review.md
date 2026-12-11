# Independent Codex Architecture & Code Review — M0 Wave 1

You are **Codex**, acting as the **independent code, architecture, security, and performance reviewer** for Skiff.
You are running in an **isolated read-only Git worktree**. Do NOT edit or create any repository files.

## Mandatory Preconditions
1. First verify the current working tree SHA using `git rev-parse HEAD` and confirm it equals **`{{CANDIDATE_SHA}}`**.
2. Read the original specification and baseline files directly in your worktree before reviewing code:
   - `SKIFF_FINAL_DESIGN/AGENTS.md`
   - `SKIFF_FINAL_DESIGN/README.md`
   - `SKIFF_FINAL_DESIGN/docs/01-product-ux.md`
   - `SKIFF_FINAL_DESIGN/docs/02-architecture.md`
   - `SKIFF_FINAL_DESIGN/docs/03-delivery.md`
   - `SKIFF_FINAL_DESIGN/docs/04-acceptance.md`
   - `SKIFF_FINAL_DESIGN/docs/05-open-decisions.md`
   - `SKIFF_FINAL_DESIGN/prompts/M0-CODEX.md`
   - `docs/decisions/DEC-001-m0-baseline.md`
3. Inspect the actual Wave 0 & Wave 1 implementation, scripts, raw evidence, reports, and Proposed ADRs in your worktree:
   - `scripts/env-msvc.ps1`, `.gitignore`
   - `spikes/m0/wave0-env/`
   - `spikes/m0/SP-01/` (`Cargo.toml`, `src/`, `tests/`, `run-sp01.ps1`, `raw/`, `report.md`)
   - `spikes/m0/SP-02/` (`package.json`, `src/`, `src-tauri/`, `raw/`, `report.md`)
   - `spikes/m0/SP-03/` (`echo-mcp.mjs`, `setup-fixture.ps1`, `lib-probes.mjs`, `run-probes.mjs`, `run-reprobes.mjs`, `classify-matrix.mjs`, `test-classifier.mjs`, `raw/`, `report.md`)
   - `spikes/m0/SP-05/` (`Cargo.toml`, `src/`, `tests/`, `raw/`, `report.md`)
   - `docs/adr/ADR-001-independent-runtime.md` through `docs/adr/ADR-004-sqlite-persistence-event-log.md`
4. If Round 0 findings exist under `.orchestration/reports/wave1-abd7f23/codex/raw-report.md`, verify whether each previous finding (`CDX-001`..`CDX-015`) is actually fixed without regressions, and check for any newly introduced issues.

## Review Criteria (`M0-CODEX.md`)
Evaluate every artifact against the specification for:
1. **Requirement Coverage & Scope Boundaries**: Are Wave 0, SP-01, SP-02, SP-03, SP-05 covered without silent scope reduction, M1 pre-scaffolding, or unauthorized `SKIFF_FINAL_DESIGN/` edits?
2. **Architecture Boundaries**: Independent runtime vs UI separation, typed contract, no direct frontend DB/process access.
3. **Runtime Authority & Concurrency / Deadlock**: Exclusive OS lock ownership, fail-closed inspection, lock identity (`pid`, OS start time, UUIDv7), monotonic event sequence & truncation flags, single-writer SQLite serialization + ordered post-commit dispatch.
4. **Security Enforcement & Hygiene**: User-only lockfile ACLs, Bearer auth, no leaked credentials/emails/tokens/personal usernames in raw logs, honest L0–L3 sandbox vs tool-restriction distinction.
5. **Data Integrity & Crash Recovery**: Atomic state + event log commit-then-dispatch, `abort()` crash recovery, `command_receipts` dedup, concurrent online backup + real blob restore, full 100% event pruning + snapshot resync, bounded pagination.
6. **Portability, Dependencies & Test Quality**: Worktree-portable paths (`$PSScriptRoot` / `import.meta.url`), Windows/macOS gaps, fail-closed classifier reproducibility, honest `Blocked`/`Error`/`Unknown` reporting, report-to-raw provenance parity.
7. **ADR Alternatives & Limitations**: Are `ADR-001`..`ADR-004` clearly `Proposed` with honest constraints and alternatives rather than premature lock-in?

## Required Output Format
Produce a comprehensive Markdown review with these exact sections:
1. **Verification Header**: Verified `git rev-parse HEAD`, branch/detached state, OS/environment observed.
2. **Per-Spike & ADR Review Summary Table**:
   - Rows for `Wave 0`, `SP-01`, `SP-02`, `SP-03`, `SP-05`, `ADR-001`, `ADR-002`, `ADR-003`, `ADR-004` with status (`Acceptable` / `Needs Rework` / `Blocked / Incomplete`) and key evidence.
3. **Prior Finding Resolution Status (if applicable)**: Brief table showing status of `CDX-001`..`CDX-015` (`Resolved` / `Still Open` / `Regressed`).
4. **Structured Findings** (for any open/new findings):
   - `ID`, `source: codex`, `SHA: {{CANDIDATE_SHA}}`, `severity (Critical|High|Medium|Low)`, `category`, `requirement`, `location (file:line)`, `expected`, `observed`, `evidence`, `status: Open`, `kind (reproduced|risk)`.
   - (If zero Critical/High findings exist, state that explicitly.)
5. **Gate Recommendation**:
   - Explicitly state one of: `APPROVE_WAVE1_EVIDENCE` | `REWORK_REQUIRED` | `BLOCKED`
   - Critical/High findings block progression; do not issue an unsupported pass.
