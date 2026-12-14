# Public Repository Author & Metadata Rewrite Execution Log

- **Status**: **All Local Rewrites & Mockup Exclusion Verified (`2026-12-14`)**
- **Verified Personal GitHub Account (`gh api user`)**:
  - **Login / Owner**: `bestcure` (Account ID: `142371692`, Type: `User`, Company: `null`)
  - **Repository**: `https://github.com/bestcure/skiff` (**Public**, Default Branch `main`)
  - **Author / Committer**: `bestcure <142371692+bestcure@users.noreply.github.com>`
  - **Profile Display Name Rule**: Maintainer's GitHub profile display name is never modified programmatically.

---

## 1. Executed Rewrites & Local Preservation

1. **Pass 1 (Author Metadata & Public Path/Sample Hygiene)**: Rewrote `main`, `develop`, `spike/m0-wave1`, and `spike/m0-wave2` so 100% of personal commits carry `bestcure <142371692+bestcure@users.noreply.github.com>`, normalized local workstation paths (`<REPO_ROOT>`, `<WORKTREE_ROOT>`, `<TEMP_DIR>`), and replaced `CLD-026` sample strings (`sample-skill-a`, `sample-connector-a`).
2. **Pass 2 (Option A — Exclude 7 Concept UI Mockup PNGs from History)**: Preserved all 7 PNG originals + SHA-256 manifest offline outside the repository, removed `SKIFF_FINAL_DESIGN/references/*.png` from every commit across all 4 branches via `git filter-branch --index-filter`, deleted all `refs/original/*`, ran `git gc --prune=now --aggressive`, verified zero duplicate `.png` mockups across `git rev-list --objects --all`, and confirmed `100%` identical `spikes/` tree hashes (`cb9af5eb` on `spike/m0-wave1`, `7d631a60` on `spike/m0-wave2`).
3. **Traceability**: Full `old_sha -> new_sha` chain archived in [`.orchestration/reports/sha-migration-map.csv`](../../.orchestration/reports/sha-migration-map.csv).

### Rewritten Baseline SHAs (Post-PNG-Removal)

| Branch | Post-PNG-Removal Baseline SHA | Tree SHA | Notes |
|---|---|---|---|
| `main` / `develop` | `3d89a76297b63dffc59d98db314fdbaa5df08dff` *(before public docs sync)* | `afd529c973b196716e982550d5d49043e6878e06` | Synced with public OSS docs & `STATUS.md` entrypoint before first push |
| `spike/m0-wave1` | `04997a3edffc5d70c5acbf95724d375c3c11cf35` *(before audit docs update)* | `6ed05a085ce0fca10e7239ab9f14b0bf38fb02c9` | Preserves `spikes/` tree `cb9af5eb4004d2a05d95f9ef2e6598a8ab01a980` |
| `spike/m0-wave2` | **`9b948c4c35be7b5d372287277d49fd485489d6ce`** | `3a53933d7552146ec69e70589cff981091a49526` | Wave 2 Final Candidate (`DEC-003`), preserves `spikes/` tree `7d631a600f8212ce62fab1235dd50803a5f7e2d4` |
