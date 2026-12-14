# Skiff — Orchestration Status (`M0 Technical Validation`)

Single Entry Point for Skiff project validation status, independent verifier verdicts, and active user approval gates.

## 1. Current State Summary
- **Current Milestone**: `M0 — Technical Validation` (Product implementation `apps/`, `crates/`, `packages/`: **Not Started**)
- **Wave 1 Gate (Windows)**: `Conditional Acceptance` (SHA `4db7271e81af3b1c656cee287650f5c992ca75bb`, [`DEC-002`](docs/decisions/DEC-002-wave1-conditional-closure.md))
- **Wave 2 Gate (Windows)**: `Conditional Acceptance` for `SP-04`, `SP-09` (Win), `SP-10`, `SP-11`; `SP-08` remains `REWORK_REQUIRED` (SHA `faa53f10b0cab8456c61a618a8ec89f9b5b141aa`, [`DEC-003`](docs/decisions/DEC-003-wave2-conditional-closure.md))
- **Wave 3 Gate (Windows / Emulation Scope)**:
  - **Conditionally Accepted (`f9d06f8c1f50bee1f4830b4b714e263e46a0d945`, [`DEC-004`](docs/decisions/DEC-004-wave3-disposition.md))**: `SP-06`, `SP-07` (Desktop Emulation only; iPhone `Blocked`), `SP-12`, `SP-08-security-probe`, `SP-10-gix-probe`
  - **Git Engine Primary Candidate**: **`gix` + Git CLI Hybrid Engine** (`ADR-008` remains `Proposed` until Wave 5; Wave 2 `git2` benchmarks preserved; `uluru` `MPL-2.0` attribution in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md))
  - **Track A — `SP-13` R5 Targeted Closure (`spike/m0-wave3` @ `ef1e1e95c698bcad230c217608b7c1c6e1ce9ec9`)**: **`REWORK_REQUIRED`** *(Single-pass remediation cap reached; no 2nd auto-patch loop started)*
    - **Codex R5 (`-s read-only`)**: **`REWORK_REQUIRED`** (`CDX-W3R5-001` Windows `has_root()` path escape & `CDX-W3R5-002` post-kill target SHA check in test Blocking; `CDX-W3R5-003` orphan `-wal` test vs `report.md` Non-Blocking; `CLD-W3R4-002`/`004`/`005` closed)
    - **Claude Code R5 (`dontAsk`)**: **`PASS_WITH_CONSTRAINTS`** (`0` Blocking; `2x` `3/3` Release pass, `0` warnings, `0` temp leaks; independent `sp13_worker` Experiments A/B/C verified orphan `-wal` rejection & byte-exact hot-journal restoration; `CLD-W3R5-001..006` Non-Blocking)
    - **Summary & Options**: [`wave3-r5-ef1e1e9/SUMMARY.md`](.orchestration/reports/wave3-r5-ef1e1e9/SUMMARY.md)
- **Track B — `SP-14` Wave 4 R4 Targeted Closure & Device Kit (`spike/m0-wave4` @ `022fe513a4a805619f986d7136d1262be74ef8e5`)**: **`REWORK_REQUIRED`** *(Single-pass remediation cap reached; no 2nd auto-patch loop started)*
  - **Codex R4 (`-s read-only`)**: **`REWORK_REQUIRED`** (Closed `CDX-W4R3-001`, `003`, `CLD-W4R3-001`, `004`; New Blocking `CDX-W4R4-001` watch-guard cancellation race, `CDX-W4R4-002` >64 backlog `try_send` overflow, `CDX-W4R4-003` launcher `-DataDir` deletion, `CDX-W4R4-004` unquoted path w/ spaces; Non-Blocking `005`–`006`)
  - **Claude Code R4 (`dontAsk`)**: **`FAIL_BLOCKING_FOUND`** (`CLD-W4R4-001` Blocking — empirically reproduced >64 backlog replay overflow at `260` events; `test-kit-sanitizer.sh` exit `0`, `sp14_host` `0` warnings, `2x` `4/4` Release pass, `0` temp leaks, loopback launcher health/conflict check verified; `CLD-W4R4-002..005` Non-Blocking)
  - **Physical Hardware (`MacBook`, `iPhone`, Live `Tailscale Direct/DERP`, Physical `Reboot`)**: **`Blocked — Pending Physical Execution`**
  - **Summary & Options**: [`wave4-r4-022fe51/SUMMARY.md`](.orchestration/reports/wave4-r4-022fe51/SUMMARY.md)
