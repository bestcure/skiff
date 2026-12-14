# Skiff — Orchestration Status (`M0 Technical Validation`)

Single Entry Point for Skiff project validation status, independent verifier verdicts, and active user approval gates.

## 1. Current State Summary
- **Current Milestone**: `M0 — Technical Validation` (Product implementation `apps/`, `crates/`, `packages/`: **Not Started**)
- **Wave 1 Gate (Windows)**: `Conditional Acceptance` (SHA `4db7271e81af3b1c656cee287650f5c992ca75bb`, [`DEC-002`](docs/decisions/DEC-002-wave1-conditional-closure.md))
- **Wave 2 Gate (Windows)**: `Conditional Acceptance` for `SP-04`, `SP-09` (Win), `SP-10`, `SP-11`; `SP-08` remains `REWORK_REQUIRED` (SHA `faa53f10b0cab8456c61a618a8ec89f9b5b141aa`, [`DEC-003`](docs/decisions/DEC-003-wave2-conditional-closure.md))
- **Wave 3 Gate (Windows / Emulation Scope)**:
  - **Conditionally Accepted (`f9d06f8c1f50bee1f4830b4b714e263e46a0d945`, [`DEC-004`](docs/decisions/DEC-004-wave3-disposition.md))**: `SP-06`, `SP-07` (Desktop Emulation only; iPhone `Blocked`), `SP-12`, `SP-08-security-probe`, `SP-10-gix-probe`
  - **Git Engine Primary Candidate**: **`gix` + Git CLI Hybrid Engine** (`ADR-008` remains `Proposed` until Wave 5; Wave 2 `git2` benchmarks preserved; `uluru` `MPL-2.0` attribution in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md))
  - **`SP-13` R4 Focused Remediation (`spike/m0-wave3` @ `ff1e44b385619502b04d866e36b9708bc972da9e`)**: **`REWORK_REQUIRED`** *(Single-shot cap stopped; Codex = `APPROVE_SP13_R4`, Claude Code = `FAIL_BLOCKING_FOUND` on [`CLD-W3R4-001`](.orchestration/reports/wave3-r4-ff1e44b/SUMMARY.md) test hot-journal proof)*
- **Wave 4 Gate (`SP-14` Cross-Device Prep @ `spike/m0-wave4` `3ee7740903cc21a3ded53c5f3c43197d063a40d1`)**:
  - **Rounds Executed**: `3 of 3` (auto-rework **Stopped at cap**)
  - **Codex R3 (`-s read-only`)**: **`REWORK_REQUIRED`** (`CDX-W4R3-001`, `CDX-W4R3-002` Blocking; `CDX-W4R3-003` Non-Blocking)
  - **Claude Code R3 (`dontAsk`)**: **`FAIL_BLOCKING_FOUND`** (`CLD-W4R3-001` Blocking — same `run-macbook-wave4.sh` heredoc stdin defect as `CDX-W4R3-001`; `CLD-W4R3-002`..`006` Non-Blocking; Rust `sp14_host` & `2/2` Windows harness tests passed 3x with `0` warnings & `0` leaked temp dirs)
  - **Physical Hardware (`MacBook`, `iPhone`, Live `Tailscale Direct/DERP`, Physical `Reboot`)**: **`Blocked — Pending Physical Execution & User Fix Approval`**
- **Latest Reports**:
  - Wave 3 R3 Summary: [`.orchestration/reports/wave3-f9d06f8/SUMMARY.md`](.orchestration/reports/wave3-f9d06f8/SUMMARY.md)
  - Wave 3 R4 (`SP-13`) Summary: [`.orchestration/reports/wave3-r4-ff1e44b/SUMMARY.md`](.orchestration/reports/wave3-r4-ff1e44b/SUMMARY.md)
  - Wave 4 R3 (`SP-14`) Summary: [`.orchestration/reports/wave4-3ee7740/SUMMARY.md`](.orchestration/reports/wave4-3ee7740/SUMMARY.md)
  - Finding Register: [`.orchestration/FINDING_REGISTER.md`](.orchestration/FINDING_REGISTER.md)

## 2. Spike & Probe Status Overview

