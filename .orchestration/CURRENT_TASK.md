# Skiff — Current Approved Task Scope

## Current Status: Track B Public Docs Synced / Track A Wave 3 Stopped at 3-Round Cap (Awaiting User Disposition)

### Completed Scope
1. **Track B — GitHub Public Repository (`https://github.com/bestcure/skiff`)**:
   - Created & configured Public Repo (`Apache-2.0`, `main`/`develop`/`spike/m0-wave1`/`spike/m0-wave2`).
   - Removed 7 local UI PNG mockups from all public history (offline originals preserved outside the repository), applied `bestcure <142371692+bestcure@users.noreply.github.com>` author metadata, `0` Gitleaks findings.
   - Wave 3 de-identified status & verification docs synced to `main`, `develop`, and `spike/m0-wave1` (no `spikes/` code merged into `main`/`develop`).
2. **Track A — Wave 3 (`spike/m0-wave3` @ `f9d06f8c1f50bee1f4830b4b714e263e46a0d945`)**:
   - Executed `SP-08-security-probe`, `SP-10-gix-probe`, `SP-06` (`ADR-010`), `SP-07` (`ADR-011`), `SP-12` (`ADR-012`), `SP-13` (`ADR-013`).
   - Completed 3 bounded rounds of Codex (`-s read-only`) and Claude Code (`dontAsk`) independent verification (`ba91b41` -> `7efb57c` -> `f9d06f8`).
   - Round 3 verdicts: **Claude Code = `PASS_WITH_CONSTRAINTS`** (`0` Blocking); **Codex = `REWORK_REQUIRED`** (`CDX-W3R3-001` only). Auto-rework loop stopped at the 3-round maximum per governance policy.

### Hard Boundaries Still In Effect
- Do NOT run Round 4 without explicit user approval.
- Do NOT push `spike/m0-wave3` without explicit user approval.
- Do NOT start Wave 4, Wave 5, or M1 product implementation.
- Do NOT lock `ADR-001`..`ADR-013` (all remain `Proposed`).
- Do NOT run `git push --force` or merge `spikes/` code into `main`/`develop`.
