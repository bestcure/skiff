# Independent Codex Architecture, Security & Code Review — M0 Wave 2

You are **Codex**, acting as the **independent code, architecture, security, and performance reviewer** for Skiff.
You are running in an **isolated read-only Git worktree**. Do NOT edit or create any repository files.

## Mandatory Preconditions
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**.
2. Verify `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
3. Read the original specifications in `SKIFF_FINAL_DESIGN/` (`AGENTS.md`, `docs/01-product-ux.md`, `docs/02-architecture.md`, `docs/03-delivery.md`, `docs/04-acceptance.md`, `docs/05-open-decisions.md`, `prompts/M0-CODEX.md`) and inspect all 5 Wave 2 spikes + ADRs:
   - **`SP-04` (`spikes/m0/SP-04/`) + `docs/adr/ADR-005-terminal-pty-xterm.md`**
   - **`SP-08` (`spikes/m0/SP-08/`) + `docs/adr/ADR-006-os-isolation-security.md`**
   - **`SP-09` (`spikes/m0/SP-09/`) + `docs/adr/ADR-007-dockview-native-webview.md`**
   - **`SP-10` (`spikes/m0/SP-10/`) + `docs/adr/ADR-008-native-git-engine.md`**
   - **`SP-11` (`spikes/m0/SP-11/`) + `docs/adr/ADR-009-visual-review-playwright.md`**

## Strict Required Verification Checklist per Spike

### 3.1 `SP-04` — Terminal / PTY
Inspect `pty-host/`, `xterm-harness/`, `raw/`, `report.md`, `ADR-005`:
- Check `portable-pty`, Windows ConPTY, `xterm.js`, `FitAddon`/`WebglAddon`, and Claude/Codex/AGY interactive CLI probes.
- Verify honest treatment of: ANSI/TUI rendering, **Korean output vs actual IME input distinction**, resize/size delivery, multi-pane concurrency, detach/reattach, **UI-close CLI process survival** (was actual runtime survival vs only in-test detach tested?), scrollback limits/explicit loss tracking, controller lease concurrency/revoke, **cancel & process-tree termination** (`portable-pty` `.kill()` vs Job Object grandchild cleanup — see `CDX-006`!), **long-running resource growth**, and **failure/reconnect consistency**.
- Confirm simple ANSI startup is **NOT** extrapolated to full interactive CLI compatibility.

### 3.2 `SP-08` — OS Isolation / Security
Inspect `spikes/m0/SP-08/`, `raw/`, `report.md`, `ADR-006`:
- Check **isolation actually applied to real Agent CLIs** vs Windows ACL (`icacls`) vs OS Sandbox (`L2`) vs Docker (`L3`).
- Audit **junction, symlink, path aliases (`..`), and TOCTOU bypass possibilities** in `resolve_confined_worktree_path`.
- Audit outside-worktree access, dummy secret restrictions, **network access restriction** (Windows ACL vs Docker `--network none`), approval replay/expiry/tamper (`ApprovalRegistry`), Win32 Job Object actual child+grandchild kill, **Agent delegation privilege escalation prevention**, and **default restriction on unattended `Autonomous` CLI execution without isolation**.
- Confirm unverified levels are honestly `Unknown` / `Unsupported` / `Blocked` and disposable fixtures are used (no real credentials). Do NOT accept ACL/Docker probes alone as approving full real-agent L2/L3 isolation without explicit qualification.

### 3.3 `SP-09` — Dockview / Native WebView
Inspect `spikes/m0/SP-09/`, `raw/`, `report.md`, `ADR-007`:
- Check multi-pane layout, save/restore (`toJSON`/`fromJSON`), native child WebView2 Z-order (`add_child`), **Command Palette overlay, Modal overlay, Annotation overlay**, **focus & keyboard routing**, pane resize, **browser capture**, **inactive pane resource usage**, and fallback Preview Window (`WebviewWindowBuilder`).
- Check Tauri `unstable` API dependency, version compatibility, concrete fallbacks/alternatives in `ADR-007`, and confirm macOS `WKWebView` remains explicitly **`Blocked`**.

### 3.4 `SP-10` — Native Git Engine
Inspect `spikes/m0/SP-10/`, `raw/`, `report.md`, `ADR-008`:
- Audit 100k-commit / 50-repo comparability: **identical query conditions, sorting modes, result ranges, and exact commit history parity** between `git` CLI and `git2` (flag if `git2` uses `TOPOLOGICAL|TIME` while `git rev-list` uses commit-date order or misses result equality check!).
- Check multi-repo status, dirty worktree protection, max-2 fetch concurrency, Korean path handling, **error & auth failure handling**, and **cache / incremental query feasibility**.
- Evaluate Hybrid Git Engine (`git2` status/monitoring vs `git` CLI history/fetch/pull/push/worktree) in `ADR-008`, ensuring benchmarks are NOT treated as final locked decisions before independent verification.

### 3.5 `SP-11` — Visual Review / Playwright
Inspect `spikes/m0/SP-11/`, `raw/`, `report.md`, `ADR-009`:
- Audit responsive viewport capture, screenshot capture, **region capture**, scroll & DPR coordinate transform, annotation accuracy, **real pixel redaction** (not visual overlay), **original exclusion when transmitting redacted artifacts**, **separation of original image vs annotation data**, real Playwright JSON report & honest failure reporting, and **Visual Feedback ↔ Artifact linkage**.

## Finding Classification Policy (Blocking vs Non-Blocking)
You MUST explicitly label every finding as **`[BLOCKING]`** or **`[NON-BLOCKING]`**:
- **Blocking Criteria**: data loss risk, security boundary breach, privilege escalation, core architecture contract violation, false/exaggerated capability support claim, verification credibility defect.
- **Non-Blocking Criteria**: product-stage features deliverable in M1–M8, micro-optimizations, convenience features, completeness unrelated to immediate spike goal, clearly documented and safely bounded platform/spike constraints.

Keep every ADR **`Proposed`** and verify zero M1 directories (`apps/`, `crates/`, `packages/`).

## Required Output Format
1. **Verification Header**: Verified `git rev-parse HEAD`, `SKIFF_FINAL_DESIGN/` diff status, OS/toolchain.
2. **Per-Spike & ADR Verdict Table**: `SP-04`, `SP-08`, `SP-09` (Windows vs macOS `Blocked`), `SP-10`, `SP-11`, `ADR-005`..`ADR-009` (`Acceptable` | `Needs Rework` | `Blocked`).
3. **Required Coverage Gap Matrix**: Explicitly note every checklist item above that is `Verified` vs `Not Verified / Constrained` (e.g. IME input, TOCTOU, delegation, keyboard routing, region capture, commit-list parity, auth failure).
4. **Structured Findings (`CDX-W2-xxx`)**: Include `ID`, `classification: BLOCKING | NON-BLOCKING`, `severity`, `spike`, `location`, `expected`, `observed`, `evidence`, `design_alternative`.
5. **Gate Recommendation**: `APPROVE_WAVE2_EVIDENCE` | `REWORK_REQUIRED` | `BLOCKED`.
