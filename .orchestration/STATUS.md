# Skiff — Orchestration Status (`M0 Technical Validation`)

Single Entry Point for Skiff project validation status, independent verifier verdicts, and active user approval gates.

## 1. Current State Summary
- **Current Milestone**: `M0 — Technical Validation` (Product implementation `apps/`, `crates/`, `packages/`: **Not Started**)
- **Wave 1 Gate (Windows)**: `Conditional Acceptance` (SHA `4db7271e81af3b1c656cee287650f5c992ca75bb`, [`DEC-002`](docs/decisions/DEC-002-wave1-conditional-closure.md))
- **Wave 2 Gate (Windows)**: `Conditional Acceptance` for `SP-04`, `SP-09` (Win), `SP-10`, `SP-11`; `SP-08` remains `REWORK_REQUIRED` (SHA `faa53f10b0cab8456c61a618a8ec89f9b5b141aa`, [`DEC-003`](docs/decisions/DEC-003-wave2-conditional-closure.md))
- **Wave 3 Gate (Windows / Emulation Scope)**:
  - **Conditionally Accepted (`f9d06f8c1f50bee1f4830b4b714e263e46a0d945`, [`DEC-004`](docs/decisions/DEC-004-wave3-disposition.md))**: `SP-06`, `SP-07` (Desktop Emulation only; iPhone `Blocked`), `SP-12`, `SP-08-security-probe`, `SP-10-gix-probe`
  - **Git Engine Primary Candidate**: **`gix` + Git CLI Hybrid Engine** (`ADR-008` remains `Proposed` until Wave 5; Wave 2 `git2` benchmarks preserved; `uluru` `MPL-2.0` attribution in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md))
  - **Track A — `SP-13` R6 Final Focused Closure (`spike/m0-wave3` @ `99f01f2ed8fd25229c63debfb5a2f7962540d652`; prior R5 `ef1e1e9`)**: **`REWORK_REQUIRED`** *(Single-pass Option A remediation completed; no further auto-patch loop)*
    - **Codex R6 (`-s read-only`)**: **`APPROVE_SP13_WINDOWS`** (`0` Blocking; `CDX-W3R5-001..003` closed; `CDX-W3R6-001` Non-Blocking doc note)
    - **Claude Code R6 (`dontAsk`)**: **`FAIL_BLOCKING_FOUND`** (`CDX-W3R5-001..003` all closed; `2x` `5/5` Release pass, `0` warnings, `0` temp leaks; new **`Security / Data Loss`** Blocking `CLD-W3R6-001` orphan `<target>-journal` replay on absent target; `CLD-W3R6-002..004` Non-Blocking)
    - **Summary**: [`wave3-r6-99f01f2/SUMMARY.md`](.orchestration/reports/wave3-r6-99f01f2/SUMMARY.md)
- **Track B — `SP-14` Wave 4 R5 Final Focused Closure & Device Kit (`spike/m0-wave4` @ `52bce208262ab1ec86b83096fade1463ddb2d968`; prior R4 `022fe51`)**: **`REWORK_REQUIRED`** *(Single-pass Option A remediation completed; no further auto-patch loop)*
  - **Codex R5 (`-s read-only`)**: **`REWORK_REQUIRED`** (`CDX-W4R4-001`, `003`–`006` closed; new **`Core Capability Failure`** Blocking `CDX-W4R5-001` DB mutex released before `events_tx.send()` allows concurrent multi-thread out-of-order broadcast; `CDX-W4R5-002` Non-Blocking `LIMIT 2001`)
  - **Claude Code R5 (`dontAsk`)**: **`PASS_WITH_CONSTRAINTS`** (`0` Blocking; `CDX-W4R4-001..006` & `CLD-W4R4-001..004` closed; **10x** `5/5` Release pass, `test-kit-sanitizer.sh` exit `0`, `test-windows-launcher.ps1` exit `0`, `0` warnings, `0` temp leaks; `CLD-W4R5-001..004` Non-Blocking)
  - **Physical Hardware (`MacBook`, `iPhone`, Live `Tailscale Direct/DERP`, Physical `Reboot`)**: **`Blocked — Pending Physical Execution`**
  - **Summary**: [`wave4-r5-52bce20/SUMMARY.md`](.orchestration/reports/wave4-r5-52bce20/SUMMARY.md)
