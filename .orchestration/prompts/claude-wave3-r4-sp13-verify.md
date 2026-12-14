# Independent Claude Code Focused Re-Verification — M0 Wave 3 Round 4 (`SP-13` / `CDX-W3R3-001`)

You are **Claude Code**, acting as the **independent functional, recovery, and security verifier** for Skiff.
You are running in an **isolated Git worktree** with write tools (`Edit`, `Write`, `NotebookEdit`) disabled. **Do NOT modify any tracked repository files.**

## Mandatory Preconditions & Hygiene
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**, `git status --short` and `--ignored` are clean, and `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
2. Verify `git diff f9d06f8c1f50bee1f4830b4b714e263e46a0d945..HEAD --stat` touches ONLY `spikes/m0/SP-13/`, `docs/adr/ADR-013-recovery-resilience.md`, and `THIRD_PARTY_NOTICES.md`. Do NOT re-run `SP-06`, `SP-07`, `SP-12`, `SP-08-security-probe`, or `SP-10-gix-probe`.
3. Source `.\scripts\env-msvc.ps1` before running Rust commands (`CARGO_TARGET_DIR` is external).
4. Never print literal OS usernames, workstation paths, personal emails, secrets, or MCP/skills lists.

## Focused Verification Tasks (`SP-13` Release Execution + Code Audit)

1. **Independent Build & Test Execution**:
   - Build `sp13_worker`: `cargo build --release --bin sp13_worker --manifest-path .\spikes\m0\SP-13\Cargo.toml` (`0` warnings required).
   - Run suite: `cargo test --release --manifest-path .\spikes\m0\SP-13\Cargo.toml -- --nocapture` (`3/3` pass, `0` warnings).
   - Confirm no leftover `skiff-sp13-*` temporary folders remain under `$env:TEMP` after completion.

2. **Mandatory Recovery Contract & `CDX-W3R3-001` Audit**:
   - Verify `SP-13/src/lib.rs` acquires unified `runtime.lock` (`acquire_or_recover_lock`) before restore, never pre-deletes `<target>-wal`/`-shm`, runs verified `PRAGMA wal_checkpoint(TRUNCATE)` checking `(busy, log_frames, checkpointed_frames)` (`CheckpointBusy` abort), verifies staging `PRAGMA integrity_check` + optional artifacts before touching target, and restores existing targets via SQLite Online Backup API (`Backup::step`) with post-success-only staging cleanup.
   - Verify `#[cfg(not(windows))]` code uses `std::process::id()` and `libc::flock` cleanly (`CLD-W3R3-002` resolved), while POSIX/macOS execution remains explicitly `Blocked` until Wave 4.
   - Verify `recovery_tests.rs` proves uncheckpointed WAL retention (via killed `--commit-wal-and-crash` worker), active writer conflict, checkpoint busy, artifact tamper pre-abort, read-only & `FailAfterFirstStep` preservation, `--crash-mid-restore` hard kill recovery (hot `-journal` confirmed on disk), and post-retry staging cleanup via SQL `SELECT` and `PRAGMA integrity_check`.

3. **Docs & License Governance**:
   - Verify `SP-13/report.md` and `docs/adr/ADR-013-recovery-resilience.md` remain **`Proposed`** and clearly distinguish crash/rollback-journal recovery from hardware power-loss durability.
   - Verify `THIRD_PARTY_NOTICES.md` documents `gix` (`MIT OR Apache-2.0`) and `uluru` (`MPL-2.0`) alongside `git2`/`libgit2`, with `0` M1 directories (`apps/`/`crates/`/`packages/`) and `0` PII/secrets.

## Output Format
1. Verification Header (`HEAD == {{CANDIDATE_SHA}}`, clean worktree).
2. `SP-13` R4 Execution Matrix (`3/3` test outcomes, compiler warnings, temp cleanup).
3. Contract & `CDX-W3R3-001` Audit Findings (`CLD-W3R4-xxx`, `BLOCKING` or `NON-BLOCKING`).
4. Independent Gate Verdict for `SP-13` R4: `PASS_WITH_CONSTRAINTS` | `FAIL_BLOCKING_FOUND` | `INCONCLUSIVE`.