| Item | Branch / SHA | Verifier Verdicts | Current M0 Status / Constraints |
|---|---|---|---|
| `SP-08-security-probe` (`CDX-W2-030`/`CLD-W2-028`) | `spike/m0-wave3` (`af49cd7`) | Codex `Acceptable`, Claude `Passed` | Probe baseline accepted (`DEC-004`). **Formal `SP-08` stays `REWORK_REQUIRED`**; real-agent `L2`/`L3` = `Not Verified`; unattended `Autonomous`/`Custom` = `Denied`. |
| `SP-10-gix-probe` (`gix` + CLI Primary Candidate) | `spike/m0-wave3` (`f9d06f8`) | Codex `Acceptable`, Claude `Passed` | Provisional primary candidate (`DEC-004`); `ADR-008` `Proposed` until Wave 5; `uluru` (`MPL-2.0`) added to `THIRD_PARTY_NOTICES.md`. |
| `SP-06`, `SP-07` (Emul), `SP-12` (`ADR-010..012` `Proposed`) | `spike/m0-wave3` (`f9d06f8`) | Codex `Validated w/ Constraints`, Claude `PASS_WITH_CONSTRAINTS` | **Conditionally Accepted** (`DEC-004`) in Windows/emulation scope; initial targets (`50MB`/`200MB`/`1.5s`/`500ms`) & `24h`/`72h` soak unchanged. |
| `SP-13` R4 (`ADR-013` `Proposed`) | `spike/m0-wave3` (`ff1e44b`) | Codex `APPROVE_SP13_R4` / Claude `FAIL_BLOCKING_FOUND` | **`REWORK_REQUIRED`** (`CLD-W3R4-001` test hot-journal proof + `CLD-W3R4-002` macOS `__errno_location`); excluded from `SP-14` dependencies. |
| `SP-14` (`ADR-014` `Proposed`) & MacBook/iPhone Kit | `spike/m0-wave4` (`3ee7740`) | Codex `REWORK_REQUIRED` (`CDX-W4R3-001`/`002`) / Claude `FAIL_BLOCKING_FOUND` (`CLD-W4R3-001`) | Windows Rust harness verified (`2/2`, `0` warnings, `0` temp leaks, `0.129ms` Keep-Alive RTT / `24us` ADE); **`run-macbook-wave4.sh` requires 1-line `python3 -c` fix (`CDX-W4R3-001`/`CLD-W4R3-001`) before MacBook execution**. Physical MacBook/iPhone/Tailscale stay `Blocked`. |

## 3. Remaining Blocking Findings
1. **`CLD-W3R4-001` (`SP-13`, `ff1e44b`)**: Online Backup hot-journal recovery mechanism works (Claude verified manually on 6,000 pages), but `recovery_tests.rs` needs larger DB/step count asserting `-journal` magic header & target mutation before kill. (`CLD-W3R4-002`: replace `libc::__errno_location()` with `std::io::Error::last_os_error()` for macOS compile.)
2. **`CDX-W4R3-001` / `CLD-W4R3-001` (`SP-14` Kit, `3ee7740`)**: `run-macbook-wave4.sh` line 35 uses `python3 - <<'PY'`, which consumes heredoc script from stdin instead of piped log data (`0` bytes collected). Must change to `python3 -c "..."` before MacBook run.
3. **`CDX-W4R3-002` (`SP-14` Test, `3ee7740`)**: Bounded WSS revocation & `host.shutdown()` logic exists, but deterministic slow-consumer socket-stall backpressure cancellation test is not yet forced empirically (`recv` stall / slow sink).

## 4. Pending User Decisions / Approval Gates
1. **Authorize 1-line MacBook Script Fix (`CDX-W4R3-001`/`CLD-W4R3-001`) + Optional `SP-14` Test Hardening (`CDX-W4R3-002`)** before running `run-macbook-wave4.sh` on MacBook (required so MacBook logs are non-empty).
2. **Wave 4 Physical Hardware Execution Approval & Timing** (Est. **~55–75 min** per [`docs/verification/macos-platform-repro.md`](docs/verification/macos-platform-repro.md) & [`spikes/m0/SP-14/kit/`](spikes/m0/SP-14/kit/)): schedule physical Windows Host -> MacBook -> real iPhone Safari/PWA TLS trust & Tailscale Direct/DERP verification.
3. **`SP-13` (`CLD-W3R4-001` + `CLD-W3R4-002`) Closure Timing**: Authorize a targeted test+macOS-errno fix commit prior to Wave 5, or defer `CLD-W3R4-001`/`002` into M1 persistence recovery scope (keeping `SP-13` excluded from Wave 4 normal path).
4. **Wave 5 Final Gate & ADR Approval**: Remains **Locked / Not Started**.
