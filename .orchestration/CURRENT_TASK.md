# Current Approved Task Scope

- **Phase**: M0 — Wave 2 Disposition (`DEC-003`), `SP-08` Security Follow-Up Probe, `gix` Minimal Probe, Wave 3 Verification (`spike/m0-wave3`), & GitHub Public Repository Preparation
- **Wave 1 Verified SHA (Conditionally Closed — Windows)**: `4db7271e81af3b1c656cee287650f5c992ca75bb` (`DEC-002`; updated post-author-rewrite SHAs tracked in `sha-migration-map.csv`)
- **Wave 2 Verified SHA (`SP-04/09-Win/10/11` Conditionally Accepted; `SP-08` `REWORK_REQUIRED`)**: `faa53f10b0cab8456c61a618a8ec89f9b5b141aa` (`DEC-003`)
- **Wave 3 Target Branch**: `spike/m0-wave3` (`SP-06`, `SP-07`, `SP-12`, `SP-13` + isolated `SP-08` Security Probe & minimal `gix` Comparison Probe)
- **Max Auto-Rework Iterations**: `3`

## Track A — Wave 2 Disposition, Security Follow-Up & Wave 3 Spikes
1. Formalize `DEC-003-wave2-conditional-closure.md` preserving original Codex/Claude verdicts and keeping `SP-08` in `REWORK_REQUIRED` (`CDX-W2-030`, `CLD-W2-028`, real-agent `L2`/`L3` `Not Verified`, unattended `Autonomous`/`Custom` denied).
2. Execute isolated `SP-08` pre-M0 Security Probe (`NtCreateFile(RootDirectory)` vs parent handle / `FILE_SHARE_WRITE` removal vs ADS/reparse race) and minimal `gix` comparison probe (`status`, history, sort parity, Korean paths, worktrees, footprint, `Apache-2.0`/`MIT` vs `libgit2`).
3. Execute Wave 3 technical validation on separate branch `spike/m0-wave3` (`SP-06` Remote Protocol, `SP-07` Mobile/PWA, `SP-12` Performance Benchmark, `SP-13` Recovery/Resilience) — NEVER assuming unresolved security features are validated dependencies.
4. Run sequential Codex (`-s read-only`) + Claude Code (`dontAsk`, disallowed write tools) independent verification on Wave 3 (`<= 3` bounded rework rounds).

## Track B — Public Open Source Repository Preparation (`bestcure/skiff`)
1. Run full-history Author/Committer metadata rewrite across all branches (`bestcure <142371692+bestcure@users.noreply.github.com>`) with pre-rewrite local bundle backup, preserving tree equivalence and updating `sha-migration-map.csv`.
2. Clean `CLD-026` (`test-classifier.mjs`), `SP-10`/`SP-11` workstation paths, and verify official `gitleaks v8.30.1` + contextual scans across full `--all` history (`0` leaks).
3. Finalize OSS docs (`README.md`, `LICENSE` candidate, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, `THIRD_PARTY_NOTICES.md`, templates) and report visual audit of `SKIFF_FINAL_DESIGN/references/*.png`.
4. Submit separate **Public Repository Approval Request** immediately upon Track B completion without creating repo or pushing until explicitly approved.

## Out of Scope (Explicit Approval Required Before Execution)
- Executing `gh repo create`, `git remote add`, `git push`, `force-push`, or `git merge`
- Starting Wave 4 (`SP-14`), Wave 5, or M1 (`apps/`, `crates/`, `packages/`)
- Finalizing `LICENSE` or `Proposed` ADRs (`ADR-001`..`ADR-013`)
- Modifying `SKIFF_FINAL_DESIGN/`
