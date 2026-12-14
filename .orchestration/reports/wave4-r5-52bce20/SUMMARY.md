# M0 Wave 4 Round 5 Summary — `SP-14` Targeted Closure & Physical Readiness (`52bce20`)

- **Branch**: `spike/m0-wave4`
- **Candidate SHA**: `52bce208262ab1ec86b83096fade1463ddb2d968`
- **Prior Baseline**: `022fe513a4a805619f986d7136d1262be74ef8e5` (R4)
- **AGY Self-Check**: `test-kit-sanitizer.sh` (`SP14_KIT_SANITIZER_ALL_PASS`), `test-windows-launcher.ps1` (`SP14_WINDOWS_LAUNCHER_ALL_PASS`), `cargo build --release --bin sp14_host` (`0` warnings), `cargo test --release` (`5 passed; 0 failed`, `0.64s`, `0` leftover `skiff-sp14-*` dirs, `SP14_BACKLOG_REPLAY_260`: `270` events `1..=270` w/ `0` overflow, `SP14_BACKPRESSURE_PROBE`: `healthy_msgs_received: 257`, `ws_queue_overflow_drops: 1`, `stalled_revoke_ms: 6`, `0.118ms` RTT / `22us` ADE)

## 1. Independent Verdicts (Verbatim)

- **Codex (`codex-52bce20`)**: **`REWORK_REQUIRED`** (`CDX-W4R4-001`, `003`–`006` closed; `CDX-W4R5-001` `Core Capability Failure` Blocking; `CDX-W4R5-002` `Product Hardening` Non-Blocking) — [codex/raw-report.md](codex/raw-report.md)
- **Claude Code (`claude-52bce20`)**: **`PASS_WITH_CONSTRAINTS`** (`0` Blocking; `CDX-W4R4-001..006` & `CLD-W4R4-001..004` closed; **10x** `5/5` Release pass, `test-kit-sanitizer.sh` exit `0`, `test-windows-launcher.ps1` exit `0`, `0` warnings, `0` temp leaks; `CLD-W4R5-001..004` Non-Blocking) — [claude/raw-report.md](claude/raw-report.md)
- **Overall Track B Disposition (per Section 3 Single-Pass Cap)**: **`REWORK_REQUIRED`** *(Single remediation + independent verification pass completed; no extra auto-patch loop started; Physical MacBook / iPhone / Tailscale Direct-DERP / Reboot remain `Blocked`)*

## 2. Prior Findings (`022fe51`) Closure Summary

- **`CDX-W4R4-001` (CLOSED)**: `wait_flag_true` (`watch::Receiver::wait_for`) eliminates dequeue-to-poll guard races; `PrePollRevokeSink` deterministically proves `Revoked` + Close + unpolled `send_fut`.
- **`CDX-W4R4-002` / `CLD-W4R4-001` (CLOSED by Claude; Partial Codex per live multi-thread race)**: `WS_OUTBOUND_QUEUE_CAP = 64` preserved; cancellation-aware `out_tx.reserve().await` replays `260` DB events + `10` concurrent events (`1..=270`, `0` overflow).
- **`CDX-W4R4-003` / `CDX-W4R4-004` / `CLD-W4R4-004` (CLOSED)**: `Quote-Win32Arg` preserves space+Korean paths; caller `-DataDir` & pre-existing user files survive both clean exits and port conflicts (`test-windows-launcher.ps1` verified); `"TCP endpoint"` wording accurate.
- **`CDX-W4R4-005` / `CLD-W4R4-002` (CLOSED)**: `overflow_drops >= 1` asserted and stalled socket kept open through `host.shutdown()`.
- **`CDX-W4R4-006` / `CLD-W4R4-003` (CLOSED)**: Parent-shell `MISSING_TOOLS` collection verified by restricted-PATH Step `4b` in `test-kit-sanitizer.sh`.

## 3. Residual Findings & Classification (Section 3 Taxonomy)

| Finding ID | Category | Severity | M0 / Physical Impact & Disposition |
|---|---|---|---|
| **`CDX-W4R5-001`** | **`Core Capability Failure`** | **BLOCKING** | **Broadcast ordering outside DB mutex**: `append_event` and `handle_commands` release `with_db` mutex before calling `events_tx.send()`. Concurrent multi-thread HTTP handlers can commit `seq 261..262` and pause before broadcasting `263..264` first, delivering live events out of sequence. Tracked for **M1 Host Event Outbox / Sequenced Broadcaster** (or single targeted serialize-under-lock fix prior to Wave 5). Does not prevent single-operator physical device smoke runbook (`start-windows-host.ps1`), provided concurrent multi-writer ordering stays noted as unverified under multi-client parallel writes. |
| **`CLD-W4R5-001`** | `Product Hardening` | Non-Blocking | **Trailing backslash on `-DataDir`**: Passing `-DataDir "C:\path\"` (trailing `\`) preserves caller files cleanly (fails safe), but `Resolve-Path` retains trailing `\` so `Split-Path -Parent` ownership check warns and leaves `skiff-run-*` behind on exit. Workaround: omit `-DataDir` or pass path without trailing `\`. Deferred to **M1 Launcher Polish** / next kit touch. |
| **`CLD-W4R5-002`** | `Invalid Technical Evidence` | Non-Blocking | **`MACBOOK_RUNBOOK.md:71` cleanup text**: Default `%TEMP%\skiff-sp14-live-host` wrapper folder remains empty while inner `skiff-run-*` is deleted automatically. Deferred / note in runbook instructions. |
| **`CDX-W4R5-002` / `CLD-W4R5-004`** | `Product Hardening` | Non-Blocking | Replay SQL query reads all rows `> since` before checking `evs.len() > MAX_WS_REPLAY_EVENTS = 2000`. Use SQL `LIMIT 2001` in **M1 Host Protocol**. |
| **`CLD-W4R5-003`** | `Maintainability / Optimization` | Non-Blocking | `test-windows-launcher.ps1` busy-port test checks `LASTEXITCODE != 0` without asserting `"already in use"` string. Harden in **M1 Kit Tests**. |

## 4. Physical Readiness Boundary
- Windows harness (`5/5` Release x10 Claude, `SP14_KIT_SANITIZER_ALL_PASS`, `SP14_WINDOWS_LAUNCHER_ALL_PASS`) verified; **Physical MacBook, Real iPhone Safari/PWA, Live Tailscale Direct/DERP, and OS Reboot remain `Blocked`** pending user hardware execution. `ADR-014` remains **`Proposed`**.
