# SP-12: Performance Benchmark & Resource Governance (Windows Release Baseline)

- **Spike ID**: `SP-12`
- **Verdict**: **Validated with Constraints** (Runtime idle, PTY delta, scheduler priority reservation, bounded truncation, Remote RTT vs ADE separation, and 10k virtualized render verified in Release; `SP-02` warm startup misses `500 ms` target and full Edge/Chromium process trees exceed `200 MB` idle budget — **initial targets preserved UNCHANGED**)
- **Environment**: Microsoft Windows 11 Pro (`x86_64`), AMD Ryzen 5 5600G with Radeon Graphics, `47.3 GB` RAM, Rust `1.100.1` (`--release`), Microsoft Edge Chromium via Playwright `1.50+` (executed sequentially after Rust Release bench finished)

---

## 1. Initial Targets vs Observed Measurements (Targets Unchanged)

| Metric | Initial Approved Target | Observed Measurement (Release, Windows) | Process Accounting Scope | Status vs Target |
|---|---|---|---|---|
| Runtime Idle Memory | **`50 MB`** | **`6.852 MB`** Working Set / **`1.797 MB`** Private (`0.0%` CPU) | Standalone `sp06_test_host` daemon (`sp12-perf-bench` worker idle: `5.984 MB` WS / `1.656 MB` Private) | **Within Target** |
| Cold Startup (Shell) | **`1.5 s`** (`1500 ms`) | **`607.69 ms`** (`SP-02` same host) | Tauri v2 + WebView2 cold profile | **Within Target** (Cross-ref `SP-02`) |
| Warm Startup (Shell) | **`500 ms`** | **`567.00 – 593.45 ms`** (`SP-02` same host) | Tauri v2 + WebView2 reused profile | **Missed (`+67..93 ms`) — Target Unchanged** |
| Desktop / Browser Process Tree Idle | **`200 MB`** | **`820.266 MB`** Working Set across `15` Edge processes | Full `msedge.exe --headless=new` CDP browser + GPU + utility + renderer tree (NOT thin WebView2 measurement) | **Heavy Warning — Target Unchanged** |

---

## 2. Subsystem Benchmarks (Sequential Release Runs)

| Subsystem | Observed (`p50 / p95 / p99` or Delta) | Key Architectural Takeaway | Evidence |
|---|---|---|---|
| **Multi-PTY (`4` concurrent ConPTY)** | Setup `105.772 ms`; Runtime Private delta **`+0.297 MB`** (`1.656 -> 1.953 MB`), settled to `1.766 MB` post-close | Hosting PTY streams in Rust adds `< 0.3 MB` per 4 shells in runtime memory | `raw/sp12-benchmark.json` |
| **10,000-Message Virtualized Render** | **`22`** active DOM rows; scroll frame `p50=2.875ms`, `p95=6.926ms`, `p99=7.96ms`; stream append `p50=2.434ms`, `p99=5.169ms` | Windowed rendering stays comfortably under `16.6 ms` (60 FPS) budget | `raw/sp12-benchmark.json` |
| **Browser Lazy Loading & Inactive Pane** | Idle lazy closed: `820.266 MB` (`15` procs) -> Preview mounted: `922.348 MB` (`17` procs, **`+102.082 MB`**) -> DOM iframe cleared: `922.270 MB` (`-0.078 MB`) | Clearing an `<iframe>` DOM node does **not** immediately release renderer/GPU allocation; M4+ must destroy separate child WebView handles (`close()`) or isolate preview windows on suspend | `raw/sp12-benchmark.json` |
| **Bounded Queue, Scheduler & Governor** | `20,000` bg flood capped at `256` (`19,744` dropped with explicit truncation marker); Critical main-bot slot dispatched `100/100` (`p50=0.001ms`, `p99=0.002ms`); Governor `Normal(4)->Elevated(2)->High(1)->Critical(0)` | `0` OOM, `0` silent drops, **`0` agents silently killed** | `raw/sp12-benchmark.json` |
| **Remote RTT vs ADE Processing Separation** | ADE JSON/event dispatch: `p50=0.001ms`, `p99=0.009ms`; Loopback TCP connect: `0.288ms`; Injected `60ms` WAN RTT stays cleanly decoupled (`60.001ms`) | ADE processing adds sub-millisecond overhead; Tailscale WAN/relay latency is strictly transport-bound | `raw/sp12-benchmark.json` |
| **Short High-Churn Soak (`20s`, `254,600` events)** | Private Bytes `t0=1.766 MB -> mid=1.891 MB -> end=1.891 MB` (`+0.125 MB` plateau, `0` orphan tasks) | No monotonic leak over spike churn window (full `24h` mixed / `72h` runtime soak deferred to `M10`) | `raw/sp12-benchmark.json` |
| **Git `100k` Commits / `50` Repos (Same Host Ref)** | `50` repos scan: CLI `2524.47ms`, `git2` `153.64ms`, `gix` `260.08ms`; `100k` first 500 w/ commit-graph: CLI `55.50ms`, `gix` `5.08ms` | Hybrid native engine keeps multi-repo overview under `~300 ms` | Cross-ref `SP-10` & `SP-10-gix-probe` |

---

## 3. Comparable Baseline Scenario Matrix (`Herdr` / `Orca` / `SourceTree`)

*External tools were not executed in identical M0 harnesses; therefore no competitive win/loss claims are made below.*

| Scenario | Equivalent Workload Definition | Skiff Measured (`SP-12` / `SP-10`) | External Comparison Status |
|---|---|---|---|
| **Daemon + Multi-PTY Hosting (`4` shells)** | Idle runtime + 4 active shells RSS/Private Bytes separated from terminal UI (`Herdr` / `Orca` pattern) | Runtime `6.85 MB` WS / `+0.30 MB` Private per 4 PTYs | Scenario defined; head-to-head run deferred to `M10` |
| **50-Repo Status + 100k Commit History** | Cold/warm workspace dirty count across 50 repos + first 500 `--date-order` DAG commits (`SourceTree` / `Orca` pattern) | `gix` `260.08 ms` (50 repos), `5.08 ms` (100k w/ cg) | Scenario defined; SourceTree UI trace deferred to `M6`/`M10` |
| **Pre-warmed Tauri Shell vs Electron Desktop** | Clean launch -> usable main view + child WebView preview memory breakdown | Cold `607.69 ms`, Warm `567–593.45 ms`; Edge tree `820 MB` warning | WebView2 thin-shell vs full Electron comparison deferred to `M1`/`M10` |

- Evidence: [`raw/sp12-benchmark.json`](raw/sp12-benchmark.json), [`raw/sp12-bench.log`](raw/sp12-bench.log)
- Related ADR: [`ADR-012`](../../../docs/adr/ADR-012-performance-governance.md) (`Proposed`)
