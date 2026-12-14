**Verification Header — `HEAD == ef1e1e95c698bcad230c217608b7c1c6e1ce9ec9`: PASS**

- `git diff main -- SKIFF_FINAL_DESIGN`: empty.
- Changes since `ff1e44b385619502b04d866e36b9708bc972da9e`: confined to `spikes/m0/SP-13/` and `docs/adr/ADR-013-recovery-resilience.md`; zero changes under `apps/`, `crates/`, or `packages/`.
- ADR-013 remains **Proposed**.
- Worktree remains clean. Review was read-only; tests were not rerun. Committed test evidence reports **3 passed, 0 failed**.

**Findings Closure Table**

| Finding | Closure | Verification |
|---|---|---|
| `CLD-W3R4-001` | **Partial** | Both hooks require remaining pages, ≥512-byte journal with exact magic, and target mutation against the post-checkpoint baseline. Premature `Done` returns `HookInvariantViolated`. Large fixtures, WAL commits, SQL retention, integrity, retry, and cleanup assertions exist. Immediate post-kill target mutation assertion is missing. |
| `CLD-W3R4-002` | **Closed by inspection** | Unix uses `last_os_error().raw_os_error()`; Windows/Unix branches are separated. Documents correctly leave macOS hardware execution blocked. |
| `CDX-W3R4-001` | **Implementation verified; evidence incomplete** | Absent-target branch returns `OrphanTargetWalDetected`. No direct orphan-WAL regression exists despite the report claiming one. |
| `CLD-W3R4-004` / `005` | **Closed by inspection** | Direct missing-artifact and valid-SHA/non-SQLite rejection cases exist. `TempDirGuard` is explicitly dropped and directory absence asserted. Both documents distinguish process-crash atomicity from hardware power-loss durability. |
| `CLD-W3R4-006` | **Partial** | Absolute, prefixed, and `..` paths are rejected; traversal test exists. Windows rooted paths without a drive bypass the guard. |

**Structured Findings**

**`CDX-W3R5-001` — BLOCKING: Windows rooted artifact paths escape `artifact_root`.**

At [lib.rs:439](<WORKTREE>/spikes/m0/SP-13/src/lib.rs:439), a Windows path such as `\outside.txt` is not absolute, has no `Prefix`, and contains no `ParentDir`. It passes validation, but joining it to `C:\artifacts` produces `C:\outside.txt`. Consequently, verification can read and accept a file outside the artifact directory.

Reject rooted paths, for example through `has_root()`, alongside the existing prefix/parent checks. Add a Windows regression asserting `InvalidArtifactPath` for root-relative paths.

**`CDX-W3R5-002` — BLOCKING: Required immediate post-kill mutation proof is absent.**

At [recovery_tests.rs:663](<WORKTREE>/spikes/m0/SP-13/tests/recovery_tests.rs:663), the test checks journal validity after `kill()`/`wait()`, then opens SQLite for recovery. It never reads or hashes the target between termination and recovery.

The pre-kill assertions and subsequent SQL recovery checks provide substantial evidence, but do not satisfy the explicitly requested post-kill observation. Before reopening SQLite, assert that the target hash equals the captured mid-flight hash and still differs from the baseline.

**`CDX-W3R5-003` — NON-BLOCKING: Report overstates orphan-WAL test coverage.**

[report.md:7](<WORKTREE>/spikes/m0/SP-13/report.md:7) claims a direct absent-target orphan-WAL rejection test. The implementation exists, but the test suite contains no corresponding fixture or assertion.

Add a test with an absent target and existing `<target>-wal`, asserting `OrphanTargetWalDetected`, continued target absence, and unchanged WAL bytes; otherwise label this evidence as code inspection.

**Gate Recommendation for Track A (`SP-13`): `REWORK_REQUIRED`**

Close the Windows path-validation bypass and complete the required post-kill assertion before Windows approval. macOS remains separately blocked on hardware execution.