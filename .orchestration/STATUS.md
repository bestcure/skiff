# Skiff Orchestration Status

- **Updated At**: 2026-12-14T09:50:00+09:00
- **Overall Wave 1 Gate**: **`CONDITIONAL_CLOSED_WINDOWS_SCOPE`** ([`DEC-002`](../docs/decisions/DEC-002-wave1-conditional-closure.md) — `REWORK_REQUIRED` Codex / `PASS_WITH_CONSTRAINTS` Claude preserved verbatim; `CDX-006` Option A+B bound to `SP-04`, `SP-08`, `M1 Agent Adapter`; POSIX & macOS remain unverified/Blocked)
- **Wave 2 (`spike/m0-wave2`) Disposition (`DEC-003`)**:
  - **Candidate SHA**: `faa53f10b0cab8456c61a618a8ec89f9b5b141aa` → **`61e1960ebc2117242e5c5d1a4b901a5adb4c4c55`** (post-author/hygiene rewrite; [sha-migration-map.csv](reports/sha-migration-map.csv))
  - **Conditionally Accepted**: **`SP-04`**, **`SP-09` (Windows)**, **`SP-10`** (`gix` probe queued), **`SP-11`** ([`DEC-003`](../docs/decisions/DEC-003-wave2-conditional-closure.md))
  - **Explicitly Retained Open**: **`SP-08` (`REWORK_REQUIRED`)** — `CDX-W2-030`, `CLD-W2-028`, real-agent `L2`/`L3` `Not Verified`, creation-time isolation, delegation ceiling, and default unattended `Autonomous`/`Custom` denial registered for dedicated pre-M0 security probe + M1 Broker
- **Wave 3 (`spike/m0-wave3`)**: **Authorized to Start** (`SP-06`, `SP-07`, `SP-12`, `SP-13` + isolated `SP-08` Security Probe & minimal `gix` Comparison Probe) — starts cleanly after Public Repository approval report
- **macOS & iPhone Platform Verification**: **`Blocked`** ([docs/verification/macos-platform-repro.md](../docs/verification/macos-platform-repro.md); Wave 4 NOT started)
- **GitHub Public Repository Readiness (`bestcure/skiff`)**: **Ready for User Approval Report** (Author metadata rewritten 100%, `gitleaks v8.30.1` full history `0` leaks, 7 AI PNG mockups flagged for user decision; **no remote created / no push executed**)

---

## 1. Track A — Wave 1 & Wave 2 Disposition Summary

| Milestone / Wave | Branch | Clean Post-Rewrite SHA | Verifier Original Verdicts | Disposition Reference |
|---|---|---|---|---|
| Baseline (`main` / `develop`) | `main`, `develop` | `c66fef0838025475139d21790f183bc7abba94d9` | Baseline (`SKIFF_FINAL_DESIGN/` unmodified) | [`DEC-001`](../docs/decisions/DEC-001-m0-baseline.md) |
| Wave 1 (`SP-01/02/03/05`) | `spike/m0-wave1` | `24fc8c861ee5d38ede2dffbaee74b6057a2403a3` *(pre `ea1c7b1f` / `4db7271e`)* | Codex `REWORK_REQUIRED` / Claude `PASS_WITH_CONSTRAINTS` | [`DEC-002`](../docs/decisions/DEC-002-wave1-conditional-closure.md) · [Track A Summary](reports/trackA-ea1c7b1/SUMMARY.md) |
| Wave 2 (`SP-04/08/09/10/11`) | `spike/m0-wave2` | **`61e1960ebc2117242e5c5d1a4b901a5adb4c4c55`** *(pre `faa53f10`)* | Codex `REWORK_REQUIRED` (`CDX-W2-030` on `SP-08`) / Claude `PASS_WITH_CONSTRAINTS` (`0` blocking) | [`DEC-003`](../docs/decisions/DEC-003-wave2-conditional-closure.md) · [Round 3 Summary](reports/wave2-faa53f1/SUMMARY.md) |

---

## 2. Track B — Public Repository Security & Author Rewrite Verification

- **Verified Personal Owner**: `bestcure` (`id: 142371692`, `company: null`, `142371692+bestcure@users.noreply.github.com`)
- **Secret Scanner**: `gitleaks v8.30.1` (SHA-256 verified) across `--all` history (`0` unresolved leaks; synthetic `SP-03` hashes allowlisted in `.gitleaks.toml`)
- **UI Mockup Audit (`SKIFF_FINAL_DESIGN/references/*.png`)**: All 7 PNGs have `chunks=[]` binary metadata, **HOWEVER** visual inspection found a corporate org slug (`<CORP>-git/<SAMPLE_PROJECT>`) rendered inside the Project Inspector raster image and `<SAMPLE_USER>`/`Company PC`/`pct.*` labels across the 7 mockups → **user decision requested before pushing `references/*.png`**.
- **Pre-Push Local Backups (Never Pushed)**: `..\skiff-pre-public-rewrite-backup.bundle`, `..\skiff-local-originals\`
- **Remotes**: Empty (`git remote -v` = `0`)
