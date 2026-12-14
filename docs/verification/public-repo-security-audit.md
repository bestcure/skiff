# Skiff Public GitHub Repository Security, Hygiene & License Audit

- **Audit Date**: `2026-12-14`
- **Target Repository**: `github.com/bestcure/skiff` (**Public** — not yet created; `git remote -v` empty)
- **Audited Scope**: Full rewritten Git history (`--all`) across `main`, `develop`, `spike/m0-wave1`, `spike/m0-wave2` (`0` tags, `0` `refs/original/*`), commit messages, author/committer metadata, tracked text/log/JSON files, 7 UI mockup PNGs (`SKIFF_FINAL_DESIGN/references/`), and third-party dependency licenses.

---

## 1. Secret Scanner & Full-History Scan Results

| Check | Tool / Method | Verification Scope | Result | Notes |
|---|---|---|---|---|
| Dedicated Secret Scanner | `gitleaks v8.30.1` (SHA-256 verified against official release) | `gitleaks detect --source . --log-opts="--all" --verbose` | **0 Leaks (`exit 0`)** | 8 initial `generic-api-key` hits in historical `SP-03` probe logs/scripts were confirmed synthetic test fixtures (`expected_token_sha256` & `SKIFF_NONCE_*`); explicitly allowlisted in [`.gitleaks.toml`](../../.gitleaks.toml). |
| Author / Committer Metadata | `git log --all --format="%an <%ae> \|\| %cn <%ce>"` | All 4 branches, all commits | **100% Personal GitHub Metadata** | Zero corporate emails; zero third-party authors. All commits now carry `bestcure <142371692+bestcure@users.noreply.github.com>`. |
| Contextual PII / Host Hygiene | `git log --all -G` across `--all` | Org domain, OS username, Tailscale IPs, `CLD-026`, workstation paths (`SP-10`/`SP-11`/Wave 0–2) | **0 Unresolved Leaks** | `CLD-026` strings replaced across all commits (`sample-skill-a`, `sample-connector-a`); workstation paths normalized to `<REPO_ROOT>`, `<WORKTREE_ROOT>`, `<TEMP_DIR>`. |
| `SKIFF_FINAL_DESIGN/` Integrity | `git diff main <branch> -- SKIFF_FINAL_DESIGN` | `develop`, `spike/m0-wave1`, `spike/m0-wave2` | **0 Diffs (`100%` Preserved)** | Normative spec & references unmodified across all branches. |
| Binary / PNG Metadata Audit | Binary chunk parser | `SKIFF_FINAL_DESIGN/references/*.png` (7 files, ~12.2 MB) & `SP-02` icons | **0 Embedded Metadata Chunks (`chunks=[]`)** | No EXIF, XMP, `tEXt`, `iTXt`, or `zTXt` metadata; visual content audit below flagged corporate org label inside pixel raster. |

---

## 2. UI Mockup Visual Content Audit (`SKIFF_FINAL_DESIGN/references/*.png`) — User Decision Gate

All 7 AI-generated concept PNGs (~12.2 MB total) were visually inspected prior to public release:

| Finding | Scope | Risk | Recommended Action |
|---|---|---|---|
| **Corporate GitHub Org Slug Rendered in Raster Pixels** | `a_detailed_realistic_dark_mode_desktop_applicatio.png` (`Project Inspector` mockup) renders `<CORP_ORG>-git/<SAMPLE_PROJECT>` and `Company PC` | **Medium–High Privacy / Identity Leak** | **Exclude or replace** before initial public push (do NOT publish unedited image to public repo). |
| **First Name & Internal-Style Project Names in Mockups** | All 7 PNGs render `<SAMPLE_USER>`, `Company PC`, `<SAMPLE_PROJECT>`/`<SAMPLE_PROJECT>`/`<SAMPLE_PROJECT>`/`<SAMPLE_PROJECT>`/`<SAMPLE_PROJECT>`/`<SAMPLE_PROJECT>`, `https://dev.<SAMPLE_PROJECT>/dashboard` | **Low–Medium Identity / Size (12.2 MB) Concern** | Recommend **excluding all 7 PNGs from initial public push** (keeping text specification & `README` completely intact) unless user approves curated sanitized replacements (`SKIFF_FINAL_DESIGN/` remains untouched pending user instruction). |

---

## 3. Public-Allowed vs Local-Only Data Boundary

| Category | Status | Items |
|---|---|---|
| **Public-Safe Candidates** | Tracked & Audited | `SKIFF_FINAL_DESIGN/` *(subject to §2 decision on 7 `references/*.png`)*, `docs/`, `spikes/m0/`, `.orchestration/`, `.gitleaks.toml`, `README.md`, `LICENSE` (`Apache-2.0` candidate), `THIRD_PARTY_NOTICES.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, `.github/` |
| **Excluded Local-Only Data** | Outside Repo / `.gitignore`d / Deleted | `..\skiff-pre-public-rewrite-backup.bundle`, `..\skiff-local-originals\`, `.orchestration/reports/**/raw-stream.jsonl` · `raw-events.jsonl` · `raw-stderr.log`, `tmp/`, `target/`, `node_modules/`, `dist/`, `test-results/`, `"Claude outputs/"` |

---

## 4. License & Third-Party Notices

- **Skiff Source License Candidate**: `Apache-2.0` ([`LICENSE`](../../LICENSE) — final confirmation pending user approval).
- **Third-Party Matrix**: Documented in [`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md). `git2`/`libgit2` (`GPL-2.0-only WITH GCC-exception-3.1` / Linking Exception) remains provisional under active `gix` comparison (`DEC-003`).
