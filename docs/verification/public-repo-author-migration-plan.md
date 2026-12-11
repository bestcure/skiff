# Public Repository Author & Committer Metadata Migration Plan

- **Status**: **Plan Only — NOT Executed** (Requires explicit user approval under Section 10 guardrails)
- **Verified Personal GitHub Account (`gh api user`)**:
  - **Login / Owner**: `bestcure` (Account ID: `142371692`, Type: `User`, Company: `null`)
  - **Target Public Repository**: `https://github.com/bestcure/skiff` (does not exist yet)
  - **Recommended Public Commit Email**: `142371692+bestcure@users.noreply.github.com`
  - **Recommended Git Author Name**: `bestcure` (note: current `gh` profile `.name` contains a corporate suffix; user may update GitHub profile display name separately if desired)

---

## 1. Current State & Impact Scope

- `git log --all --format="%an | %ae"` shows **historical commits (`d23f7e8..639237b`, plus `main`/`develop`/`spike/m0-wave1`)** currently use local corporate author/committer metadata (`<corporate display name> | <corporate email>`), while the latest Round 2/3 remediation commits (`4d44a80`, `faa53f1`) already use `bestcure <142371692+bestcure@users.noreply.github.com>`.
- Rewriting `Author` + `Committer` + replacing residual `CLD-026` fixture strings affects **`d23f7e8..main`**, **`d23f7e8..develop`**, **`d23f7e8..spike/m0-wave1`**, and **`d23f7e8..spike/m0-wave2`** (`ALL` 4 branches).
- **Tree Equivalence Guarantee**: Author/committer metadata rewrites leave tree hashes (`<commit>^{tree}`) **100% unchanged** (`ea1c7b1` / `4db7271` tree `4180af4b...` and Wave 2 tree unchanged); existing `.orchestration/reports/**/raw-report.md` files stay untouched, with mappings added to `.orchestration/reports/sha-migration-map.csv`.

---

## 2. Exact Execution Procedure (Run ONLY After User Approval & All Wave 2 Worktrees Close)

1. Confirm zero active `.orchestration/worktrees/*` remain and create an updated local-only backup bundle (`..\skiff-pre-author-rewrite.bundle` — never pushed).
2. Clean `CLD-026` sample strings in `SP-03/test-classifier.mjs` across `spike/m0-wave1` if desired in same rewrite pass (or dedicated hygiene commit before push).
3. Rewrite author & committer across all 4 branches (`--all`):
   ```powershell
   $env:FILTER_BRANCH_SQUELCH_WARNING = "1"
   git filter-branch --force --env-filter '
     export GIT_AUTHOR_NAME="bestcure"
     export GIT_AUTHOR_EMAIL="142371692+bestcure@users.noreply.github.com"
     export GIT_COMMITTER_NAME="bestcure"
     export GIT_COMMITTER_EMAIL="142371692+bestcure@users.noreply.github.com"
   ' --msg-filter 'python <REPO_ROOT>-tmp-msg.py' -- --all
   ```
4. Delete `refs/original/*`, expire reflogs, run `git gc --prune=now --aggressive`, append new `old_sha -> new_sha` mappings to `.orchestration/reports/sha-migration-map.csv`, verify identical tree hashes, and verify `git log --all --format="%an <%ae> | %cn <%ce>"` returns ONLY `bestcure <142371692+bestcure@users.noreply.github.com>`.
5. Verify Secret Scanner (`gitleaks detect --source . --verbose`) + full-repo PII scan = `0` hits.

---

## 3. Initial Public Repository Creation & Push Commands (Run ONLY After Section 2 Passes & User Approves)

```powershell
gh repo create bestcure/skiff --public --description "Skiff — A lightweight, local-first, conversation-driven Agentic Development Environment"
git remote add origin https://github.com/bestcure/skiff.git
git push -u origin main develop spike/m0-wave1 spike/m0-wave2
# Recommended via GitHub UI / API after push:
# - Default branch: main
# - Enable Issues & Discussions, disable Auto-merge
# - Enable Secret Scanning & Push Protection (within GitHub Free public repo scope)
# - Configure Branch Protection rules on main & develop (require PR + status checks)
```
