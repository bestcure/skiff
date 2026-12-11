# Current Approved Task Scope

- **Phase**: M0 — Wave 1 Independent Verification & Orchestration Harness Setup
- **Candidate SHA**: `abd7f23eb4db8a357cadc08b76ab62e4e765296a`
- **Branch**: `spike/m0-wave1`
- **Max Rework Iterations**: `3`

## In Scope
1. Configure `.orchestration/` development-support harness (PowerShell scripts, verifier prompts, status/workflow docs).
2. Verify orchestration prerequisites on Windows (Codex CLI & Claude Code CLI availability, detached Git worktree isolation, non-bypass permissions, timeout/failure handling).
3. Execute independent Codex review (`SKIFF_FINAL_DESIGN/prompts/M0-CODEX.md`) and independent Claude Code verification (`SKIFF_FINAL_DESIGN/prompts/M0-CLAUDE.md`) sequentially against Candidate SHA `abd7f23eb4db8a357cadc08b76ab62e4e765296a`.
4. Archive unmodified raw reports and produce `SUMMARY.md` and updated `STATUS.md`.

## Out of Scope (Approval Required)
- M0 Wave 2 (`SP-04`, `SP-08`, `SP-09`, `SP-10`, `SP-11`)
- M1 product implementation
- Approving `Proposed` ADRs (`ADR-001`..`ADR-004`) or locking technology stack
- Modifying `SKIFF_FINAL_DESIGN/`
- `git push` or `git merge`
