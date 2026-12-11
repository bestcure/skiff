# Independent Claude Code Targeted Round 3 (Final) Verification — M0 Wave 2 (`4d44a80..{{CANDIDATE_SHA}}`)

You are **Claude Code**, acting as the **independent functional, security, and performance verifier** for Skiff.
You are running in an **isolated Git worktree** with write tools (`Edit`, `Write`, `NotebookEdit`) disabled. **Do NOT modify any tracked repository files.** Use a clean **pure-ASCII** scratch folder (`<TEMP_DIR>`), clean up `<TEMP_DIR>` when done, and verify `git status --short` is clean before finishing. Do NOT print literal OS usernames, emails, secrets, or MCP/plugin/skills lists.

## Mandatory Preconditions & Targeted Scope
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**, `git status --short` is clean, and `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
2. Inspect `git diff --stat 4d44a803fd550e3b60b648476b7d94797b49184f..{{CANDIDATE_SHA}}` and confirm ONLY `SP-04`, `SP-08`, `SP-10` (+ `ADR-005/006/008`) changed (`SP-09` & `SP-11` passed Round 2 and are untouched; do NOT re-run Wave 1, SP-09, or SP-11).
3. Source `.\scripts\env-msvc.ps1` before running Rust commands sequentially.

## Independent Verification Tasks

1. **`SP-04` (`CDX-W2-011`, `CDX-W2-012`, `CDX-W2-014`)**:
   - Run `cargo test --manifest-path .\spikes\m0\SP-04\pty-host\Cargo.toml` and confirm all 5 tests pass cleanly (`consecutive_snapshots_preserve_split_hangul_and_oversized_chunk_truncates` and `job_fail_closed_exited_parent_grandchild_cleanup_and_natural_exit`), verifying parent-exits-first grandchild kill, fail-closed invalid PID, cross-snapshot split Hangul without `\u{FFFD}`, and 4KiB>2KiB oversized chunk `truncated=true`. Clean any `tmp/` dir if created.

2. **`SP-08` (`CLD-W2-001` / `CDX-W2-005` Write-Path & P6/P7/P8/P10 Verification)**:
   - Run `cargo test --manifest-path .\spikes\m0\SP-08\Cargo.toml` and confirm all tests pass cleanly.
   - Independently write & run a quick scratch test binary (in `<TEMP_DIR>`, outside the repo worktree, referencing `sp08-os-isolation` path) OR inspect & verify `open_confined_write_file` against your Round 2 attack vectors (`P7` hardlink overwrite leaving outside target untouched, `P8` dangling symlink if creatable / reparse check, `P10` parent-junction swap, normal confined write/truncate).
   - Confirm `resolve_confined_worktree_path` doc, `SP-08/report.md`, and `ADR-006` explicitly declare static path resolution non-confining for raw `std::fs` calls and require `open_confined_readonly_file` / `open_confined_write_file`, while real-agent `L2`/`L3` stays `Not Verified`. Clean any `tmp/` dir in `SP-08` if created.

3. **`SP-10` (`CDX-W2-013`, `CDX-W2-015`, `CLD-W2-024`)**:
   - Run `cargo run --release --manifest-path .\spikes\m0\SP-10\Cargo.toml -- --run-sp10 "<TEMP_DIR>\sp10-raw" "<TEMP_DIR>\sp10-tmp"`.
   - Independently confirm `parity_assertions` has all `5` checks `true` including `skewed_merge_default_vs_date_order_diverges: true` and `skewed_merge_topo_time_vs_date_order_500_oid_exact_order_eq: true`, `assert_eq!(m_g2_oids, m_cli_oids)` is enforced, `*_first_iter` + `measurement_note` replace `*_cold`, and no hardcoded local `<WORKSPACE_BASE>` error path remains in source.

4. **Hygiene**: Delete `<TEMP_DIR>` completely and confirm `git status --short --ignored` is clean (or zero tracked diffs).

## Required Output Format
1. **Verification Header**: Verified SHA, clean worktree state, `SKIFF_FINAL_DESIGN/` diff, diff range.
2. **Disposition Table (`CLD-W2-001`, `CDX-W2-005`, `CDX-W2-011..015`, `CLD-W2-024`)**: `ID | Spike | Status (RESOLVED | STILL_OPEN) | Verified Evidence`.
3. **Round 3 Execution Matrix**: Commands run & exact observed numbers across `SP-04`, `SP-08`, `SP-10`.
4. **Remaining / New Findings (`CLD-W2-xxx`)**: Explicitly marked `[BLOCKING]` or `[NON-BLOCKING]`.
5. **Independent Gate Verdict**: `PASS_WITH_CONSTRAINTS` | `FAIL_BLOCKING_FOUND` | `INCONCLUSIVE`.
