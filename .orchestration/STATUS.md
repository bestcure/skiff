# Skiff Orchestration Status (Single Entrypoint)

- **Updated At**: 2026-12-14T09:58:00+09:00
- **Current Milestone & Wave**: **M0 Technical Validation** — Wave 1 Conditionally Closed (`DEC-002`), Wave 2 Conditionally Accepted (`DEC-003`, except `SP-08` `REWORK_REQUIRED`), **Wave 3 Starting (`spike/m0-wave3`)**
- **Active Branches (`github.com/bestcure/skiff`)**:
  - `main` *(Default)*: Baseline specification ([`SKIFF_FINAL_DESIGN/docs/`](../SKIFF_FINAL_DESIGN/docs/)), [`Apache-2.0`](../LICENSE) license & notices ([`THIRD_PARTY_NOTICES.md`](../THIRD_PARTY_NOTICES.md)), and public status/decision docs (`spikes/` code NOT merged into `main`)
  - `develop`: Aligned with `main`
  - `spike/m0-wave1`: Wave 0–1 PoC spikes (`SP-01`, `SP-02`, `SP-03`, `SP-05`) & Wave 1–2 orchestration archives ([`sha-migration-map.csv`](reports/sha-migration-map.csv))
  - `spike/m0-wave2`: Wave 2 PoC spikes (`SP-04`, `SP-08`, `SP-09`, `SP-10`, `SP-11`) & `ADR-005`..`ADR-009` (`Proposed`) @ **`9b948c4c35be7b5d372287277d49fd485489d6ce`** *(pre-rewrite Candidate `faa53f10b0cab8456c61a618a8ec89f9b5b141aa`, identical `spikes/` tree `7d631a60`)*
  - `spike/m0-wave3` *(Next / Track A)*: `SP-08` Security Probe (`CDX-W2-030` + `CLD-W2-028`), minimal `gix` comparison Probe, and Wave 3 (`SP-06`, `SP-07`, `SP-12`, `SP-13`)

---

## 1. Spike Status & Independent Gate Verdicts

| Wave | Spike | Status | Codex Original Verdict | Claude Original Verdict | Report / Branch Pointer |
|---|---|---|---|---|---|
| Wave 1 | `SP-01` (Runtime) | **Conditionally Closed (Windows)** | `REWORK_REQUIRED` (Wave 1 overall) | `PASS_WITH_CONSTRAINTS` | `spike/m0-wave1`: `.orchestration/reports/trackA-ea1c7b1/SUMMARY.md` |
| Wave 1 | `SP-02` (Tauri Shell) | **Conditionally Closed (Windows)** | `Acceptable` (Win) / `Blocked` (macOS) | `PASS_WITH_CONSTRAINTS` | `spike/m0-wave1`: `.orchestration/reports/wave1-4a2e999/SUMMARY.md` |
| Wave 1 | `SP-03` (Agent CLIs) | **Conditionally Closed (`CDX-006` A+B)** | `REWORK_REQUIRED` (`CDX-006`) | `PASS_WITH_CONSTRAINTS` | [`DEC-002`](../docs/decisions/DEC-002-wave1-conditional-closure.md) |
| Wave 1 | `SP-05` (SQLite) | **Conditionally Closed (Windows)** | `Acceptable` (`CDX-021` Win lock) | `PASS_WITH_CONSTRAINTS` (`12/12`) | `spike/m0-wave1`: `.orchestration/reports/trackA-ea1c7b1/SUMMARY.md` |
| Wave 2 | `SP-04` (PTY / ConPTY) | **Conditionally Accepted (Windows)** | `Acceptable with constraints` | `PASS_WITH_CONSTRAINTS` (`5/5`) | `spike/m0-wave1`: `.orchestration/reports/wave2-faa53f1/SUMMARY.md` |
| Wave 2 | **`SP-08` (OS Isolation)** | **`REWORK_REQUIRED` (Retained)** | **`REWORK_REQUIRED` (`CDX-W2-030`)** | `PASS_WITH_CONSTRAINTS` (`3/3` + 59.5k fuzz) | [`DEC-003`](../docs/decisions/DEC-003-wave2-conditional-closure.md) · Probe queued on `spike/m0-wave3` |
| Wave 2 | `SP-09` (Dockview / WebView) | **Conditionally Accepted (Win IPC) / `Blocked` (macOS)** | `Acceptable` (Win) / `Blocked` (macOS) | `PASS_WITH_CONSTRAINTS` (Win) / `Blocked` | `spike/m0-wave1`: `.orchestration/reports/wave2-4d44a80/SUMMARY.md` |
| Wave 2 | `SP-10` (Git Engine) | **Conditionally Accepted (Hybrid provisional)** | `Acceptable with constraints` | `PASS_WITH_CONSTRAINTS` (`5/5` parity) | Minimal `gix` probe queued on `spike/m0-wave3` |
| Wave 2 | `SP-11` (Visual Review) | **Conditionally Accepted (Windows Edge)** | `Acceptable` | `PASS_WITH_CONSTRAINTS` (`3/3` + `unexpected: 1`) | `spike/m0-wave1`: `.orchestration/reports/wave2-4d44a80/SUMMARY.md` |
| Wave 3 | `SP-06`, `SP-07`, `SP-12`, `SP-13` | **In Progress (`spike/m0-wave3`)** | Pending | Pending | Tracked on `spike/m0-wave3` (results will sync here) |

---

## 2. Open Blocking & Mandatory Constraints

- **`CDX-W2-030` (`SP-08` — `[BLOCKING]`, Unresolved)**: Parent directory handle opened with `FILE_SHARE_WRITE` before pathname leaf creation still exposes an `FSCTL_SET_REPARSE_POINT` mutation race (`59,555` empirical fuzz attempts `!=` structural proof). Pre-M0 Security Probe evaluating `NtCreateFile(RootDirectory)` vs omitting `FILE_SHARE_WRITE` + `CLD-W2-028` ADS blocking runs in Track A.
- **Unattended `Autonomous` / `Custom` Execution**: **Denied by default** until real Agent CLI (`claude`, `codex`, `agy`) OS `L2`/`L3` isolation is verified.
- **Platform `Blocked`**: macOS (`SP-01/02/04/05/08/09/12/14`) & real iPhone validation deferred to Wave 4 ([`macos-platform-repro.md`](../docs/verification/macos-platform-repro.md)); Wave 4 has NOT started.

---

## 3. Pending User Approval Gates

1. **Wave 3 Completion Review & Wave 4 Authorization** *(after Wave 3 Codex + Claude Code independent verification finishes)*
2. **Wave 4 MacBook / iPhone Execution** (~45–65 min interactive test window upon entering Wave 4)
3. **Final Tech-Stack Lock (`git2` vs `gix`, `ADR-001`..`ADR-013` Promotion & M1 Authorization)** *(strictly at M0 Gate Wave 5 completion)*
