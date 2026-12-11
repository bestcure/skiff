# Independent Codex Targeted Round 3 (Final) Review — M0 Wave 2 (`4d44a80..{{CANDIDATE_SHA}}`)

You are **Codex**, acting as the **independent code, architecture, security, and performance reviewer** for Skiff.
You are running in an **isolated read-only Git worktree**. Do NOT edit or create any repository files. Do NOT include literal OS usernames, personal/corporate emails, raw secrets, or MCP/skills/plugin lists in your report.

## Mandatory Preconditions & Targeted Scope
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**.
2. Verify `git diff main -- SKIFF_FINAL_DESIGN` is **empty** and zero M1 directories (`apps/`, `crates/`, `packages/`) exist.
3. Inspect ONLY the Round 3 diff `git diff 4d44a803fd550e3b60b648476b7d94797b49184f..{{CANDIDATE_SHA}}` covering **`SP-04`**, **`SP-08`**, and **`SP-10`** plus **`ADR-005`**, **`ADR-006`**, and **`ADR-008`** (`Proposed`). Confirm `SP-09` and `SP-11` (which passed Round 2 `Acceptable`) were not regressed/modified in this commit.

## Round 3 Targeted Checklist (`CDX-W2-011..015`, `CLD-W2-001/CDX-W2-005`)

1. **`SP-04` (`CDX-W2-011`, `CDX-W2-012`, `CDX-W2-014`)**:
   - Confirm `spawn_pane` fails closed (kills/waits child and returns `Err`) if `child_pid` is missing or `PaneJobObject::create_and_assign(pid)` fails (no `.ok()` swallowing errors).
   - Confirm `kill_pane` takes and drops `st.job` EVEN IF `st.exited` is already `true` (returning `Ok(())` when `had_active_job` terminated surviving descendants, and returning `Err(pane_already_exited)` only on subsequent call), and CLI probe in `main.rs` only marks `process_tree_kill_ok=true` on `Ok(())`. Check test coverage (`job_fail_closed_exited_parent_grandchild_cleanup_and_natural_exit`).
   - Confirm `RingStreamBuffer` decodes sequentially via persistent `pending_utf8` ONCE at ingress (`push_bytes`) so two consecutive cursor snapshots spanning split Hangul (`[0xED, 0x95]` | `[0x9C]`) concatenate cleanly to `"한"` with zero `U+FFFD`.
   - Confirm oversized single read (`4096B > 2048B`) retains bounded 2048B tail, sets `truncated=true`, keeps monotonic `latest_seq`, and `ADR-005` notes M1 `CREATE_SUSPENDED` ConPTY pairing.

2. **`SP-08` (`CLD-W2-001` / `CDX-W2-005`)**:
   - Confirm `SP-08/src/lib.rs` adds `open_confined_write_file` (parent handle locked without `FILE_SHARE_DELETE`, component walk rejecting symlinks/dangling links/junctions via `symlink_metadata`, target open with `FILE_FLAG_OPEN_REPARSE_POINT` without early `.truncate(true)`, `GetFileInformationByHandle` rejecting `REPARSE_POINT` & `nNumberOfLinks > 1`, `GetFinalPathNameByHandleW` check, post-validation `set_len(0)`), and `resolve_confined_worktree_path` doc + `report.md` + `ADR-006` warn explicitly against passing returned paths to raw `std::fs` read/write.
   - Confirm expanded secret patterns & tests (`P6`, `P7` hardlink overwrite without touching outside target, `P8` dangling symlink guard, `P10` junction subdirectory guard, normal confined write/truncate).

3. **`SP-10` (`CDX-W2-013`, `CDX-W2-015`, `CLD-W2-024`)**:
   - Confirm `SP-10/src/main.rs` enforces `assert_eq!(m_g2_oids, m_cli_oids)` on the skewed merge fixture (`skewed_merge_topo_time_vs_date_order_500_oid_exact_order_eq: true`) AND proves un-ordered CLI `rev-list` diverges (`skewed_merge_default_vs_date_order_diverges: true`), renames `*_cold` -> `*_first_iter` with explicit cache `measurement_note`, removes hardcoded `<WORKSPACE_BASE>` missing-remote path, and keeps `libgit2` license check flagged in `ADR-008`.

## Required Output Format
1. **Verification Header**: Verified `git rev-parse HEAD`, `SKIFF_FINAL_DESIGN/` diff status, diff range checked.
2. **Round 2 Blocking Disposition Table (`CDX-W2-011`..`CDX-W2-015`, `CLD-W2-001/CDX-W2-005`)**: `ID | Spike | Status (RESOLVED | STILL_OPEN) | Evidence`.
3. **Per-Spike & ADR Verdict Table** (`SP-04`, `SP-08`, `SP-10`, `ADR-005`, `ADR-006`, `ADR-008` + note `SP-09/SP-11` carried forward from Round 2 `4d44a80`).
4. **Remaining / New Findings (`CDX-W2-xxx`)**: Explicitly marked `[BLOCKING]` or `[NON-BLOCKING]`.
5. **Gate Recommendation**: `APPROVE_WAVE2_EVIDENCE` | `REWORK_REQUIRED` | `BLOCKED`.
