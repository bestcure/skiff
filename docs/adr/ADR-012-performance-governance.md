# ADR-012: Idle-First Process Accounting, Bounded Queues & Resource Governance (`Proposed`)

- **Status**: Proposed (Pending M0 Wave 3 Codex Review, Claude Code Independent Verification, and Final M0 ADR Approval)
- **Milestone**: M0 (`SP-12`, Branch `spike/m0-wave3`)
- **Candidate Mechanisms**: Tokio separate priority lanes (`Critical` main-bot reservation vs bounded `Background` pool), explicit truncation-marked ring queues, multi-level `ResourceGovernor` (`Normal` / `Elevated` / `High` / `Critical`), lazy native WebView preview destruction (`SP-09`) rather than DOM `<iframe>` hiding, virtualized conversation lists, and separated ADE-vs-Remote telemetry

## Context
Skiff keeps initial performance hypotheses (`Runtime Idle <= 50 MB`, `Desktop Idle <= 200 MB`, `Cold Startup <= 1.5 s`, `Warm Startup <= 500 ms`) fixed unless explicitly re-baselined by user approval. Wave 1/Wave 3 measurements show the Rust runtime itself sits well below `50 MB` (`6.85 MB` WS / `1.80 MB` Private, `+0.30 MB` per 4 PTYs), whereas Tauri/WebView2 warm startup (`567–593 ms`) misses `500 ms` and browser/WebView preview trees add `>100 MB` when active without immediate release upon DOM unmount.

## Proposed Decision
1. **Strict Process Tree Accounting**: Track `Runtime`, `Desktop UI + WebView2 children`, `Agent CLIs`, `Preview Browser`, and `Services` separately so WebView/Chromium child processes cannot hide memory regressions.
2. **Destroy Inactive Browser Preview Handles**: Clearing a DOM `<iframe>` did not immediately drop Edge memory (`-0.078 MB` delta after `+102.08 MB` growth). Inactive or suspended browser previews in M4/M8 must close/destroy child WebView handles (`SP-09` fallback window or WebView destroy) rather than leaving renderer processes alive hidden.
3. **Priority-Reserved Bounded Queues & Non-Destructive Governor**: Reserve a dedicated scheduling slot for interactive Main Bot responses under background floods, require explicit truncation markers when bounded queues overflow, and throttle background worker concurrency (`4 -> 2 -> 1 -> 0`) under `ResourceGovernor` pressure without ever silently killing active agents.
4. **Preserve Initial Targets**: Keep `50 MB` / `200 MB` / `1.5 s` / `500 ms` initial targets unchanged while investigating pre-warmed WebView2 mitigation in `M1` and executing `24h`/`72h` soaks in `M10`.

## Consequences & Limitations
- **Pros**: Proven `< 10 ms` 10k-row virtualized scroll/render (`p99 = 7.96 ms`), `< 2 MB` runtime churn plateau over `254k` events, explicit separation between Tailscale RTT and `< 0.01 ms` ADE dispatch.
- **Constraints**: Full `24h` mixed / `72h` soak tests and bare-host `WebView2` private-bytes tracking inside Tauri v2 desktop binary remain pending `M1`/`M10`; `msedge --headless=new` (`820 MB` 15-process tree) reflects full browser engine overhead rather than minimal WebView2 shell footprint.
