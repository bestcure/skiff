# Current Approved Task Scope

- **Phase**: M0 — Wave 1 Windows Conditional Closure, Wave 2 Independent Verification (`spike/m0-wave2`), & Public Open Source Repository Preparation
- **Wave 1 Verified SHA (Conditionally Closed — Windows)**: `4db7271e81af3b1c656cee287650f5c992ca75bb` (`ea1c7b1f` pre-rewrite equivalence)
- **Wave 2 Verification Target Branch / Candidate SHA**: `spike/m0-wave2` @ `639237b18142b8eef36203b04d74f3b8019341bf` (updated on bounded rework)
- **Max Wave 2 Auto-Rework Iterations**: `3`

## In Scope
1. Formalize Wave 1 Windows Conditional Closure (`DEC-002`, `FINDING_REGISTER.md`, `macos-platform-repro.md`).
2. Execute Codex (`-s read-only`) and Claude Code (`dontAsk`, disallowed write tools) independent verification sequentially on Wave 2 (`SP-04`, `SP-08`, `SP-09`, `SP-10`, `SP-11`) using isolated worktrees, with bounded auto-rework (<= 3 rounds) on Blocking findings only.
3. Audit entire repository & history for GitHub Public Open Source readiness, author migration plan (`142371692+bestcure@users.noreply.github.com`), and create OSS governance drafts (`README.md`, `LICENSE` candidate, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, GitHub templates).

## Out of Scope (Explicit Approval Required Before Execution)
- Creating GitHub repo, `git remote add`, `git push`, `force-push`, or `git merge`
- Additional Git history rewrite or Author/Committer metadata rewrite
- Finalizing `LICENSE` or `Proposed` ADRs (`ADR-001`..`ADR-009`)
- Starting Wave 3 (`SP-06`, `SP-07`, `SP-12`, `SP-13`, `SP-14`), Wave 4, Wave 5, or M1 implementation
- Modifying `SKIFF_FINAL_DESIGN/`
