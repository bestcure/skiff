# Skiff Public GitHub Repository Security, Hygiene & License Audit

- **Audit Date**: `2026-12-11`
- **Target Visibility**: **Public** (`github.com/bestcure/skiff` — not yet created; no remote configured)
- **Audited Scope**: All branches (`main`, `develop`, `spike/m0-wave1`, `spike/m0-wave2`), all refs (`git for-each-ref`), commit messages, author/committer metadata, tracked text files, PNG/ICO/ICNS binaries, and dependency manifests.

---

## 1. Secret Scanner & History Scan Status

| Check | Tool / Method | Scope Covered | Result | Notes |
|---|---|---|---|---|
| Dedicated Secret Scanner (`gitleaks` / `trufflehog`) | `where.exe gitleaks trufflehog` | Host CLI check | **`Not Installed`** | Install before/via GitHub Actions Secret Scanning + Push Protection |
| Full Git History & Blob Scan (`git rev-list --all`) | PowerShell contextual scan | All 4 branches, all commits & trees | **0 Live Secrets / 0 OS Usernames / 0 Tailscale IPs** | `d23f7e8..spike/m0-wave1` rewritten locally (`FULL_HISTORY_HITS=0`); refs/codex checkpoints deleted |
| Archived Verifier `raw-report.md` Scan | Contextual inspection | `wave1-*`, `trackA-ea1c7b1` | **0 Leaks** | Regex hits were version (`1.100.1`) & checklist labels (`sk-`, `.ts.net`) |
| `wave0-env/raw/` Inspection | Manual file read | `agy-cli-check.log`, `msvc-rustc-check.log`, `tailscale-check.log` | **Redacted / Safe** | Identifiers & peer IPs previously redacted (`<USER>`, OS/Online summary only) |
| Binary / PNG Chunk Metadata Audit | Binary header scan | `SKIFF_FINAL_DESIGN/references/*.png` (7 files, ~12.2 MB) & `SP-02` icons | **0 Embedded Chunks (`chunks=[]`)** | No `tEXt`, `iTXt`, `zTXt`, or `eXIf` metadata found |
| Commit Messages & Spec Integrity | `git log --all`, `git diff main -- SKIFF_FINAL_DESIGN` | All branches | **Clean / Empty Spec Diff** | `SKIFF_FINAL_DESIGN/` unmodified across all branches |

---

## 2. Pre-Public Blockers Identified (Must Resolve Before `git push`)

1. **Author & Committer Metadata (`[BLOCKER — Approval Required to Rewrite]`)**:
   - Historical commits on `main`, `develop`, `spike/m0-wave1`, and early `spike/m0-wave2` (`d23f7e8..639237b`) currently carry a corporate display name and corporate email domain (whereas Wave 2 Round 2/3 commits `4d44a80..faa53f1` and upcoming `spike/m0-wave1` commits use `bestcure <142371692+bestcure@users.noreply.github.com>`).
   - GitHub user profile (`gh api user` for `bestcure`) also currently carries the same display name suffix (`company: null`).
   - **Action Needed Before Push**: User approval to run [`public-repo-author-migration-plan.md`](public-repo-author-migration-plan.md) rewriting all 4 branches cleanly so every commit uses `bestcure <142371692+bestcure@users.noreply.github.com>`.
2. **Residual Environment Sample Strings (`CLD-026` — `spike/m0/SP-03/test-classifier.mjs`)**:
   - Line 290+ of [`spikes/m0/SP-03/test-classifier.mjs`](../../spikes/m0/SP-03/test-classifier.mjs) contains 2 unit-test fixture strings derived from actual user environment names (`sample-skill-a`, `sample-connector-a` in synthetic sanitizer test). Track A preserved exact verified tree equivalence, so replacing those 2 sample strings with synthetic placeholders (`sample-skill-a`, `sample-connector-a`) and propagating cleanly before public push is recommended.
3. **GitHub References Mockup Attribution / AI Concept Notice (`SKIFF_FINAL_DESIGN/references/`)**:
   - Contains 7 large PNG concept mockups (`1.64–1.83 MB` each, `~12.2 MB` total) generated during initial Skiff design conversations (`references/README.md`). Confirm public open-source sharing permission for those concept mockups (and keep large-binary Git history minimal / consider whether PNGs remain directly in Git vs Releases).

---

## 3. Public-Allowed vs Local-Only Data Boundary

| Category | Status | Items |
|---|---|---|
| **Public-Safe Candidates** | Tracked & Audited | `SKIFF_FINAL_DESIGN/`, `docs/`, `spikes/m0/` (`src/`, `tests/`, `report.md`, sanitized `raw/`), `.orchestration/` scripts/prompts/`STATUS.md`/`SUMMARY.md`/clean `raw-report.md`, OSS drafts (`README.md`, `LICENSE`, etc.) |
| **Excluded Local-Only Data** | Untracked / `.gitignore`d / Outside Repo | `..\skiff-pre-rewrite-backup.bundle`, `spikes/m0/SP-03/tmp/local-raw-backup/`, `.orchestration/reports/**/raw-stream.jsonl`, `raw-events.jsonl`, `raw-stderr.log`, `tmp/`, `target/`, `node_modules/`, `dist/`, `test-results/`, `"Claude outputs/"` |

---

## 4. Third-Party Dependency & License Compatibility (`Apache-2.0` Candidate)

| Component / Crate / Package | Ecosystem | License (Typical / Cargo-NPM) | `Apache-2.0` Compatibility | Notes |
|---|---|---|---|---|
| `tauri`, `tauri-build`, `tokio`, `serde`, `serde_json`, `sqlx`, `sha2`, `uuid`, `windows-sys`, `portable-pty` | Rust / Cargo | `Apache-2.0` / `MIT` | **Compatible** | Permissive dual or Apache-2.0/MIT |
| `git2` + `libgit2-sys` (`libgit2 1.8.1`) | Rust / C | `MIT` / `Apache-2.0` (`git2` wrapper) + **`GPL-2.0-only WITH GCC-exception-3.1` / Linking Exception** (`libgit2`) | **Conditional Review Required** | Check `libgit2` linking exception vs Apache-2.0 notice obligations (`Cargo.lock` currently only tracked in PoC spikes; no release binary distributed yet) |
| `react`, `react-dom`, `vite`, `typescript`, `dockview`, `@xterm/xterm`, `pngjs` | npm / pnpm | `MIT` / `Apache-2.0` | **Compatible** | Permissive licenses |
| `@playwright/test` | npm / pnpm | `Apache-2.0` | **Compatible** | Dev/test dependency only |
