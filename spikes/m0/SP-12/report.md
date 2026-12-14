# SP-12: Performance Benchmark & Resource Governance (Windows Release Baseline)

- **Spike ID**: `SP-12`
- **Verdict**: **Validated with Constraints** (Runtime idle, Multi-PTY separated child vs runtime memory, concurrent scheduler/governor admission, E2E TLS vs per-connection 60ms relay vs in-process ADE separation, `JoinSet` churn soak, and visible-row double-rAF paint proxy verified in Release; `SP-02` warm startup misses `500 ms` target and full Edge/Chromium process trees exceed `200 MB` idle budget — **initial targets preserved UNCHANGED**)
- **Environment**: Microsoft Windows 11 Pro (`x86_64`), AMD Ryzen 5 5600G with Radeon Graphics, `47.3 GB` RAM, Rust `1.100.1` (`--release`), Microsoft Edge Chromium via Playwright `1.50+` (executed sequentially after Rust Release bench finished)

---

## 1. Initial Targets vs Observed Measurements (Targets Unchanged)

| Metric | Initial Approved Target | Observed Measurement (Release, Windows) | Process Accounting Scope | Status vs Target |
|---|---|---|---|---|
| Runtime Idle Memory | **`50 MB`** | **`6.957 MB`** Working Set / **`1.910 MB`** Private (`0.0%` CPU) | In-process `RunningHttpsServer` (`SP-06`) host idle sample | **Within Target** |
| Cold Startup (Shell) | **`1.5 s`** (`1500 ms`) | **`607.69 ms`** (`SP-02` same host) | Tauri v2 + WebView2 cold profile (cross-ref `spike/m0-wave1:SP-02`) | **Within Target** (Cross-ref) |
| Warm Startup (Shell) | **`500 ms`** | **`567.00 – 593.45 ms`** (`SP-02` same host) | Tauri v2 + WebView2 reused profile (cross-ref `spike/m0-wave1:SP-02`) | **Missed (`+67..93 ms`) — Target Unchanged** |
| Desktop / Browser Process Tree Idle | **`200 MB`** | **`827.57 MB`** Working Set across `15` Edge processes | Full `msedge.exe --headless=new` CDP tree (summed tree Working Set overlaps shared pages; NOT thin WebView2 shell measurement) | **Heavy Warning — Target Unchanged** |

---

## 2. Subsystem Benchmarks (Sequential Release Runs)

