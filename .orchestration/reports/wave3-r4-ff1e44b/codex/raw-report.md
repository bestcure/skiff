**1. Verification header**

- **PASS:** `HEAD == ff1e44b385619502b04d866e36b9708bc972da9e`.
- **PASS:** `git diff main -- SKIFF_FINAL_DESIGN` is empty; exit code `0`.
- **PASS:** Round 3 → HEAD changes exactly 10 files, confined to `spikes/m0/SP-13/`, `ADR-013`, and `THIRD_PARTY_NOTICES.md`. No changes to the excluded spikes, `apps/`, `crates/`, or `packages/`.
- Worktree status is clean. No repository files were created or edited; unaffected spikes were not re-reviewed.
- Verification used source inspection and submitted evidence. Tests were **not independently rerun** under the read-only constraint; the committed log reports **3 passed, 0 failed**.

**2. `CDX-W3R3-001` & contract verification matrix**

| Contract | Result | Evidence |
|---|---|---|
| Unified exclusive ownership | **PASS** | Both restore entry points use the supplied `runtime_lock_path` through `acquire_or_recover_lock`; the normal writer and restore regression use the same path. Windows uses `share_mode(0)`; Unix branch uses `flock`; identity uses `std::process::id()`. |
| Clean release and crash metadata | **PASS** | `RuntimeLockGuard::drop` truncates and syncs metadata before its exclusive file handle closes. Hard kill bypasses `Drop`, preserving the record. Sequential restore attempts exercise same-process reacquisition. Creation-time verification remains Windows-specific. |
| Active writer conflict | **PASS** | `ActiveConflict` returns `ActiveRuntimeLockConflict` before opening or modifying `target_db`; regression checks preserved SQL data and integrity. |
| Target WAL protection | **PASS** | No manual deletion of target `-wal` or `-shm` remains. |
| Staging pre-flight | **PASS** | Single-read SHA-256 verification precedes SQLite open; staging integrity, optional artifact verification, routine disablement, checkpoint result inspection, and transition to `DELETE` all precede target opening. |
| Existing-target publication | **PASS** | Checks checkpoint `(busy, log_frames, checkpointed_frames)`; rejects busy/incomplete results; configures `EXCLUSIVE`, `FULL`, and verified `DELETE`; uses `Backup::step`; restores `WAL` and checks integrity afterward. |
| Orphan staging cleanup | **PASS** | `sweep_orphaned_staging_files` is called only after successful publication and integrity verification. Error branches separately remove their current staging file. |
| Required regression scenarios | **PASS** | Covers hard-killed WAL commits, active writer conflict, stray-reader `CheckpointBusy`, corrupt-artifact pre-abort, read-only failure, `FailAfterFirstStep`, mid-restore kill with journal existence and code-gated `remaining > 0`, retry, cleanup, SQL contents, and integrity checks. |
| Governance and durability boundary | **PASS** | ADR remains `Proposed`. Both documents distinguish process-crash atomicity from hardware power-loss durability and retain the Wave 4 platform limitation. |
| Attribution and privacy | **PASS** | Records `gix: MIT OR Apache-2.0` and `uluru: MPL-2.0`; preserves `git2`/`libgit2` notices. No OS usernames, workstation paths, actual secrets, or M1 directory references found in the reviewed files. |

Core implementation evidence: [lib.rs](<WORKTREE>/spikes/m0/SP-13/src/lib.rs:534). Regression evidence: [recovery_tests.rs](<WORKTREE>/spikes/m0/SP-13/tests/recovery_tests.rs:359).

**3. Structured findings**

**`CDX-W3R4-001` — NON-BLOCKING: Report overstates empirically exercised pre-flight failures.**

[report.md:20](<WORKTREE>/spikes/m0/SP-13/report.md:20) presents staged integrity failure and `MissingArtifact` restore pre-abort as empirically verified. The restore regression directly exercises corrupt-artifact rejection; missing-artifact detection is tested separately through `verify_artifacts`, and no staged-integrity-failure restore case is present.

The implementation rejects both conditions, so this does not block the focused remediation. Label those branches as source-inspected or add dedicated regression cases before claiming empirical coverage.

**No blocking findings identified for this Windows M0 remediation.**

**4. Gate recommendation**

**`APPROVE_SP13_R4`** — closes `CDX-W3R3-001` within the reviewed Windows scope. ADR approval and Wave 4 POSIX/macOS validation remain pending.