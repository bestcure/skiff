# Skiff Public GitHub Repository Security, Hygiene & License Audit

- **Audit Date**: `2026-12-14`
- **Target Repository**: `github.com/bestcure/skiff` (**Public**)
- **Audited Scope**: Complete rewritten Git history (`--all`) across `main`, `develop`, `spike/m0-wave1`, `spike/m0-wave2` (`0` tags, `0` `refs/original/*`), all blobs, commit messages, author/committer metadata, icons, and dependency licenses.

---

## 1. Public Release Gate Checklist

| Gate Condition | Status | Verification Evidence |
|---|---|---|
| Existing 7 UI mockup PNGs removed across entire Git history | **PASS** | `git rev-list --objects --all` confirms zero `references/*.png` blobs anywhere in history (`ONLY` 5 `SP-02` app icons `.png`); guarded in `.gitignore`. |
| Local original PNGs & Git bundles preserved outside repo | **PASS** | 7 PNGs + SHA-256 manifest + pre-rewrite Git bundles stored strictly offline outside repository. |
| `gitleaks v8.30.1` unresolved findings = `0` | **PASS (`exit 0`)** | Official `gitleaks v8.30.1` (SHA-256 verified against release checksums) scanned `--log-opts="--all"`; [`.gitleaks.toml`](../../.gitleaks.toml) allowlists ONLY verified synthetic `SP-03` probe fixtures. |
| Contextual PII / corporate / workstation path findings = `0` | **PASS** | Full `--all` history scan verified `0` corporate emails, `0` OS usernames, `0` Tailscale hostnames/IPs, `0` unredacted CLI logs, `0` `CLD-026` strings, `0` workstation paths. |
| Author & Committer metadata sanitized (`bestcure`) | **PASS** | `git log --all` shows ONLY `bestcure <142371692+bestcure@users.noreply.github.com>` across all commits; zero third-party authors. |
| License & third-party notices finalized | **PASS** | Skiff code/docs adopted under **`Apache-2.0`** ([`LICENSE`](../../LICENSE)); third-party notices & provisional `git2`/`libgit2` vs `gix` review documented in [`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md). |
| `sha-migration-map.csv` updated | **PASS** | Every pre-rewrite -> author-clean -> PNG-removed SHA chain recorded in [`sha-migration-map.csv`](../../.orchestration/reports/sha-migration-map.csv). |
| Source code tree equivalence verified | **PASS** | `spike/m0-wave1:spikes` (`cb9af5eb...`) and `spike/m0-wave2:spikes` (`7d631a60...`) bit-for-bit identical before/after PNG removal; textual [`SKIFF_FINAL_DESIGN/docs/`](../../SKIFF_FINAL_DESIGN/docs/) 100% preserved. |
| Public `README.md` & `.orchestration/STATUS.md` entrypoints ready | **PASS** | Default branch `main` exposes [`README.md`](../../README.md) & [`.orchestration/STATUS.md`](../../.orchestration/STATUS.md) without merging unstable `spikes/` code into `main`. |
| Personal GitHub Owner verified (`bestcure`) | **PASS** | `gh api user` -> `login: bestcure`, `id: 142371692`, `type: User`, `company: null`. |

---

## 2. Public-Allowed vs Local-Only Data Boundary

| Category | Status | Items |
|---|---|---|
| **Public-Safe Tracked Artifacts** | Included | `SKIFF_FINAL_DESIGN/docs/` + public `references/README.md`, `docs/`, `spikes/m0/`, `.orchestration/` (scripts, prompts, `STATUS.md`, `FINDING_REGISTER.md`, `SUMMARY.md`, clean `raw-report.md`), `.gitleaks.toml`, `.github/`, `README.md`, `LICENSE`, `THIRD_PARTY_NOTICES.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md` |
| **Excluded Local-Only Artifacts** | Offline Outside Repo / `.gitignore`d | 7 original concept UI PNGs + SHA-256 manifest, pre-rewrite Git backup bundles, unmodified local original logs/reports, `.orchestration/reports/**/raw-stream.jsonl` · `raw-events.jsonl` · `raw-stderr.log`, `tmp/`, `target/`, `node_modules/`, `dist/`, `test-results/` |
