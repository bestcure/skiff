# M0 Wave 2 Round 1 Verification Summary (`639237b18142b8eef36203b04d74f3b8019341bf`)

- **Branch / Candidate SHA**: `spike/m0-wave2` @ `639237b18142b8eef36203b04d74f3b8019341bf`
- **Codex Gate Recommendation**: **`REWORK_REQUIRED`** (`a3127e636dbb7b6ddd9eaefe40bd9090d27f6af7a5326836f718f0168798b4b9`, `273.7s`, exit `0`) — 10 `[BLOCKING]`, 1 `[NON-BLOCKING]`
- **Claude Code Gate Verdict**: **`FAIL_BLOCKING_FOUND`** (`abc9c634857ca41340a45ab66749c0914268b579bacff66fb9cae649bd1539e7`, `1199.5s`, exit `0`, denials `0`) — 6 `[BLOCKING]`, 14 `[NON-BLOCKING]`
- **Wave 2 Iteration**: `1 / 3` -> **Triggering Targeted Round 2 Remediation**

---

## 1. Consolidated Blocking Findings (Require Remediation Before Wave 2 Gate)

| IDs | Spike | Summary of Blocking Defect | Remediation Plan (Round 2) |
|---|---|---|---|
| `CDX-W2-001`, `CDX-W2-002`, `CLD-W2-004` | `SP-04` | `kill_pane` discards errors & skips process-tree Job termination; `exited` flag stays `false` when child exits; `snapshot_from_seq` splits UTF-8 multi-byte chars across chunks; CLI startup logs overclaimed as interactive compatibility | Propagate `kill_pane` errors, integrate `CREATE_SUSPENDED` Win32 Job Object + tree exit verification, add `try_wait()` exit detection, decode UTF-8 safely with trailing pending-byte state + split-chunk Korean test, narrow CLI/IME claims honestly |
| `CDX-W2-003`, `CDX-W2-004`, `CDX-W2-005`, `CLD-W2-001`, `CLD-W2-002` | `SP-08` | Same-user `icacls /deny` mislabeled as `L2OsSandbox / enforced`; Docker didn't run real agent CLI; `ApprovalRegistry` has no host-issued record (accepts forged IDs); `resolve_confined_worktree_path` has CWD relative mismatch, hardlink/dangling-symlink/TOCTOU gaps, & missing `.env`/`.pfx`/credentials patterns; `Custom` allowed at `L0` | Separate primitive probes (`AclPrimitiveSameUser`, `ContainerPrimitiveAlpine`) from real-agent isolation (`Unknown / Not Verified`), enforce server-issued `ApprovalRecord` + actor/forged checks, fix `CREATE_SUSPENDED` Job assignment, anchor all relative paths to worktree, check hardlinks/reparse/secret filenames, restrict `Custom` unless `L2+`, narrow `ADR-006` |
| `CDX-W2-008`, `CLD-W2-006` | `SP-09` | `sharedBgTick` is global (doesn't isolate inactive panel tick); `roundtripEqual` checks panel count only; fallback window created invisible & errors ignored; modal suppression only verifies IPC return | Track per-panel tick counter explicitly for inactive tabbed panel, structurally compare serialized `panels` JSON, connect continuous `ResizeObserver`, test visible fallback window open/close cleanly, narrow `SP-09`/`ADR-007` claims to verified Tauri IPC behavior |
| `CDX-W2-006`, `CDX-W2-007`, `CLD-W2-003` | `SP-10` | Unmatched sort orders (`TOPOLOGICAL\|TIME` vs default `rev-list`) caused false 12.7x headline & skipped OID parity; `safe_remove_worktree` passes `--force` even when `force=false`; missing error/auth-failure check | Compare matched pairs (`Sort::NONE` vs `rev-list -n 500`, `TOPOLOGICAL\|TIME` vs `--date-order`) across multi-branch skewed-date fixture + assert exact OID equality, stop passing `--force` when `force=false`, add offline/auth fail test (`GIT_TERMINAL_PROMPT=0`), update `ADR-008` with fair numbers |
| `CDX-W2-009`, `CDX-W2-010`, `CLD-W2-005` | `SP-11` | `raw/playwright-report.json` was overwritten by `No tests found`; `secretValueExcludedFromBundle: true` was hardcoded without building/checking an actual serialized feedback bundle or scanning all box pixels | Regenerate clean `playwright-report.json`, add `page.screenshot({ clip })` region capture, scan 100% of masked rect pixels, build & verify serialized `VisualFeedbackBundle` (masked PNG + separated annotations + feedback item, 0 secret/original PNG bytes & DOM text exclusion note) |

## 2. Raw Artifacts (Unmodified)
- Codex Raw Report: [`codex/raw-report.md`](codex/raw-report.md)
- Claude Code Raw Report: [`claude/raw-report.md`](claude/raw-report.md)
