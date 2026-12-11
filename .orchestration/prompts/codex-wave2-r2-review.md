# Independent Codex Targeted Round 2 Review — M0 Wave 2 (`4d44a80`)

You are **Codex**, acting as the **independent code, architecture, security, and performance reviewer** for Skiff.
You are running in an **isolated read-only Git worktree**. Do NOT edit or create any repository files. Do NOT include literal OS usernames, personal/corporate emails, raw secrets, or MCP/skills/plugin lists in your report.

## Mandatory Preconditions
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**.
2. Verify `git diff main -- SKIFF_FINAL_DESIGN` is **empty** and zero M1 directories (`apps/`, `crates/`, `packages/`) exist.
3. Inspect the Round 2 remediation diff (`git diff 639237b18142b8eef36203b04d74f3b8019341bf..{{CANDIDATE_SHA}}`) alongside `docs/adr/ADR-005`..`ADR-009` (`Proposed`) and spike reports (`spikes/m0/SP-04`, `SP-08`, `SP-09`, `SP-10`, `SP-11`).
4. **Targeted Round 2 Scope**: Do NOT re-run Wave 1 (`SP-01/02/03/05`). Focus on verifying resolution of ALL Round 1 `[BLOCKING]` findings (`CDX-W2-001`..`CDX-W2-010`, `CLD-W2-001`..`CLD-W2-006`) and their direct regression surfaces.

## Targeted Verification Checklist (`SP-04`, `SP-08`, `SP-09`, `SP-10`, `SP-11`)

1. **`SP-04` (`CDX-W2-001`, `CDX-W2-002`, `CLD-W2-004`)**:
   - Verify `kill_pane` error propagation, Win32 `PaneJobObject` (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) grandchild termination, `try_wait()` natural exit sync (`exited=true`), `write_input` rejection on exited panes, `revoke_control_lease` authorization, and `decode_utf8_stream_incremental` split multi-byte Hangul decoding + `truncated` / `raw_bytes` handling.
   - Verify `SP-04/report.md`, `raw/conpty-cli-probes.json`, `xterm-harness`, and `ADR-005` honestly scope probes to startup ANSI + resize IPC and Hangul UTF-8 output (not IME input or full interactive TUI completion).

2. **`SP-08` (`CDX-W2-003`, `CDX-W2-004`, `CDX-W2-005`, `CLD-W2-001`, `CLD-W2-002`)**:
   - Verify `SP-08/src/lib.rs`, `src/main.rs`, `tests/isolation_tests.rs`, `raw/os-isolation-probe.json`, `report.md`, and `ADR-006`:
   - Confirm relative paths anchor strictly to `canon_root` (never process `cwd`), extended secret patterns (`.env`, `.env.*`, `id_rsa`, `id_ed25519`, `credentials.json`, `.pfx`, `.key`, `.pem`, `.secret`), and `open_confined_readonly_file` reparse/hardlink (`nNumberOfLinks <= 1`) / post-open `GetFinalPathNameByHandleW` checks — with explicit documentation of external child syscall TOCTOU limits without L2/L3.
   - Confirm `KillOnCloseJob::spawn_suspended_in_job` uses `CREATE_SUSPENDED` + `assign_pid` + resume, host-authoritative `ApprovalRegistry::issue_approval` / `consume_exact` rejects forged/unknown IDs and wrong `actor_id`, `evaluate_delegated_execution` enforces parent ceiling, and unattended `Custom` + `Autonomous` are denied `< L2OsSandbox`.
   - Confirm same-user `icacls` and `alpine:3.22` Docker checks are labeled **primitive-only**, and `real_agent_l2_l3_overall` states **`Not Verified`**.

3. **`SP-09` (`CDX-W2-008`, `CLD-W2-006`)**:
   - Verify `SP-09/src/App.tsx`, `src-tauri/src/lib.rs`, `raw/sp09-probe.json`, `report.md`, `docs/verification/macos-platform-repro.md`, and `ADR-007`:
   - Confirm per-panel `panelTicks`, inactive-tab (`"hidden-git"` behind active `"term"`) progression proof, structural layout roundtrip equality (`structuralLayoutRoundtripOk`), live `ResizeObserver` `move_child_preview` calls (`resizeObserverMoveCount`), visible fallback window open (`is_visible()`) + checked `win.close()`, honest IPC-scoped claims, Tauri `unstable` pinning risk, and macOS `Blocked` status.

4. **`SP-10` (`CDX-W2-006`, `CDX-W2-007`, `CLD-W2-003`)**:
   - Verify `SP-10/src/lib.rs`, `src/main.rs`, `raw/sp10-benchmark.json`, `report.md`, and `ADR-008`:
   - Confirm matched-sort apples-to-apples benchmarks (`Sort::NONE` vs `rev-list`, `Sort::TOPOLOGICAL|TIME` vs `--date-order`) with cold/warm separation, `commit-graph` separation, skewed 300-merge 4.2k DAG fixture, and strict 500-OID parity assertions.
   - Confirm `safe_remove_worktree` passes `--force` ONLY when `force == true`, offline `GIT_TERMINAL_PROMPT=0` fetch error handling avoids panics/unwraps, and `ADR-008` flags `libgit2` `GPL-2.0-with-linking-exception` license review.

5. **`SP-11` (`CDX-W2-009`, `CDX-W2-010`, `CLD-W2-005`)**:
   - Verify `SP-11/tests/visual-review.spec.mjs`, `raw/playwright-report.json`, `raw/honest-failure-report.json`, `raw/coord-redaction-proof.json`, `raw/region-capture-proof.json`, `raw/visual-feedback-bundle.json`, `report.md`, and `ADR-009`:
   - Confirm clean `3/3` Playwright JSON report (`unexpected: 0`) + preserved `unexpected: 1` honest failure report, DPR=2 `clip` region capture, `100%` per-pixel redacted rect scan (`nonMaskedPixels: 0`), and serialized outbound `VisualFeedbackBundle` excluding `SYNTH_SECRET_TOKEN_9911` and original PNG bytes while separating annotations/feedback items from original image.

## Required Output Format
1. **Verification Header**: Verified `git rev-parse HEAD`, `SKIFF_FINAL_DESIGN/` diff status, diff range checked.
2. **Round 1 Blocking Disposition Table (`CDX-W2-001`..`CDX-W2-010`, `CLD-W2-001`..`CLD-W2-006`)**: `ID | Spike | Status (RESOLVED | STILL_OPEN) | Evidence`.
3. **Per-Spike & ADR Verdict Table**: `SP-04`, `SP-08`, `SP-09` (Win / macOS `Blocked`), `SP-10`, `SP-11`, `ADR-005`..`ADR-009` (`Acceptable` | `Needs Rework` | `Blocked`).
4. **New / Remaining Findings (`CDX-W2-xxx`)**: Explicitly marked **`[BLOCKING]`** or **`[NON-BLOCKING]`** per existing Wave 2 policy.
5. **Gate Recommendation**: `APPROVE_WAVE2_EVIDENCE` | `REWORK_REQUIRED` | `BLOCKED`.
