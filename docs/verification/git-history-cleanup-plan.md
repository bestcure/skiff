# Git History PII Cleanup & GitHub Private Repo Preparation Plan (`CLD-015` / `CLD-021`)

- **Status**: **Executed Locally on `2026-12-11` — Pending Remote Push Approval** (History rewritten on `d23f7e8..spike/m0-wave1` after Track A completion & cleanup; NO remote added, NO GitHub repo created, NO push performed)
- **Local Safety Backup Bundle**: `..\skiff-pre-rewrite-backup.bundle` (`git bundle verify` passed; kept strictly local, never transmitted externally)
- **Current Full-Repo History Scan (`git rev-list --all`)**: **Clean (`FULL_HISTORY_HITS=0`)** across `main`, `develop`, `spike/m0-wave1`, `spike/m0-wave2`
- **Tree Equivalence Proof (Track A Verified Candidate)**:
  - Pre-rewrite Track A Candidate `ea1c7b1^{tree}` == Rewritten `4db7271^{tree}` == `4180af4b7683b13d14b7c2a2ed037cec320c0081` (**Exact Match**)
  - Pre-rewrite Track A Archive `56a6af8^{tree}` == Rewritten `13c0e3b^{tree}` == `b036ce6d55787c4547bbf3ca0da1bf21d15c5790` (**Exact Match**)
- **SHA Migration Map**: [`.orchestration/reports/sha-migration-map.csv`](../../.orchestration/reports/sha-migration-map.csv) (every rewritten commit also carries a `Rewritten-From: <old_sha>` Git trailer)
- **Observed Branches**: `main`, `develop`, `spike/m0-wave1`, `spike/m0-wave2`
- **Observed Tags**: None (`git tag -l` empty)
- **Observed Remotes**: None (`git remote -v` empty)

---

## 1. Full Repository History PII Scope (`git rev-list --all`)

An automated scan of every commit across all local branches (`main`, `develop`, `spike/m0-wave1`) found **0 PII hits** on `main` (`d23f7e8`), `develop` (`d23f7e8`), `e41ff49`, `373e37d`, and `162b55f`, and **3 affected ancestor commits** exclusively on `spike/m0-wave1`:

| Commit | Parents | Subject | Affected Files Containing OS Username | Risk Type |
|---|---|---|---|---|
| `2c0982f` | `d23f7e8` | `chore(m0): complete Wave 0 and Wave 1 spikes ...` | `spikes/m0/SP-03/run-probes.mjs`, `spikes/m0/SP-03/run-reprobes.mjs` | Hardcoded local profile path string literal (removed in later commits, present in blob history) |
| `abd7f23` | `2c0982f` | `chore(m0): track redacted SP-03 raw probe logs ...` | `spikes/m0/SP-03/raw/claude/{01-auth,03-stream,09-live-input}.log`, `raw/codex/{05-file,11-sandbox}.log` | Unredacted Windows profile directory paths in raw log outputs (redacted in `7b28fdd`) |
| `7b28fdd` | `abd7f23` | `fix(m0): address Wave 1 Round 0 findings ...` | `.orchestration/reports/wave1-abd7f23/claude/raw-stream.jsonl`, `codex/raw-events.jsonl` | Archived Round 0 JSONL transcripts untracked in `e41ff49`, still present in `7b28fdd` Git tree |

> **Baseline Integrity Guarantee**: `SKIFF_FINAL_DESIGN/` was committed unmodified at `d23f7e8` (`main`/`develop`) and has **0** differences and **0** rewrite targets.

---

## 2. Impact Analysis on Verification Reports & Candidate SHAs

Rewriting `2c0982f`, `abd7f23`, and `7b28fdd` changes the commit hashes of `2c0982f..HEAD` on `spike/m0-wave1` (because Git commit SHAs depend transitively on parent SHAs and tree blobs):