- **Latest Reports & Physical Readiness Assets**:
  - Wave 3 R5 (`SP-13`) Summary: [`.orchestration/reports/wave3-r5-ef1e1e9/SUMMARY.md`](.orchestration/reports/wave3-r5-ef1e1e9/SUMMARY.md) (`codex/raw-report.md`, `claude/raw-report.md`)
  - Wave 4 R4 (`SP-14`) Summary: [`.orchestration/reports/wave4-r4-022fe51/SUMMARY.md`](.orchestration/reports/wave4-r4-022fe51/SUMMARY.md) (`codex/raw-report.md`, `claude/raw-report.md`)
  - MacBook Execution Script (`spike/m0-wave4`): [`spikes/m0/SP-14/kit/run-macbook-wave4.sh`](https://github.com/bestcure/skiff/blob/spike/m0-wave4/spikes/m0/SP-14/kit/run-macbook-wave4.sh) + [`MACBOOK_RUNBOOK.md`](https://github.com/bestcure/skiff/blob/spike/m0-wave4/spikes/m0/SP-14/kit/MACBOOK_RUNBOOK.md)
  - iPhone Verification Runbook (`spike/m0-wave4`): [`spikes/m0/SP-14/kit/IPHONE_CHECKLIST.md`](https://github.com/bestcure/skiff/blob/spike/m0-wave4/spikes/m0/SP-14/kit/IPHONE_CHECKLIST.md)
  - Windows Host Launcher (`spike/m0-wave4`): [`spikes/m0/SP-14/kit/start-windows-host.ps1`](https://github.com/bestcure/skiff/blob/spike/m0-wave4/spikes/m0/SP-14/kit/start-windows-host.ps1) *(See `-DataDir` caveat below until `CDX-W4R4-003`/`004` fixed)*
  - Finding Register: [`.orchestration/FINDING_REGISTER.md`](.orchestration/FINDING_REGISTER.md)

## 2. Spike & Probe Status Overview

| Item | Branch / SHA | Verifier Verdicts | Current M0 Status / Constraints |
|---|---|---|---|
| `SP-08-security-probe` (`CDX-W2-030`/`CLD-W2-028`) | `spike/m0-wave3` (`ef1e1e9` / `af49cd7`) | Codex `Acceptable`, Claude `Passed` | Probe baseline accepted (`DEC-004`). **Formal `SP-08` stays `REWORK_REQUIRED`**; real-agent `L2`/`L3` = `Not Verified`; unattended `Autonomous`/`Custom` = `Denied`. |
| `SP-10-gix-probe` (`gix` + CLI Primary Candidate) | `spike/m0-wave3` (`ef1e1e9` / `f9d06f8`) | Codex `Acceptable`, Claude `Passed` | Provisional primary candidate (`DEC-004`); `ADR-008` `Proposed` until Wave 5; `uluru` (`MPL-2.0`) added to `THIRD_PARTY_NOTICES.md`. |
| `SP-06`, `SP-07` (Emul), `SP-12` (`ADR-010..012` `Proposed`) | `spike/m0-wave3` (`ef1e1e9` / `f9d06f8`) | Codex `Validated w/ Constraints`, Claude `PASS_WITH_CONSTRAINTS` | **Conditionally Accepted** (`DEC-004`) in Windows/emulation scope; initial targets (`50MB`/`200MB`/`1.5s`/`500ms`) & `24h`/`72h` soak unchanged. |
| `SP-13` R5 (`ADR-013` `Proposed`) | `spike/m0-wave3` (`ef1e1e9`) | Codex `REWORK_REQUIRED` / Claude `PASS_WITH_CONSTRAINTS` | **`REWORK_REQUIRED`** (`CDX-W3R5-001` `has_root()` Windows path bypass, `CDX-W3R5-002` post-kill target SHA test assertion); macOS remains `Blocked`; excluded from `SP-14` runtime paths. |
| `SP-14` R4 (`ADR-014` `Proposed`) & Physical Device Kit | `spike/m0-wave4` (`022fe51`) | Codex `REWORK_REQUIRED` (`CDX-W4R4-001..004`) / Claude `FAIL_BLOCKING_FOUND` (`CLD-W4R4-001`) | Standalone UTF-8 kit sanitizer (`SP14_KIT_SANITIZER_ALL_PASS`), `4/4` Release tests (`0` warnings, `0` temp leaks, `ws_queue_overflow_drops: 1`), `BlockingTestSink` cancellation, `0.132ms` RTT / `23us` ADE verified; **`REWORK_REQUIRED`** on R4 new regressions before Windows/Package closure. Physical MacBook/iPhone/Tailscale stay `Blocked`. |

## 3. Remaining Blocking Findings
1. **`CDX-W3R5-001` (`SP-13`, `ef1e1e9`)**: Windows root-relative artifact path (`\outside.txt`) is not `is_absolute()`, lacks `Prefix`/`ParentDir`, and bypasses `validate_rel_path` (`has_root()` missing).
2. **`CDX-W3R5-002` (`SP-13`, `ef1e1e9`)**: `recovery_tests.rs` checks hot-journal header post-kill and reopens SQLite, but does not directly hash `target_db` between `kill()`/`wait()` and reopening SQLite.
3. **`CDX-W4R4-002` / `CLD-W4R4-001` (`SP-14`, `022fe51`)**: `run_ws_session` replays historical backlog via synchronous `try_send` into the `64`-cap outbound channel; backlogs exceeding `64` events (`260` reproduced `0/3` by Claude R4) fail with `QueueOverflow` instead of awaiting capacity or falling back to `snapshot_required`.
4. **`CDX-W4R4-001` (`SP-14`, `022fe51`)**: `drive_ws_outbound` inner `tokio::select!` guards `if !*receiver.borrow()` disable cancellation branches if revocation/shutdown/overflow flips true between dequeue and polling `send_text`.
5. **`CDX-W4R4-003` (`SP-14` Kit, `022fe51`)**: `start-windows-host.ps1:85` recursively deletes `$DataDir` itself on exit even if caller supplied an existing directory (safe only when omitting `-DataDir` or passing a brand-new empty folder).
6. **`CDX-W4R4-004` (`SP-14` Kit, `022fe51`)**: `start-windows-host.ps1:44` `Start-Process -ArgumentList $argsList` fails if `$DataDir` contains spaces.

## 4. Pending User Decisions / Approval Gates
1. **Option A vs Option B on Track A & Track B Residual Blocking Findings**:
   - **Option A (Recommended)**: Authorize 1 final tightly scoped micro-patch on `SP-13` (`has_root()` + post-kill target SHA check + orphan `-wal` test) and `SP-14` (`wait_for` watch checks, bounded `out_tx.send` replay for `> 64` backlog, owned subdir delete + quoted args in `start-windows-host.ps1`, parent-shell `MISSING_TOOLS`) with 1 quick Codex/Claude check **before** executing the physical Windows -> MacBook -> iPhone test session.
   - **Option B**: Run physical MacBook/iPhone verification immediately on `022fe51` (omitting `-DataDir` or passing a space-free disposable path like `C:\Temp\skiff-sp14-run`, keeping test session backlog `< 64` events), while keeping `CDX-W3R5-001..002` and `CDX-W4R4-001..004` / `CLD-W4R4-001` tracked for M1 / final M0 closure.
2. **Physical Hardware Execution Schedule (`~55–75 min` total / `~20–25 min` active)**: Execute Windows Host -> MacBook `run-macbook-wave4.sh` -> physical iPhone Safari/PWA TLS trust & Tailscale Direct/DERP verification.
3. **Wave 5 Final Gate & ADR Approval**: Remains **Locked / Not Started** (`ADR-001..014` `Proposed`, `SP-08` `REWORK_REQUIRED`, `apps/`/`crates/`/`packages/` non-existent).
