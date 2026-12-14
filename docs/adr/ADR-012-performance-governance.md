# ADR-012: Idle-First Process Accounting, Bounded Queues & Resource Governance (`Proposed`)

- **Status**: Proposed (Pending M0 Wave 3 Codex Review, Claude Code Independent Verification, and Final M0 ADR Approval)
- **Milestone**: M0 (`SP-12`, Branch `spike/m0-wave3`)
- **Candidate Mechanisms**: Separate Tokio priority lanes (`Critical` main-bot vs bounded `Background` channel), consumer-delivered `TruncationMarker` backpressure events, `Semaphore`-backed non-destructive `ResourceGovernor`, destruction of suspended child WebView preview handles (`SP-09`) rather than DOM `<iframe>` hiding, virtualized conversation lists, and E2E-separated ADE vs network transport telemetry

## Context
Skiff preserves initial performance targets (`Runtime Idle <= 50 MB`, `Desktop Idle <= 200 MB`, `Cold Startup <= 1.5 s`, `Warm Startup <= 500 ms`) unchanged until formal M0/M1 re-baselining. Empirical Release runs show the Rust runtime sits comfortably under `50 MB` (`6.93 MB` WS / `1.87 MB` Private, `+0.54 MB` runtime delta per 4 PTYs while shell children account separately for `27.62 MB` Private), whereas `SP-02` warm startup (`567–593 ms`) exceeds `500 ms` and unmitigated Chromium/Edge process trees consume `~835 MB` WS and fail to shed `+82.3 MB` preview memory upon DOM `<iframe>` removal (`+0.41 MB`).

## Proposed Decision
1. **Strict Process Tree Accounting**: Separate `Runtime`, `Desktop UI + WebView2 children`, `PTY/Agent Child Shells`, `Preview Browser`, and `Services` telemetry so child shells and browser renderers never obscure runtime regressions.
2. **Destroy Inactive Browser Preview Handles**: Clearing an `<iframe>` DOM node leaves renderer memory pinned (`917.8 -> 918.2 MB`). Inactive or suspended browser previews in M4/M8 must close/destroy child WebView handles (`SP-09` fallback window or child WebView teardown) rather than keeping hidden iframes mounted.
3. **Concurrent Priority Channels, Consumer Truncation Signals & Semaphore Admission**: Isolate Main Bot dispatch on a priority channel unaffected by `20,000`-event background floods, deliver explicit `TruncationMarker` frames over bounded queues, and enforce `ResourceGovernor` pressure via shared `Semaphore` admission permits (`4 -> 1 -> paused`) without silently terminating running worker tasks (`12/12` joined).
4. **Preserve Initial Targets**: Keep `50 MB` / `200 MB` / `1.5 s` / `500 ms` initial targets unchanged while investigating pre-warmed WebView2 mitigation in `M1` and executing `24h`/`72h` soaks in `M10`.

## Consequences & Limitations
- **Pros**: Empirically measured `< 0.2 ms` p99 in-process ADE handler dispatch (`0.018 ms` p50) cleanly separated from `3.18 ms` loopback TLS and `77.81 ms` 60ms-relay E2E RTT, zero `JoinSet` task leaks (`3820/3820` joined over 15s churn), and 22-row virtualized paint within double-rAF budgets (`~30.4 ms` including 2 compositor vsyncs).
- **Constraints**: Full `24h` mixed / `72h` soaks and thin-client WebView2 (non-CDP Edge) desktop private-bytes telemetry remain pending `M1`/`M10`; `msedge --headless=new` Working Set sums share pages across child processes.