- **Latest Reports & Physical Readiness Assets**:
  - Wave 3 R6 (`SP-13`) Summary: [`.orchestration/reports/wave3-r6-99f01f2/SUMMARY.md`](.orchestration/reports/wave3-r6-99f01f2/SUMMARY.md) (`codex/raw-report.md`, `claude/raw-report.md`)
  - Wave 4 R5 (`SP-14`) Summary: [`.orchestration/reports/wave4-r5-52bce20/SUMMARY.md`](.orchestration/reports/wave4-r5-52bce20/SUMMARY.md) (`codex/raw-report.md`, `claude/raw-report.md`)
  - MacBook Execution Script (`spike/m0-wave4`): [`spikes/m0/SP-14/kit/run-macbook-wave4.sh`](https://github.com/bestcure/skiff/blob/spike/m0-wave4/spikes/m0/SP-14/kit/run-macbook-wave4.sh) + [`MACBOOK_RUNBOOK.md`](https://github.com/bestcure/skiff/blob/spike/m0-wave4/spikes/m0/SP-14/kit/MACBOOK_RUNBOOK.md)
  - iPhone Verification Runbook (`spike/m0-wave4`): [`spikes/m0/SP-14/kit/IPHONE_CHECKLIST.md`](https://github.com/bestcure/skiff/blob/spike/m0-wave4/spikes/m0/SP-14/kit/IPHONE_CHECKLIST.md)
  - Windows Host Launcher (`spike/m0-wave4`): [`spikes/m0/SP-14/kit/start-windows-host.ps1`](https://github.com/bestcure/skiff/blob/spike/m0-wave4/spikes/m0/SP-14/kit/start-windows-host.ps1)
  - Finding Register: [`.orchestration/FINDING_REGISTER.md`](.orchestration/FINDING_REGISTER.md)

## 2. Spike & Probe Status Overview

| Item | Branch / SHA | Verifier Verdicts | Current M0 Status / Constraints |
|---|---|---|---|
| `SP-08-security-probe` (`CDX-W2-030`/`CLD-W2-028`) | `spike/m0-wave3` (`99f01f2` / `af49cd7`) | Codex `Acceptable`, Claude `Passed` | Probe baseline accepted (`DEC-004`). **Formal `SP-08` stays `REWORK_REQUIRED`**; real-agent `L2`/`L3` = `Not Verified`; unattended `Autonomous`/`Custom` = `Denied`. |
| `SP-10-gix-probe` (`gix` + CLI Primary Candidate) | `spike/m0-wave3` (`99f01f2` / `f9d06f8`) | Codex `Acceptable`, Claude `Passed` | Provisional primary candidate (`DEC-004`); `ADR-008` `Proposed` until Wave 5; `uluru` (`MPL-2.0`) added to `THIRD_PARTY_NOTICES.md`. |
| `SP-06`, `SP-07` (Emul), `SP-12` (`ADR-010..012` `Proposed`) | `spike/m0-wave3` (`99f01f2` / `f9d06f8`) | Codex `Validated w/ Constraints`, Claude `PASS_WITH_CONSTRAINTS` | **Conditionally Accepted** (`DEC-004`) in Windows/emulation scope; initial targets (`50MB`/`200MB`/`1.5s`/`500ms`) & `24h`/`72h` soak unchanged. |
| `SP-13` R6 (`ADR-013` `Proposed`) | `spike/m0-wave3` (`99f01f2`) | Codex `APPROVE_SP13_WINDOWS` / Claude `FAIL_BLOCKING_FOUND` | All R5 findings (`CDX-W3R5-001..003`) closed (`5/5` x2, `0` warnings, `0` temp leaks); **`REWORK_REQUIRED`** on `CLD-W3R6-001` (`Security / Data Loss`: orphan `<target>-journal` replay on absent target); macOS remains `Blocked`; excluded from `SP-14`. |
| `SP-14` R5 (`ADR-014` `Proposed`) & Physical Device Kit | `spike/m0-wave4` (`52bce20`) | Codex `REWORK_REQUIRED` (`CDX-W4R5-001`) / Claude `PASS_WITH_CONSTRAINTS` | `CDX-W4R4-001..006` & `CLD-W4R4-001..004` closed; **`5/5`** Release x10 (`270` backlog replay `0` overflow, `PrePollRevokeSink`, `overflow_drops=1`, `0.118ms` RTT / `22us` ADE), `SP14_KIT_SANITIZER_ALL_PASS`, `SP14_WINDOWS_LAUNCHER_ALL_PASS` (`0` warnings, `0` temp leaks); **`REWORK_REQUIRED`** on `CDX-W4R5-001` concurrent broadcast ordering; Physical MacBook/iPhone/Tailscale stay `Blocked`. |

## 3. Remaining Core Blocking Findings & Deferred Items
1. **`CLD-W3R6-001` (`SP-13`, `99f01f2` — `Security / Data Loss`, BLOCKING)**: Absent `<target>` guard checks `<target>-wal` but omits orphan `<target>-journal`, allowing stale journal replay onto a restored DB (`SP-14` does not call `SP-13` restore, so physical Wave 4 run is unaffected; must fix prior to Wave 5 / M1 Persistence Broker).
2. **`CDX-W4R5-001` (`SP-14`, `52bce20` — `Core Capability Failure`, BLOCKING)**: `append_event` / `handle_commands` release `with_db` mutex before calling `events_tx.send()`, allowing concurrent multi-thread producers to broadcast events out of `seq` order (`M1` Outbox / serialized broadcast target; safe for single-operator physical runbook verification).
3. **Deferred Non-Blocking Items (`Product Hardening` / `Invalid Technical Evidence` / `Maintainability`)**: `CDX-W3R6-001`/`CLD-W3R6-002..004` (`SP-13` report row, stale `ADR-013` R4/R5 text, verify TOCTOU -> M1 Broker), `CDX-W4R5-002`/`CLD-W4R5-004` (`LIMIT 2001` replay query -> M1), `CLD-W4R5-001..003` (`-DataDir` trailing `\` guard, empty `skiff-sp14-live-host` folder note in `MACBOOK_RUNBOOK.md:71`, busy-port message assertion).

## 4. Pending User Decisions / Execution Gates
1. **Physical Hardware Execution (`~55–75 min` total / `~20–25 min` active)**: Run Windows Host (`start-windows-host.ps1` without trailing `\` if passing `-DataDir`) -> MacBook (`run-macbook-wave4.sh`) -> physical iPhone (`IPHONE_CHECKLIST.md`) over Tailscale/LAN.
2. **Wave 5 Final Gate & ADR Approval**: Remains **Locked / Not Started** (`ADR-001..014` `Proposed`, `SP-08` `REWORK_REQUIRED`, `apps/`/`crates/`/`packages/` non-existent).