| Subsystem | Observed (`p50 / p95 / p99` or Delta) | Key Architectural Takeaway | Evidence |
|---|---|---|---|
| **Multi-PTY (`4` concurrent ConPTY)** | Setup `97.992 ms`; Runtime Private delta **`+0.156 MB`** (`2.543 -> 2.699 MB`); **4 verified live child shells** totaled **`30.288 MB` WS / `29.668 MB` Private** | Hosting PTY streams in Rust adds minimal host overhead while external shell children consume ~`29.7 MB` Private separately | `raw/sp12-benchmark.json` |
| **10,000-Message Virtualized Render (Double-rAF Frame Paint Proxy)** | `22`-row capped DOM window; scroll double-rAF `p50=31.2ms`, `p99=31.9ms`; visible bottom-row stream append (`stream-token-29` asserted rendered) double-rAF `p50=30.7ms`, `p99=31.5ms` | Double-rAF serves as a frame-based paint proxy (`~16–33 ms` across 2 vsync ticks on 60Hz compositor) rather than hardware compositor timing, keeping DOM fixed at `22` rows | `raw/sp12-benchmark.json` |
| **Browser Lazy Loading & Inactive Pane** | Idle lazy closed: `827.57 MB` (`15` procs) -> Preview mounted: `914.484 MB` (`17` procs, **`+86.914 MB`**) -> DOM iframe removed: `914.758 MB` (`+0.274 MB`) | Removing an `<iframe>` DOM node does **not** trigger immediate renderer memory release; M4+ must close/destroy child WebView handles (`SP-09`) on suspend | `raw/sp12-benchmark.json` |
| **Concurrent Bounded Queue, Critical Lane & Semaphore Governor** | Concurrent `20,000`-event flood: `2,005` delivered, `17,995` explicitly dropped & **consumer received `TruncationMarker(17995)`**; competing Critical lane `100/100` (`p99=0.001ms`); `Semaphore` Governor empirically throttled peak workers `4 -> 1` and paused admission (`12/12` tasks joined, `0` killed) | Concurrent load isolation, consumer-visible truncation signals, and non-destructive admission throttling proven | `raw/sp12-benchmark.json` |
| **Remote Delay vs ADE Processing Separation (E2E Measured)** | Direct in-process Axum ADE handler: `p50=0.018ms`, `p99=0.113ms`; Loopback HTTPS E2E: `p50=2.158ms`, `p99=3.874ms`; Per-connection `60ms` injected TCP forwarding proxy HTTPS E2E: **`p50=77.342ms`**, `p99=79.512ms` | Separates sub-millisecond ADE handler cost from per-connection `60ms` proxy connect delay + TLS setup *(real WAN multi-RTT links add additional round-trip delay across TLS/HTTP frames)* | `raw/sp12-benchmark.json` |
| **Short High-Churn Soak (`10s`, `1,276,000` events, `2,552` `JoinSet` tasks)** | Private Bytes `t0=2.512 MB -> mid=2.512 MB -> end=2.469 MB` (`-0.043 MB`, `2552/2552` joined, `orphan_tasks_remaining=0`) | Bounded task lifecycle and flat RSS plateau over short churn soak (`24h` mixed / `72h` runtime soaks deferred to `M10`) | `raw/sp12-benchmark.json` |
| **Git `100k` Commits / `50` Repos (Same Host Ref)** | `50` repos scan: CLI `2856.02ms`, `gix` `346.76ms` (up to `~602ms` under host contention); `100k` first 500 w/ commit-graph: CLI `57.21ms`, `gix` `9.49ms` | Hybrid native engine accelerates 50-repo scanning (~8x vs CLI) and graph-cached history (~6x vs CLI) | Cross-ref `SP-10-gix-probe` |

---

## 3. Comparable Baseline Scenario Matrix (`Herdr` / `Orca` / `SourceTree`)

*External tools were not executed in identical M0 harnesses; therefore no competitive win/loss claims are made below.*

| Scenario | Equivalent Workload Definition | Skiff Measured (`SP-12` / `SP-10-gix-probe`) | External Comparison Status |
|---|---|---|---|
| **Daemon + Multi-PTY Hosting (`4` shells)** | Idle runtime + 4 active shells RSS/Private Bytes separated from child shell & UI (`Herdr` / `Orca` pattern) | Runtime `6.96 MB` WS (`+0.16 MB` delta); 4 child shells `30.29 MB` WS (`29.67 MB` Private) | Scenario defined; head-to-head run deferred to `M10` |
| **50-Repo Status + 100k Commit History** | Workspace dirty scan across 50 repos + first 500 `--date-order` DAG commits (`SourceTree` / `Orca` pattern) | `gix` `346.76 ms` quiet / `~602 ms` loaded (50 repos), `9.49 ms` (100k w/ commit-graph) | Scenario defined; SourceTree UI trace deferred to `M6`/`M10` |
| **Desktop Shell Startup vs Child WebView Memory** | Clean launch -> usable main view + child WebView preview memory breakdown | Cold `607.69 ms`, Warm `567–593.45 ms` (`SP-02`); Edge CDP tree `827.6 MB` warning | WebView2 thin-shell vs Electron comparison deferred to `M1`/`M10` |

- Evidence: [`raw/sp12-benchmark.json`](raw/sp12-benchmark.json), [`raw/sp12-bench.log`](raw/sp12-bench.log)
- Related ADR: [`ADR-012`](../../../docs/adr/ADR-012-performance-governance.md) (`Proposed`)
