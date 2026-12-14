# Skiff Multi-Agent Development Orchestration Workflow

> **Scope Separation Notice**: `.orchestration/` is a development-support harness separate from Skiff product code (`SKIFF_FINAL_DESIGN/`, future `apps/`, `crates/`, `packages/`).

## 1. Roles & Responsibilities
- **AGY (Main Orchestrator + Implementation)**: Implements approved scope, fixes defects within approved scope, manages worktree orchestration, collects unmodified verifier outputs, updates `STATUS.md` and `SUMMARY.md`.
- **Codex CLI (Independent Code & Architecture Reviewer)**: Reviews candidate SHA in an isolated read-only Git worktree against `SKIFF_FINAL_DESIGN/` and source code (`SKIFF_FINAL_DESIGN/prompts/M0-CODEX.md`).
- **Claude Code CLI (Independent Functional, Security, E2E & Performance Verifier)**: Executes independent tests, CLI/security/hygiene checks, and verification cases in an isolated Git worktree against `SKIFF_FINAL_DESIGN/` (`SKIFF_FINAL_DESIGN/prompts/M0-CLAUDE.md`).
- **ChatGPT**: Reviews product design alignment and milestone/stage outcomes.
- **User**: Holds final decision and approval authority.

## 2. Execution & Isolation Rules
1. **Headless Authenticated CLIs Only**: Invoke pre-installed, pre-authenticated `codex` and `claude` CLIs directly. Never copy credentials or require/log API keys.
2. **Isolated Worktree per Verifier**: Each verifier runs in a detached Git worktree pinned to the exact **Candidate SHA**.
3. **Direct Spec & Source Inspection**: Prompts point verifiers to `SKIFF_FINAL_DESIGN/` and source files inside their own worktree; verifiers never rely solely on AGY reports.
4. **Immutable Raw Outputs**: Raw stdout/stderr/report files from Codex and Claude Code are stored verbatim under `.orchestration/reports/<run>/` with SHA-256 checksums. Never edit, omit, or soften findings.
5. **No Default Approval/Sandbox Bypass**:
   - Codex runs with `-s read-only` and **must NOT** pass `--dangerously-bypass-approvals-and-sandbox`.
   - Claude Code runs with `--permission-mode dontAsk --permission-prompts none --disallowedTools "Edit,Write,NotebookEdit"` and **must NOT** pass `--dangerously-skip-permissions`.
6. **Sequential Execution for Shared Resources**: Codex review and Claude Code verification run strictly sequentially so performance/CPU/disk/CLI state checks never contend.
7. **Honest Status Recording**: Record `FAILED`, `TIMEOUT`, `UNSUPPORTED`, and `BLOCKED` explicitly; never report non-passing states as passing.

## 3. Automation Flow (Max 3 Rework Iterations)
1. Implement approved task → Commit & pin **Candidate SHA**.
2. Run Preflight checks (CLI resolution, detached worktree, non-bypass permissions, timeout handling).
3. Run **Codex Independent Review** on pinned SHA → archive raw outputs.
4. Run **Claude Code Independent Verification** on pinned SHA → archive raw outputs.
5. Classify findings (`Critical` / `High` = Blocking; `Medium` / `Low` = Non-blocking).
6. If Blocking findings are strictly implementation defects within approved scope (and `iteration < 3`): fix defects, commit **new Candidate SHA**, and re-run independent verification on the new SHA.
7. After **3 iterations** with remaining failures, or if any finding touches an approval boundary, **STOP** and report root causes and alternatives to the user.
8. Generate `SUMMARY.md`, update `STATUS.md`, and wait for user approval.

## 4. Explicit Approval Boundaries (Never Auto-Executed)
AGY and automated scripts must NEVER proceed automatically on:
- Changes to approved product/UX/architecture design (`SKIFF_FINAL_DESIGN/`)
- Finalizing technology stack ADRs (all ADRs remain `Proposed` until user approval)
- Relaxing security policies or permission profiles
- Entering a new Milestone or unapproved Wave (e.g., Wave 2 or M1)
- `git push` or `git merge`
