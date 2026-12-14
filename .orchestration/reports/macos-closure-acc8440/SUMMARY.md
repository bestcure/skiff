# M0 macOS Platform Closure — Round 1 Summary (`acc8440`)

- **Candidate SHAs**:
  - `spike/m0-wave1`: `669259a4e75c5d9641c7238d7710861bbf0691f0`
  - `spike/m0-wave2`: `5b43a41688ce86723fdda97ddcb6519ca38595af`
  - `spike/m0-wave3`: `9ed5f6def2a2198142cdbbaea1879c36ad61155e`
  - `spike/m0-wave4`: `acc8440bfcb1d7d1f5a063025440be1ba1d9f767`
- **Codex Round 1 Verdict (Verbatim)**: **`REWORK_REQUIRED`** ([`codex/raw-report.md`](codex/raw-report.md))
  - **5 Blocking Findings**: `CDX-MAC-001` (`SP-05` DB leaf symlink bypass), `CDX-MAC-002` (`SP-04` `PtyHostManager` drop leaving reader `Arc<PaneState>` alive), `CDX-MAC-003` (`SP-04` `from_child_pid` `ESRCH` fail-open fallback), `CDX-MAC-004` (`SP-12` silent `if let Ok(sample)` child-sampling discard), `CDX-MAC-005` (`SP-14/kit` `--dry-run` missing guard on Section 4 live probe).
  - **4 Non-Blocking Findings**: `CDX-MAC-006..009`.
- **Disposition**: Claude Code Round 1 skipped; remediated `CDX-MAC-001..009` cleanly in Round 2 ([`macos-closure-r2-b76bea1/SUMMARY.md`](../macos-closure-r2-b76bea1/SUMMARY.md)).
