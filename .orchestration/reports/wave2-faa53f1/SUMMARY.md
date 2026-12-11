# M0 Wave 2 Round 3 (Final) Verification Summary (`faa53f10b0cab8456c61a618a8ec89f9b5b141aa`)

- **Branch / Final Candidate SHA**: `spike/m0-wave2` @ `faa53f10b0cab8456c61a618a8ec89f9b5b141aa` (`4d44a80..faa53f1`)
- **Codex Gate Recommendation**: **`REWORK_REQUIRED`** (`6086bc8bb7d92d2a4c9966e01596f7614452daced9d9335feda72488c156ca38`, `127.8s`, exit `0`) — `SP-04`, `SP-10` (+ `SP-09`, `SP-11` carried forward from Round 2) rated **`Acceptable`** / `Acceptable with constraints`; **1** new theoretical static-analysis `[BLOCKING]` finding **`CDX-W2-030`** on `SP-08` (`FILE_SHARE_WRITE` on parent dir handle allows in-place `FSCTL_SET_REPARSE_POINT` junction mutation before pathname-based `open(&pinned_target)`) + 2 `[NON-BLOCKING]` (`CDX-W2-031`, `CDX-W2-032`).
- **Claude Code Gate Verdict**: **`PASS_WITH_CONSTRAINTS`** (`a6e01b94d4cc0554e56a4f5f5349c37e7f3b56c0505f891bd45e06eb1daaba0f`, `456.2s`, exit `0`, denials `0`, tracked diff empty) — **0 `[BLOCKING]`** (`CLD-W2-001`, `CDX-W2-005`, `CDX-W2-011..015`, `CLD-W2-024` ALL **`RESOLVED`**; empirical adversarial fuzzing 33,628 parent-swap attempts + 25,927 ancestor-swap attempts yielded `0` outside writes); 7 `[NON-BLOCKING]` (`CLD-W2-025`..`031`, including `.env:x` NTFS ADS normalization in `CLD-W2-028`).
- **Wave 2 Iteration**: **`3 / 3` (Bounded Auto-Rework Cap Reached — Stopped per Policy)**

---

## 1. Consolidated Wave 2 Per-Spike Status Across Rounds 1–3

| Spike | Round 1 (`639237b`) | Round 2 (`4d44a80`) | Final Round 3 (`faa53f1`) — Codex | Final Round 3 (`faa53f1`) — Claude Code | Remaining Constraints / Action |
|---|---|---|---|---|---|
| `SP-04` / `ADR-005` | `REWORK` / `FAIL` | `Needs Rework` / `Pass` | **`Acceptable with constraints`** | **`PASS_WITH_CONSTRAINTS`** (`5/5` passed) | M1 `CreatePseudoConsole` + `CREATE_SUSPENDED` eliminates pre-assignment Job window; interactive TUI/IME/macOS POSIX PTY deferred |
| `SP-08` / `ADR-006` | `REWORK` / `FAIL` | `Acceptable` / `FAIL` | **`Rework required`** (`CDX-W2-030`) | **`PASS_WITH_CONSTRAINTS`** (`3/3` + adversarial P7/P8/P10 fuzz passed) | M1 host write broker MUST open relative to `RootDirectory` handle via `NtCreateFile` or omit `FILE_SHARE_WRITE` (`CDX-W2-030`) AND strip Windows `:stream` ADS suffixes (`CLD-W2-028`); Real-Agent `L2`/`L3` remains **`Not Verified`** (unattended `Autonomous`/`Custom` denied) |
| `SP-09` / `ADR-007` | `REWORK` / `FAIL` | **`Acceptable` (Win) / `Blocked` (macOS)** | Carried forward (`Acceptable` Win / `Blocked` macOS) | Carried forward (`Pass` Win / `Blocked` macOS) | Programmatic IPC & visible fallback verified on Windows; M4 visual compositor/keyboard focus + `macOS WKWebView` `Blocked` |
| `SP-10` / `ADR-008` | `REWORK` / `FAIL` | `Needs Rework` / `Pass` | **`Acceptable with constraints`** | **`PASS_WITH_CONSTRAINTS`** (parity `5/5` `true`) | `libgit2` `GPL-2.0-with-linking-exception` license compatibility requires approval before M0 stack lock; SSH/HTTPS interactive auth failure deferred to M6 |
| `SP-11` / `ADR-009` | `REWORK` / `FAIL` | **`Acceptable`** | Carried forward (`Acceptable`) | Carried forward (`Pass`, `3/3` + `unexpected: 1`) | Requires pure-ASCII `TEMP`/`TMP` on Node v24 Windows hosts; macOS Safari/WebKit `Blocked` |

## 2. Raw Artifacts (Unmodified & Verified Leak-Free)
- Codex Raw Report: [`codex/raw-report.md`](codex/raw-report.md)
- Claude Code Raw Report: [`claude/raw-report.md`](claude/raw-report.md)
