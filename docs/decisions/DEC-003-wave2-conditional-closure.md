# DEC-003: M0 Wave 2 Conditional Disposition & `SP-08` Security Continuation

- **Status**: Conditionally Accepted (`SP-04`, `SP-09` Windows, `SP-10`, `SP-11`) / **`REWORK_REQUIRED` Retained (`SP-08`)** (`2026-12-14`)
- **Branch**: `spike/m0-wave2`
- **Verified Candidate SHA (Round 3 / 3 Cap)**: `faa53f10b0cab8456c61a618a8ec89f9b5b141aa` → Author rewrite `61e1960ebc2117242e5c5d1a4b901a5adb4c4c55` → Post-PNG-removal **`9b948c4c35be7b5d372287277d49fd485489d6ce`** (`spikes/` tree `7d631a600f8212ce62fab1235dd50803a5f7e2d4` unchanged; full mapping in [sha-migration-map.csv](../../.orchestration/reports/sha-migration-map.csv))
- **Original Unmodified Verifier Verdicts (Preserved Verbatim)**:
  - **Codex CLI**: **`REWORK_REQUIRED`** ([wave2-faa53f1/codex/raw-report.md](../../.orchestration/reports/wave2-faa53f1/codex/raw-report.md))
  - **Claude Code CLI**: **`PASS_WITH_CONSTRAINTS`** ([wave2-faa53f1/claude/raw-report.md](../../.orchestration/reports/wave2-faa53f1/claude/raw-report.md))
  - **Round 3 Summary**: [wave2-faa53f1/SUMMARY.md](../../.orchestration/reports/wave2-faa53f1/SUMMARY.md)

---

## 1. Conditionally Accepted Wave 2 Spikes (Within Verified Platform & Scope)

Wave 2 repeated auto-rework reached the 3-round cap and stopped. Within their empirically verified platform boundaries, the following four spikes are **conditionally accepted**:

| Spike | Disposition | Scope & Verified Evidence Basis | Follow-Up Obligations |
|---|---|---|---|
| **`SP-04`** (Terminal / PTY) | **Conditionally Accepted (Windows Scope)** | `5/5` ConPTY/ring-buffer tests, fail-closed `PaneJobObject`, exited-parent descendant kill, cross-snapshot split Hangul restoration (`ED 95 \| 9C`), `4KB>2KB` truncation flag (`ADR-005` `Proposed`). | M1 production runtime MUST pair `CreatePseudoConsole` with `CREATE_SUSPENDED` prior to Job assignment; Korean IME input, full TUI prompt loops, and macOS POSIX PTY remain unverified. |
| **`SP-09`** (Dockview / Native WebView) | **Conditionally Accepted (Windows IPC Scope) / `Blocked` (macOS)** | Round 2 (`4d44a80`, carried forward): 5-pane structural `toJSON`/`fromJSON` roundtrip, inactive-tab tick continuity (`6->10`), `ResizeObserver` `move_child_preview`, `hide()`/`show()` IPC, visible fallback open+close (`SP09_EXIT=0`) (`ADR-007` `Proposed`). | Pin Tauri `2.13.x` (`unstable` feature) + retain standalone fallback window; M4 interactive visual Z-order & keyboard/focus routing; macOS `WKWebView` remains **`Blocked`**. |
| **`SP-10`** (Native Git Engine) | **Conditionally Accepted (Provisional Hybrid Engine)** | Exact 500-OID parity (`5/5` `true`) across 100k linear & 4,201-commit/300-merge skewed-clock DAGs (`assert_eq!` + default divergence verified), `--no-force` worktree cleanup, `GIT_TERMINAL_PROMPT=0` offline error handling, max-2 fetch, 50-repo status (`ADR-008` `Proposed`). | Keep Hybrid (`git` CLI primary; `git2` provisional); perform targeted **`gix`** comparison probe + `libgit2` (`GPL-2.0-with-linking-exception`) license review before M0 stack lock; M6 interactive SSH/HTTPS auth failure check. |
| **`SP-11`** (Visual Review / Playwright) | **Conditionally Accepted (Windows Edge Scope)** | Round 2 (`4d44a80`, carried forward): `1440x900`/`1280x720`/`390x844@2x`, DPR=2 `clip` crop (`440x180`), `20,350/20,350` pixel masking, `VisualFeedbackBundle` exclusion of secret & original PNG, `3/3` Playwright report + honest `unexpected: 1` (`ADR-009` `Proposed`). | Node v24 Windows hosts MUST pass pure-ASCII `TEMP`/`TMP` to Playwright workers; macOS Safari/WebKit visual capture remains **`Blocked`**. |

---

## 2. `SP-08` Security Status — `REWORK_REQUIRED` Retained (Not Accepted)

- **`CDX-W2-030` Is NOT Closed**: Codex identified that `open_confined_write_file` opens the parent directory handle with `FILE_SHARE_WRITE` before creating the leaf by pathname (`pinned_target`), leaving a structural window for `FSCTL_SET_REPARSE_POINT` in-place junction mutation to create an outside file before post-open validation rejects it.
- **Fuzzing vs. Structural Safety Distinction**: Claude Code's 59,555 concurrent race attempts (33,628 parent swaps + 25,927 ancestor swaps yielding 0 escapes) demonstrates empirical resistance under one race harness, **NOT** structural proof of race-free file creation.
- **Pre-M0 Gate Security Probe Required**: Full Security Broker product implementation stays in M1, **except** before the final M0 Gate (Wave 5), Skiff must run a focused SP-08 security probe comparing technical feasibility of:
  1. `NtCreateFile` relative path opening via `OBJECT_ATTRIBUTES.RootDirectory` (parent directory handle)
  2. Parent directory handle access & omission/compatibility of `FILE_SHARE_WRITE`
  3. NTFS Alternate Data Stream (`:stream`) blocking (`CLD-W2-028`)
  4. Reparse point and NTFS junction mutation race defense
- **Mandatory Registered Security Contracts (All Stages)**:
  - `CDX-W2-030` (structural parent-reparse write confinement)
  - `CLD-W2-028` (NTFS ADS secret-name bypass defense)
  - Real Agent CLI (`claude`, `codex`, `agy`) `L2`/`L3` isolation verification
  - Isolation enforcement at process creation time (`CREATE_SUSPENDED` / container namespace entry)
  - Subagent delegation privilege escalation prevention
  - **Fail-Closed Policy**: Unattended `Autonomous` and related `Custom` profiles remain **denied** wherever verified CLI OS isolation is not established; any security control that fails or cannot be verified must disable the feature or lock it in an explicitly restricted state.
