# Contributing to Skiff

> **Current Stage**: **M0 Technical Validation (Pre-alpha / Research & Development)**. Product implementation (`apps/`, `crates/`, `packages/`) has not started yet.
> **License**: **Apache-2.0** ([`LICENSE`](LICENSE); third-party notices in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md))

Thank you for your interest in contributing to **Skiff**!

## 1. Specification & Governance Model
- [`SKIFF_FINAL_DESIGN/`](SKIFF_FINAL_DESIGN/) is the **Single Source of Truth** for product behavior, UX tokens (Lavender Dark Material-inspired), architecture, delivery roadmap, and acceptance criteria. Do not modify normative design documents without explicit design review.
- Every technology decision lives in [`docs/adr/`](docs/adr/) as a **`Proposed`** ADR until M0 technical spikes and independent multi-agent verification gates (`Codex` + `Claude Code`) are completed and approved.
- Live project verification status is tracked in [`.orchestration/STATUS.md`](.orchestration/STATUS.md) and [`.orchestration/FINDING_REGISTER.md`](.orchestration/FINDING_REGISTER.md).

## 2. Branching & Worktree Workflow
- `main`: Clean baseline & approved milestones
- `develop`: Integration branch
- `spike/*`, `feat/*`, `fix/*`, `docs/*`: Short-lived worktree branches
- Avoid force-pushing shared branches, keep commits scoped, and verify zero PII, credentials, or local environment dumps (`mcp_servers`, local user directories, session transcripts) before committing.

## 3. Code & Verification Hygiene
- **Never commit secrets or real environment logs**: Use disposable fixtures (`tmp/`), redacted test logs, and synthetic tokens.
- **No fabricated passes**: Report `Failed`, `Blocked`, `Unsupported`, and `Unknown` states explicitly with exact commands and reproduction steps.
- **No security bypasses**: Never use approval or sandbox bypass flags as defaults in automated harnesses or runtime proposals.

## 4. Submitting Pull Requests
1. Reference the related Spike/Milestone ID or Issue.
2. Confirm clean static/unit/integration verification outputs in your PR description.
3. By submitting a contribution, you agree that your contribution is licensed under the [`Apache-2.0`](LICENSE) license (unless an explicit separate third-party notice applies).
