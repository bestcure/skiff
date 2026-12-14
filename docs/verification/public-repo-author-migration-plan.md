# Public Repository Author & Committer Metadata Migration Plan & Execution Log

- **Status**: **Rewritten Locally & Verified (`2026-12-14`) — Remote Creation & Push Still Blocked Pending User Final Approval**
- **Verified Personal GitHub Account (`gh api user`)**:
  - **Login / Owner**: `bestcure` (Account ID: `142371692`, Type: `User`, Company: `null`)
  - **Target Public Repository**: `https://github.com/bestcure/skiff` (not yet created; `git remote -v` empty)
  - **Applied Git Author / Committer**: `bestcure <142371692+bestcure@users.noreply.github.com>`
  - **GitHub Profile Display Name Note**: User's GitHub profile `.name` still carries a corporate suffix (`gh api user` check); user may update GitHub profile display name directly in GitHub Settings (never auto-modified).

---

## 1. Local Execution Completed

1. Verified zero active worktrees (`git worktree list` = 1) and zero remote configuration.
2. Preserved unmodified pre-rewrite Git bundle outside repository: `<PARENT_DIR>\skiff-pre-public-rewrite-backup.bundle` (`11,850,656` bytes — never pushed) and unmodified raw original files in `<PARENT_DIR>\skiff-local-originals\`.
3. Rewrote all 4 branches (`main`, `develop`, `spike/m0-wave1`, `spike/m0-wave2`) via `git filter-branch --force` (`--env-filter` matching only personal corporate email + `--tree-filter` cleaning `CLD-026` and local workstation paths while keeping `SKIFF_FINAL_DESIGN/` 100% unmodified).
4. Deleted all `refs/original/*` backup refs, expired reflogs, ran `git gc --prune=now --aggressive`, and verified `SP-03/test-classifier.mjs` passes.
5. Recorded complete SHA mappings in [`.orchestration/reports/sha-migration-map.csv`](../../.orchestration/reports/sha-migration-map.csv).

### Branch Head Mapping Summary

| Branch | Pre-Rewrite Tip SHA | Post-Rewrite Clean SHA | Notes |
|---|---|---|---|
| `main` | `d23f7e88a644e3080d2bd747ae539d20b83467d3` | `c66fef0838025475139d21790f183bc7abba94d9` | Baseline + `SKIFF_FINAL_DESIGN/` preserved |
| `develop` | `d23f7e88a644e3080d2bd747ae539d20b83467d3` | `c66fef0838025475139d21790f183bc7abba94d9` | Matches `main` |
| `spike/m0-wave2` | `faa53f10b0cab8456c61a618a8ec89f9b5b141aa` | **`61e1960ebc2117242e5c5d1a4b901a5adb4c4c55`** | Wave 2 Final Candidate (`DEC-003`) |
| `spike/m0-wave1` | `a6e2c2fd99eff56df5034a074c41c2493fdd54f0` | `8dc49cc0182f0be7d13be8b07e1fc9ec2c63b536` *(+ final audit commit)* | Latest Wave 1 + Orchestration + OSS docs |

---

## 2. Planned Public Repository Creation & Push Commands (NOT Executed — Waiting for User Approval)

```powershell
# Run ONLY after user approves (including decision on 7 PNG mockups in SKIFF_FINAL_DESIGN/references/):
gh repo create bestcure/skiff --public --description "Skiff — A lightweight, local-first, conversation-driven Agentic Development Environment"
git remote add origin https://github.com/bestcure/skiff.git
git push -u origin main develop spike/m0-wave1 spike/m0-wave2
# Post-push GitHub settings: Default branch=main, Issues & Discussions enabled, Auto-merge disabled,
# Secret Scanning & Push Protection enabled, Branch Protection on main & develop.
```
