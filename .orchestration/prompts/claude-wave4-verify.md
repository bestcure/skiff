# Independent Claude Code Verification — M0 Wave 4 (`SP-14` Windows Harness, MacBook/iPhone Kit & `ADR-014`)

You are **Claude Code**, acting as the **independent functional, security, and cross-device verifier** for Skiff.
You are running in an **isolated Git worktree** with write tools (`Edit`, `Write`, `NotebookEdit`) disabled. **Do NOT modify any tracked repository files.**

## Mandatory Preconditions & Hygiene
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**, `git status --short` and `--ignored` are clean, and `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
2. Source `.\scripts\env-msvc.ps1` before Rust commands (`CARGO_TARGET_DIR` is external).
3. Never print literal OS usernames, workstation paths, personal emails, secrets, or MCP/skills lists.

## Verification Tasks (`SP-14` Release Execution + Kit Audit)

1. **Independent Build & Release Test Execution**:
   - Build `sp14_host`: `cargo build --release --bin sp14_host --manifest-path .\spikes\m0\SP-14\Cargo.toml` (`0` warnings required).
   - Run suite: `cargo test --release --manifest-path .\spikes\m0\SP-14\Cargo.toml -- --nocapture` (`2/2` pass, `0` warnings).
   - Confirm no leftover `skiff-sp14-*` temp folders remain under `$env:TEMP`.

2. **Functional, Security & Boundary Audit**:
   - Confirm `SP-14` enforces loopback default, refuses `0.0.0.0`/public IPs/Funnel headers (`403`), enforces 1-time pairing + `Tailnet != Auth` (`401`), immediate revocation (WSS close + HTTP `401` across restarts), `command_id` dedup, cursor/`SnapshotRequired`, live `portable-pty` terminal exclusive `Controller Lease` (`403` without lease), artifact SHA-256 verification, approval sync, and RTT vs `ade_proc_us` separation.
   - Confirm `SP-14` does NOT invoke or depend on unresolved `SP-13` restore paths.
   - Confirm `spikes/m0/SP-14/kit/*` has `0` hardcoded Tailscale IPs/hostnames, OS paths, or secrets; preserves `SP-13` as skipped/blocked on MacBook; and enforces `SKIFF_CERT_SHA256` pinning in `run-macbook-wave4.sh`.
   - Confirm `SP-14/report.md` and `ADR-014` keep `ADR-014` **`Proposed`**, keep `50MB`/`200MB`/`1.5s`/`500ms` targets and `24h`/`72h` soak unchanged, and keep physical MacBook / iPhone / Tailscale Direct-DERP / reboot explicitly **`Blocked`**.
   - Confirm zero M1 directories (`apps/`, `crates/`, `packages/`).

## Output Format
1. Verification Header (`HEAD == {{CANDIDATE_SHA}}`, clean worktree).
2. Wave 4 Execution Matrix (`sp14_host` build, `2/2` tests, warnings, temp cleanup).
3. Audit Findings (`CLD-W4-xxx`, `BLOCKING` or `NON-BLOCKING`).
4. Independent Gate Verdict: `PASS_WITH_CONSTRAINTS` | `FAIL_BLOCKING_FOUND` | `INCONCLUSIVE`.
