# SP-12: Performance Benchmark & Resource Governance (Windows Release Baseline)

- **Spike ID**: `SP-12`
- **Verdict**: **Validated with Constraints** (Runtime idle, Multi-PTY separated child vs runtime memory, concurrent scheduler/governor admission, E2E TLS vs 60ms relay vs in-process ADE separation, `JoinSet` churn soak, and double-rAF virtualized paint verified in Release; `SP-02` warm startup misses `500 ms` target and full Edge/Chromium process trees exceed `200 MB` idle budget — **initial targets preserved UNCHANGED**)
- **Environment**: Microsoft Windows 11 Pro (`x86_64`), AMD Ryzen 5 5600G with Radeon Graphics, `47.3 GB` RAM, Rust `1.100.1` (`--release`), Microsoft Edge Chromium via Playwright `1.50+` (executed sequentially after Rust Release bench finished)

---

## 1. Initial Targets vs Observed Measurements (Targets Unchanged)

| Metric | Initial Approved Target | Observed Measurement (Release, Windows) | Process Accounting Scope | Status vs Target |
|---|---|---|---|---|
| Runtime Idle Memory | **`50 MB`** | **`6.926 MB`** Working Set / **`1.871 MB`** Private (`0.0%` CPU) | In-process `RunningHttpsServer` (`SP-06`) host idle sample | **Within Target** |
| Cold Startup (Shell) | **`1.5 s`** (`1500 ms`) | **`607.69 ms`** (`SP-02` same host) | Tauri v2 + WebView2 cold profile (cross-ref `spike/m0-wave1:SP-02`) | **Within Target** (Cross-ref) |
| Warm Startup (Shell) | **`500 ms`** | **`567.00 – 593.45 ms`** (`SP-02` same host) | Tauri v2 + WebView2 reused profile (cross-ref `spike/m0-wave1:SP-02`) | **Missed (`+67..93 ms`) — Target Unchanged** |
| Desktop / Browser Process Tree Idle | **`200 MB`** | **`835.461 MB`** Working Set across `15` Edge processes | Full `msedge.exe --headless=new` CDP tree (summed tree Working Set overlaps shared pages; NOT thin WebView2 shell measurement) | **Heavy Warning — Target Unchanged** |

---

## 2. Subsystem Benchmarks (Sequential Release Runs)

| Subsystem | Observed (`p50 / p95 / p99` or Delta) | Key Architectural Takeaway | Evidence |
|---|---|---|---|
| **Multi-PTY (`4` concurrent ConPTY)** | Setup `132.219 ms`; Runtime Private delta **`+0.543 MB`** (`2.477 -> 3.020 MB`); **4 verified live child shells** totaled **`30.168 MB` WS / `27.617 MB` Private** | Hosting PTY streams in Rust adds `< 0.6 MB` in runtime memory while external shell children consume ~`27.6 MB` Private separately | `raw/sp12-benchmark.json` |
| **10,000-Message Virtualized Render (Double-rAF Paint)** | `22`-row capped DOM window; scroll double-rAF `p50=30.4ms`, `p99=31.1ms`; stream delta double-rAF `p50=30.4ms`, `p99=31.2ms` | Double-rAF measures full 2-vsync paint completion (`~16–33 ms` on 60Hz compositor) while keeping DOM flat at `22` nodes | `raw/sp12-benchmark.json` |
| **Browser Lazy Loading & Inactive Pane** | Idle lazy closed: `835.461 MB` (`15` procs) -> Preview mounted: `917.766 MB` (`17` procs, **`+82.305 MB`**) -> DOM iframe removed: `918.176 MB` (`+0.41 MB`) | Removing an `<iframe>` DOM node does **not** trigger immediate renderer memory release; M4+ must close/destroy child WebView handles (`SP-09`) on suspend | `raw/sp12-benchmark.json` |
| **Concurrent Bounded Queue, Critical Lane & Semaphore Governor** | Concurrent `20,000`-event flood: `1,440` delivered, `18,560` explicitly dropped & **consumer received `TruncationMarker(18560)`**; competing Critical lane `100/100` (`p99=0.002ms`); `Semaphore` Governor empirically throttled peak workers `4 -> 1` and paused admission (`12/12` tasks joined, `0` killed) | Concurrent load isolation, consumer-visible truncation signals, and non-destructive admission throttling proven | `raw/sp12-benchmark.json` |
| **Remote RTT vs ADE Processing Separation (E2E Measured)** | Direct in-process Axum ADE handler: `p50=0.018ms`, `p99=0.121ms`; Loopback HTTPS E2E: `p50=3.177ms`, `p99=14.767ms`; Real 60ms TCP forwarding relay HTTPS E2E: **`p50=77.812ms`**, `p99=93.055ms` | Empirically separates sub-millisecond ADE handler cost from TLS handshake & WAN relay transport delay | `raw/sp12-benchmark.json` |
| **Short High-Churn Soak (`15s`, `1,910,000` events, `3,820` `JoinSet` tasks)** | Private Bytes `t0=2.832 MB -> mid=2.785 MB -> end=2.785 MB` (`-0.047 MB`, `3820/3820` joined, `orphan_tasks_remaining=0`) | Bounded task lifecycle and flat RSS plateau over short churn soak (`24h` mixed / `72h` runtime soaks deferred to `M10`) | `raw/sp12-benchmark.json` |
| **Git `100k` Commits / `50` Repos (Same Host Ref)** | `50` repos scan: CLI `2856.02ms`, `gix` `346.76ms`; `100k` first 500 w/ commit-graph: CLI `57.21ms`, `gix` `9.49ms` | Hybrid native engine keeps multi-repo status & graph-cached history sub-350ms | Cross-ref `SP-10-gix-probe` |

---

## 3. Comparable Baseline Scenario Matrix (`Herdr` / `Orca` / `SourceTree`)

*External tools were not executed in identical M0 harnesses; therefore no competitive win/loss claims are made below.*

| Scenario | Equivalent Workload Definition | Skiff Measured (`SP-12` / `SP-10-gix-probe`) | External Comparison Status |
|---|---|---|---|
| **Daemon + Multi-PTY Hosting (`4` shells)** | Idle runtime + 4 active shells RSS/Private Bytes separated from child shell & UI (`Herdr` / `Orca` pattern) | Runtime `6.93 MB` WS (`+0.54 MB` delta); 4 child shells `30.17 MB` WS (`27.62 MB` Private) | Scenario defined; head-to-head run deferred to `M10` |
| **50-Repo Status + 100k Commit History** | Workspace dirty scan across 50 repos + first 500 `--date-order` DAG commits (`SourceTree` / `Orca` pattern) | `gix` `346.76 ms` (50 repos), `9.49 ms` (100k w/ commit-graph) | Scenario defined; SourceTree UI trace deferred to `M6`/`M10` |
| **Desktop Shell Startup vs Child WebView Memory** | Clean launch -> usable main view + child WebView preview memory breakdown | Cold `607.69 ms`, Warm `567–593.45 ms` (`SP-02`); Edge CDP tree `835 MB` warning | WebView2 thin-shell vs Electron comparison deferred to `M1`/`M10` |

- Evidence: [`raw/sp12-benchmark.json`](raw/sp12-benchmark.json), [`raw/sp12-bench.log`](raw/sp12-bench.log)
- Related ADR: [`ADR-012`](../../../docs/adr/ADR-012-performance-governance.md) (`Proposed`)
