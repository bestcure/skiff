# M0 Wave 4 Round 4 Summary — `SP-14` Targeted Closure & Physical Device Readiness (`022fe51`)

- **Branch**: `spike/m0-wave4`
- **Candidate SHA**: `022fe513a4a805619f986d7136d1262be74ef8e5`
- **Prior Baseline**: `3ee7740903cc21a3ded53c5f3c43197d063a40d1` (R3)
- **AGY Self-Check**: `test-kit-sanitizer.sh` (`SP14_KIT_SANITIZER_ALL_PASS`), `cargo build --release --bin sp14_host` (`0` warnings), `cargo test --release` (`4 passed; 0 failed`, `0.54s`, `0` leftover `skiff-sp14-*` dirs, `ws_queue_overflow_drops: 1`, `keepalive_rtt_ms: 0.132`, `ade_proc_us: 23`)

## 1. Independent Verdicts (Verbatim)

- **Codex (`codex-022fe51`)**: **`REWORK_REQUIRED`** — [codex/raw-report.md](codex/raw-report.md)
- **Claude Code (`claude-022fe51`)**: **`FAIL_BLOCKING_FOUND`** — [claude/raw-report.md](claude/raw-report.md)
- **Overall Track B Disposition (per Section 4 Single-Pass Rule)**: **`REWORK_REQUIRED`** (maximum 1 focused remediation + verification pass reached; **no second automatic patch loop started** pending user approval).

## 2. Prior Findings Closed vs Remaining/New Findings

### Closed Since R3 (`3ee7740`)
- **`CDX-W4R3-001` / `CLD-W4R3-001`**: Standalone stdin sanitizer (`spikes/m0/SP-14/kit/sanitize_log.py`) eliminates heredoc/stdin collision, preserves UTF-8/Korean & exit `42`, redacts longest-first paths & private Tailnet/LAN/IPv6 ranges, fails closed (`exit 2`) on empty logs (`test-kit-sanitizer.sh` exit `0` independently verified 2x).
- **`CDX-W4R3-002` (Partial — Queue Bound & Blocked-Sink Cancel)**: Deterministic `BlockingTestSink` (`Arc<Notify>`, zero sleeps) proves strict `WS_OUTBOUND_QUEUE_CAP = 64` saturation and `<250ms` cancellation on `Revoked`, `HostShutdown`, and `QueueOverflow`.
- **`CDX-W4R3-003`**: Single `1500ms` combined `host.shutdown()` + open WSS Close/EOF deadline + `800ms` concurrent `join_all` cleanup + writer abort handles.
- **`CLD-W4R3-004`**: Explicit assertion confirming latest `lease_changed` event sets `controller_device_id: None` upon controller revocation.

### New / Remaining Findings (`022fe51`)

| Finding ID | Origin vs New Cause | Product Risk vs Evidence Gap | Summary |
|---|---|---|---|
| **`CDX-W4R4-002` / `CLD-W4R4-001`** (`BLOCKING`) | **New** (introduced by R4 `try_send` backlog loop) | **Real functional regression** | `run_ws_session` feeds historical `backlog_msgs` via synchronous `try_send` into `64`-slot `out_tx` without awaiting or `snapshot_required` fallback; Claude R4 reproduced `0/3` delivered and `3/3` forced server disconnects at `260` events (while `60` events succeeded `3/3`). |
| **`CDX-W4R4-001`** (`BLOCKING`) | **New** (introduced in R4 `drive_ws_outbound` inner `select!`) | **Real cancellation race bug** | Inner `tokio::select!` guards `if !*receiver.borrow()` disable cancellation branches if revocation/shutdown/overflow flips true between `out_rx.recv()` and entering `select!`. |
| **`CDX-W4R4-003`** (`BLOCKING` Codex / Non-Blocking Claude `CLD-W4R4-004`) | **New** (launcher `-DataDir` cleanup defect) | **Real launcher data-safety bug** | `start-windows-host.ps1:85` recursively deletes `$DataDir` itself on exit even if caller supplied an existing directory, rather than creating & removing an owned disposable subdirectory. |
| **`CDX-W4R4-004`** (`BLOCKING` Codex / `CLD-W4R4-004`) | **New** (`Start-Process -ArgumentList $argsList`) | **Real launcher path bug** | `Start-Process` array joining breaks if `$DataDir` contains spaces. |
| **`CDX-W4R4-005` / `CLD-W4R4-002`** (`NON-BLOCKING`) | Partial (`cross_device_tests.rs:1199`) | **Test assertion polish** | Flood test prints `ws_queue_overflow_drops: 1` without asserting `>= 1` and drops `ws_stalled` before host shutdown. |
| **`CDX-W4R4-006` / `CLD-W4R4-003`** (`NON-BLOCKING`) | New (`run-macbook-wave4.sh:102`) | **Telemetry bug** | `MISSING_TOOLS` is mutated inside a pipe subshell, leaving `missing_tools: []` in `00-summary.json`. |
| **`CLD-W4R4-005`** (`NON-BLOCKING`, Unverified) | Pre-hardware boundary | **Physical iOS TLS check** | `rcgen 0.13` cert EKU/validity acceptance on physical iOS Safari (`IPHONE_CHECKLIST.md:15`) cannot be verified until physical iPhone execution. |

## 3. Structural Architecture Assessment & User Options

- **Structural Design Defect?**: **No.** Both independent verifiers confirmed bounded outbound channeling (`64`), `Notify`-synchronized cancellation, standalone UTF-8 stdin sanitization, single-deadline shutdown, and `SP-13` containment are structurally sound.
- **Recommended Options for User Decision**:
  - **Option A (Recommended before running on physical Windows/MacBook/iPhone)**: Authorize a single focused R5 micro-patch on `spike/m0-wave4` to fix `CDX-W4R4-001` (replace `if !*rx.borrow()` guards with `wait_for(|v| *v)`), `CDX-W4R4-002`/`CLD-W4R4-001` (cancellation-aware `out_tx.send` replay or `snapshot_required` for backlogs `> WS_OUTBOUND_QUEUE_CAP` + `> 64` reconnect test), `CDX-W4R4-003`/`004` (owned subdir cleanup + `-LiteralPath` + quoted args in `start-windows-host.ps1`), parent-shell `MISSING_TOOLS` in `run-macbook-wave4.sh`, and assert `ws_queue_overflow_drops >= 1`, followed by 1 quick Codex/Claude check.
  - **Option B (Proceed immediately with safety workaround on `022fe51`)**: Only pass a brand-new, empty, space-free `-DataDir C:\Temp\skiff-sp14-run` (or omit `-DataDir` to use `%TEMP%\skiff-sp14-live-host`), keep live test backlog `< 64` events, run physical MacBook/iPhone verification now, and carry `CDX-W4R4-001..004` / `CLD-W4R4-001` into M1.