| Category | Impact of Rewriting `spike/m0-wave1` | Mitigation / Rule |
|---|---|---|
| Immutable Verifier Reports (`raw-report.md`, `meta.json`) | Existing `.orchestration/reports/wave1-*/{codex,claude}/raw-report.md` and `meta.json` cite original Candidate SHAs (`abd7f23`, `7b28fdd`, `e41ff49`, `373e37d`, Round 4 SHA) and `raw_report_sha256` hashes. **Do NOT alter historical verifier reports** (preserves audit integrity). | Keep all `raw-report.md` and `meta.json` files byte-for-byte untouched. |
| Ancestor Traceability | After rewrite, `git rev-parse <old_sha>` would otherwise fail unless mapped. | Publish a signed/tracked `.orchestration/reports/sha-migration-map.csv` (`old_sha,new_sha,role,notes`) + append `Rewritten-From: <old_sha>` trailers in rewritten commit messages during `git filter-repo`. |
| Branches `main` & `develop` | Both sit at `d23f7e8` (clean initial commit); **unaffected** (`SHA` stays `d23f7e8`). | No rewrite touches `main` or `develop`. |
| Commit Author / Committer Metadata (`CLD-002` note) | Local `git log` author/committer identity may contain local user display name if configured globally. | Decide before GitHub push whether to configure a GitHub noreply email and/or rewrite author/committer metadata (`--mailmap`) alongside blob redaction. |

---

## 3. Execution Procedure (Executed ONLY After Explicit User Approval)

1. **Create Safety Mirror Backup**:
   ```powershell
   git bundle create ..\skiff-pre-rewrite-backup.bundle --all
   ```
2. **Path Removal + Text Replacement via `git filter-repo` (or targeted `filter-branch` if `git-filter-repo` is not installed)**:
   - Remove `.orchestration/reports/wave1-abd7f23/claude/raw-stream.jsonl`, `codex/raw-events.jsonl`, and `raw-stderr.log` from all commits:
     `--invert-paths --path .orchestration/reports/wave1-abd7f23/claude/raw-stream.jsonl --path .orchestration/reports/wave1-abd7f23/codex/raw-events.jsonl --path .orchestration/reports/wave1-abd7f23/claude/raw-stderr.log --path .orchestration/reports/wave1-abd7f23/codex/raw-stderr.log`
   - Replace literal Windows profile paths (`C:\Users\<ACTUAL_USER>` / `C:\\Users\\<ACTUAL_USER>` / standalone `<ACTUAL_USER>`) in `2c0982f..HEAD` blobs with `<REDACTED_USER>` via `--replace-text expressions.txt` (generated ephemerally and deleted outside repo after run — never committed!).
3. **Preserve Traceability**:
   - Record `.git/filter-repo/commit-map` into `.orchestration/reports/sha-migration-map.csv` in a follow-up commit and update `.orchestration/STATUS.md` pointing old audited SHAs to rewritten commits (without modifying `raw-report.md` files).
4. **Reflog / GC Expiry**:
   ```powershell
   git reflog expire --expire=now --all
   git gc --prune=now --aggressive
   ```

---

## 4. Post-Cleanup Verification Checklist (Mandatory Before Push)

```powershell
# Must return ZERO hits across EVERY commit/blob/ref (excluding binary assets):
$user = $env:USERNAME
$hits = 0
foreach ($c in (git rev-list --all)) {
  foreach ($f in (git diff-tree --no-commit-id --name-only -r --root $c)) {
    if ($f -like 'SKIFF_FINAL_DESIGN/*') { continue }
    $content = git show "${c}:${f}" 2>$null | Out-String
    if ($content.Contains($user)) { Write-Output "LEAK $c $f"; $hits++ }
    if ($content -match 'eyJ[A-Za-z0-9_-]{10,}\.|sk-[A-Za-z0-9_-]{20,}') { Write-Output "SECRET $c $f"; $hits++ }
  }
}
if ($hits -ne 0) { throw "History still contains $hits leaks" }
git diff d23f7e8 HEAD -- SKIFF_FINAL_DESIGN   # must be empty
```

---

## 5. GitHub Private Repository Onboarding Checklist

1. Run Section 4 verification (`$hits == 0`) on the cleaned repository.
2. Create **Private** GitHub repository (enable GitHub Secret Scanning & Push Protection).
3. Verify `git diff main -- SKIFF_FINAL_DESIGN` is empty and `.gitignore` ignores `raw-events.jsonl`, `raw-stream.jsonl`, `raw-stderr.log`, `target/`, `node_modules/`, `tmp/`, `*.db`.
4. Add remote explicitly (`git remote add origin <private-repo-url>`) only after user approval and push `main`, `develop`, and cleaned `spike/m0-wave1`.
5. Configure branch protection on `main` and `develop` (require PR + review before merging approved milestones).
