# Independent Claude Code Verification — M0 Wave 1

You are **Claude Code**, acting as the **independent functional, security, E2E, and performance verifier** for Skiff.
You are running in an **isolated Git worktree** with write tools (`Edit`, `Write`, `NotebookEdit`) disabled. **Do NOT modify any tracked repository files.** Use `$env:TEMP` for any disposable test outputs.

## Mandatory Preconditions
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`** and confirm `git status --short` is clean before running checks.
2. Read the original specification directly in your worktree:
   - `SKIFF_FINAL_DESIGN/AGENTS.md`, `docs/01-product-ux.md`, `docs/02-architecture.md`, `docs/03-delivery.md`, `docs/04-acceptance.md`, `docs/05-open-decisions.md`, `SKIFF_FINAL_DESIGN/prompts/M0-CLAUDE.md`, `docs/decisions/DEC-001-m0-baseline.md`.
3. **Independently execute** the checks below inside your worktree (note `CARGO_TARGET_DIR` is pre-set in your environment to keep builds fast and worktree clean). Source `.\scripts\env-msvc.ps1` before Rust builds. Never copy or expose credentials.

## Required Independent Verification Tasks
1. **Wave 0 & Spec Integrity**:
   - Verify `git diff d23f7e8 HEAD -- SKIFF_FINAL_DESIGN` is empty.
   - Verify `rustc --version`, `cargo --version`, `node --version`, `pnpm --version`, and `.\scripts\env-msvc.ps1` linker availability.
2. **SP-01 Independent Execution (`spikes/m0/SP-01/`)**:
   - Run `cargo test --manifest-path .\spikes\m0\SP-01\Cargo.toml` (all 5 unit tests: PID reuse, dead PID, exclusive lock race, user-only DACL, 11k overflow monotonicity).
   - Run `cargo build --release --manifest-path .\spikes\m0\SP-01\Cargo.toml` and execute `.\spikes\m0\SP-01\run-sp01.ps1` (if you pass `-TargetDir "$env:CARGO_TARGET_DIR"` or rely on `$env:CARGO_TARGET_DIR`, verify it uses this worktree's binaries and cleans up only its own test PIDs). Wait: running `run-sp01.ps1` writes to `raw/` in the worktree — remember to check `git status` afterwards or pass disposable checks in `$env:TEMP`, OR inspect `git diff` after running and record whether `run-sp01.ps1` leaves worktree artifacts! Better yet: run `runtime.exe` & `client.exe` directly against a disposable `$env:TEMP\sp01-claude-lock.json` OR verify `run-sp01.ps1` behavior cleanly without polluting tracked files (`git checkout -- spikes/m0/SP-01/raw/` is NOT allowed since write tools/mutations aren't desired; instead run `runtime.exe`/`client.exe` from `$env:CARGO_TARGET_DIR\release\` against `$env:TEMP\sp01-claude.lock.json` AND inspect `run-sp01.ps1` source for portability!).
3. **SP-05 Independent Execution (`spikes/m0/SP-05/`)**:
   - Run `cargo test --manifest-path .\spikes\m0\SP-05\Cargo.toml` (5 tests: concurrent writers+readers, atomic rollback, dedup, `abort()` crash recovery, concurrent backup+real blob restore+100% prune+pagination).
   - Run `cargo run --release --manifest-path .\spikes\m0\SP-05\Cargo.toml -- --run-benchmarks "$env:TEMP\sp05-claude-raw"` and inspect the generated JSONs in `$env:TEMP\sp05-claude-raw`.
4. **SP-02 Desktop Shell (`spikes/m0/SP-02/`)**:
   - Build frontend (`pnpm --dir .\spikes\m0\SP-02 install --offline` if needed + `pnpm --dir .\spikes\m0\SP-02 build`, or if `node_modules` is absent/offline-unavailable record exact status honestly and run `cargo check --manifest-path .\spikes\m0\SP-02\src-tauri\Cargo.toml --features custom-protocol`). If `pnpm build` + `cargo build --release --features custom-protocol` succeeds, run 1 cold + 2 warm `--sp02-probe` runs outputting to `$env:TEMP\sp02-claude-raw` using `WEBVIEW2_USER_DATA_FOLDER="$env:TEMP\sp02-claude-wv2"`.
   - Verify `spikes/m0/SP-02/raw/startup-timings.csv` & `platform-capabilities.json` honesty (`native_accelerator_suppression_verified: false`, warm start > 500ms hypothesis).
   - Mark **macOS** explicitly **`Blocked`** with user reproduction steps.
5. **SP-03 CLI Capability & Hygiene Audit (`spikes/m0/SP-03/`)**:
   - Run `node .\spikes\m0\SP-03\test-classifier.mjs` to independently verify fail-closed classifier reproducibility (`agy.sandbox == error`, `pty == unknown`, etc.).
   - Independently check `claude --version`, `claude auth status`, `codex --version`, `codex login status`, and run 1 non-destructive headless probe (`claude -p "Reply OK" --tools "" --no-session-persistence` and `codex exec --ephemeral -s read-only "Reply OK"`) in `$env:TEMP`, redacting any user info.
   - Scan `spikes/` and `docs/` for leaked emails, secrets, tokens, or personal usernames (`C:\Users\<real_name>`).

## Required Output Format
Remember: `Failed`, `Blocked`, `Not Run`, `Unsupported`, and `Inconclusive` are **NOT passes**.
1. **Verification Header**: `git rev-parse HEAD`, worktree path, OS/toolchain versions.
2. **Independent Execution Matrix**: `Wave 0`, `SP-01`, `SP-02 (Windows)`, `SP-02 (macOS)`, `SP-03`, `SP-05` with exact commands, expected, observed, and status (`Passed` | `Passed with Constraints` | `Failed` | `Blocked` | `Not Run` | `Unsupported` | `Inconclusive`).
3. **Cross-Check & Security/Hygiene Audit**: `SKIFF_FINAL_DESIGN/` integrity, PII/secret scan, classifier parity, honest reporting check.
4. **Structured Findings** (if any): `ID (CLD-xxx)`, `source: claude`, `SHA: {{CANDIDATE_SHA}}`, `severity`, `category`, `requirement`, `location`, `expected`, `observed`, `evidence`, `status: Open`, `kind`.
5. **User Reproduction Steps for Blocked Devices (macOS)**.
6. **Independent Gate Verdict**: `PASS_WITH_CONSTRAINTS` | `FAIL_BLOCKING_FOUND` | `INCONCLUSIVE`.
