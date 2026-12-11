## 1. Verification Header

**Verified candidate: `4a2e999231486baea66951f8f100bb0b2e5e7572`**

| Check | Observed |
|---|---|
| First command | `git rev-parse HEAD` returned the required SHA |
| Final SHA check | Same SHA |
| Checkout | Detached HEAD; `git branch --show-current` returned empty |
| Environment | Windows NT `10.0.26300.0`, 64-bit; PowerShell `5.1.26100.10248`; Node `v24.13.0` |
| Working tree | No changes reported before or after review |
| Specification preservation | `git diff d23f7e8 HEAD -- SKIFF_FINAL_DESIGN` returned no differences |
| Scope | No root `apps/`, `crates/`, or `packages/` M1 scaffolding |

I read the nine required specification/baseline files before inspecting the requested implementation, scripts, tests, raw evidence, reports, and ADRs. I also reviewed the Round 0 findings and relevant subsequent review records.

**Fresh read-only verification:**

- `node spikes/m0/SP-03/test-classifier.mjs` — passed.
- `node spikes/m0/generate-provenance.mjs --verify` — passed: **50 source/report files and 54 raw files**.
- Additional in-memory classifier negative cases — reproduced false-positive classifications described below.
- Pattern checks across 54 raw files found no current personal username, email-address pattern, API-key pattern, or bearer-token pattern. This is a scoped check, not a comprehensive secret-scan certification.

No repository files were created or edited. Rust tests, native applications, and authenticated CLI probes were **not rerun**. Their stored results remain implementer evidence. Git warned that the global ignore file was inaccessible.

## 2. Per-Spike & ADR Review Summary Table

| Artifact | Status | Key evidence |
|---|---|---|
| Wave 0 | **Acceptable** | Compiler-helper success and environment limitations are documented. MSVC/SDK paths remain specific to the recorded machine. |
| SP-01 | **Acceptable** | Windows lifetime-held `LockFileEx`, fail-closed inspection, creation-time user-only DACL, PID/start-time/UUIDv7 identity, bearer authentication, independent sequence counter, truncation flags, and owned-process cleanup are implemented. Stored evidence reports eight passing tests and lifecycle recovery. |
| SP-02 | **Blocked / Incomplete** | Windows build, clipboard, geometry, and accurately renamed telemetry are recorded. Native accelerator suppression remains unverified; macOS remains blocked. Warm probe readiness is `567.00–593.45 ms`, above the proposed 500 ms target. |
| SP-03 | **Needs Rework** | Committed matrix reproduces exactly; fresh file probes contain undisclosed-token and tool evidence. Timeout/PTY classifications improved. Additional failure cases still become `supported`; invocation provenance remains incomplete. |
| SP-05 | **Needs Rework** | Private serialized writer, ordered post-commit dispatch, receipt deduplication, durable pruning watermark, bounded snapshot/delta pagination, real blobs, and abort recovery are present. Shared-backup cleanup still has a destructive concurrency race. |
| ADR-001 | **Acceptable** | Clearly Proposed; Windows implementation and POSIX stubs distinguished; mutex/transport alternatives recorded. Acceptance is limited to the Windows spike direction. |
| ADR-002 | **Acceptable** | Clearly Proposed; macOS, native shortcuts, memory accounting, and SP-09 dependencies remain explicit. Electron alternative retained. |
| ADR-003 | **Needs Rework** | Clearly Proposed; tool restriction versus OS isolation and forced termination versus graceful cancellation are distinguished. “Fail-closed strict-JSON” guarantees exceed classifier behavior. |
| ADR-004 | **Needs Rework** | Clearly Proposed; writer, host isolation, snapshot, and search choices are described with limitations. Concurrent-backup preservation claims exceed the implementation and tests. |

The overall architecture remains consistent with the baseline: runtime and client processes are separate, Rust responses are typed, and the Tauri frontend has no direct database or process access. These are separate PoCs; they do not establish an integrated desktop/runtime lifecycle or the complete versioned client contract.

Non-Windows runtime identity/locking/ACL helpers and cross-process persistence locking remain incomplete. The reports disclose this; Windows evidence must not be generalized to macOS/Linux.

## 3. Prior Finding Resolution Status (if applicable)

“Resolved” below addresses the original defect within the documented Windows spike scope, not production readiness.

| Finding | Status | Assessment |
|---|---|---|
| CDX-001 | **Resolved** | Runtime acquires and retains the OS lock before inspecting/publishing metadata; inspection errors fail closed. |
| CDX-002 | **Resolved** | Independent monotonic sequence counter, retained watermark, pagination, and explicit truncation replace length-derived sequencing. |
| CDX-003 | **Resolved** | Global process-name termination removed; cleanup tracks spawned PID and start time. |
| CDX-004 | **Resolved** | Private single-connection writer plus mutex spans transaction and dispatch; database ownership lock and concurrent-command tests added. |
| CDX-005 | **Resolved** | Durable `host_state` survives full pruning; actual paginated state is returned, filtered by host and snapshot watermark. |
| CDX-006 | **Still Open** | Original AGY timeout and PTY false positives are fixed, but other failed/incomplete evidence still produces support. See below. |
| CDX-007 | **Resolved** | Discovery-only MCP/live-input/approval cases downgraded; cancellation explicitly limited to forced termination. |
| CDX-008 | **Resolved** | Worktree paths use `$PSScriptRoot`/`import.meta.url`; personal executable paths replaced with environment-based discovery. Windows installation assumptions remain explicit limitations. |
| CDX-009 | **Resolved** | Current raw files redact personal profile paths; scoped fresh scan found no matching personal identifiers or credential patterns. Historical Git objects were not certified clean. |
| CDX-010 | **Resolved** | Unpredictable temporary files use `CREATE_NEW` with protected user-only DACL before writing token bytes; debug output redacts tokens. |
| CDX-011 | **Resolved** | Synthetic-key limitations are explicit; misleading first-paint metrics renamed and FCP reported separately. Native/macOS verification remains incomplete. |
| CDX-012 | **Resolved** | Concurrent writes, real blob bytes/hashes, read-only restore checks, and missing/corrupt blob cases added. Separate shared-backup cleanup defect remains under CDX-021. |
| CDX-013 | **Resolved** | Replay/snapshot pages are capped; subprocess capture is bounded with visible truncation markers. |
| CDX-014 | **Still Open** | Content hashes and preserved/fresh distinctions substantially improve provenance, but exact invocation records remain incomplete. |
| CDX-015 | **Resolved** | Equivalent search terms, result-set equality, ten repetitions, short-query fallback, and failing query errors replace the original weaker checks. Conclusions remain limited to the synthetic fixture. |

Later findings **CDX-020, CDX-022, and CDX-023** are addressed by fresh file-read evidence, nested AGY result parsing, and enforced single-host state respectively. **CDX-021 remains open in a narrower concurrent-failure scenario.**

## 4. Structured Findings

**No Critical findings identified. One High and three Medium findings remain open.**

### CDX-021 — Failed publication can delete a blob already adopted by another backup

- **source:** codex
- **SHA:** `4a2e999231486baea66951f8f100bb0b2e5e7572`
- **severity:** High
- **category:** data-integrity / concurrency / recovery
- **requirement:** SP-05 consistent backup/restore; preservation of referenced artifacts; ADR-004 concurrent-backup safety
- **location:** [spikes/m0/SP-05/src/lib.rs:983](<WORKTREE_ROOT>/spikes/m0/SP-05/src/lib.rs:983); publication at lines 1149–1171; `tests/persistence_tests.rs:816`
- **expected:** A failed backup must not remove a shared blob referenced by another successfully published backup.
- **observed:** Newly published shared blob paths remain registered for unconditional deletion until the publishing attempt successfully links its database. Another backup can reuse those paths during that interval.
- **evidence:** The following interleaving is permitted:
  1. Backup A publishes blob X and registers X in `newly_published_blobs`.
  2. Backup B verifies/reuses X and successfully publishes its own database.
  3. A fails publishing its database—for example, its destination appears concurrently.
  4. A’s guard deletes X, breaking B’s completed backup.

  Existing blobs are now protected when present before an attempt, which fixes the original sequential case. However, creation by A does not imply exclusive ownership after publication into the shared directory. The test uses `tokio::join!`; the synchronous publication/cleanup section has no await points, so that test does not exercise this publication interleaving.
- **status:** Open
- **kind:** risk

Serialize publication and cleanup across all users of the destination blob store, or retain published content-addressed blobs for reference-aware garbage collection. Add a concurrent failure test that proves a successful backup remains restorable after its competing publisher fails.

### CDX-006 — Classifier still promotes failed or incomplete evidence to support

- **source:** codex
- **SHA:** `4a2e999231486baea66951f8f100bb0b2e5e7572`
- **severity:** Medium
- **category:** test-quality / capability integrity
- **requirement:** SP-03 fail-closed classification; `04-acceptance.md` separation of actual evidence from agent claims
- **location:** [spikes/m0/SP-03/classify-matrix.mjs:397](<WORKTREE_ROOT>/spikes/m0/SP-03/classify-matrix.mjs:397); also lines 41, 333, 422, 505
- **expected:** Support requires successful evidence for the specific operation. Error text, an attempted kill timestamp, or an earlier successful result must not substitute for completed behavior.
- **observed:** Codex MCP classification searches serialized objects for the expected string without requiring a successful MCP result. Cancellation checks only header validity, timeout, and `killedAtMs`. AGY finds a result anywhere rather than requiring completion after the final active step.
- **evidence:** Fresh in-memory tests against the actual classifier returned:
  
  | Negative case | Actual classification |
  |---|---|
  | Stored failed Codex MCP event, with expected echo text inserted into its error message | `supported` |
  | Cancellation logs with `exitCode=0`, structured failure, failed-kill stderr, and an attempted-kill timestamp | `supported` for all three CLIs |
  | Valid AGY result followed by an unfinished active step | `ok` |

  These are classifier reproductions using modified in-memory fixtures; no vendor CLI was invoked. The committed raw matrix still reproduces correctly.
- **status:** Open
- **kind:** reproduced

Validate operation-specific success fields and stream completion ordering. Record successful process termination separately from kill-attempt timing. Add these negative cases to the regression suite.

### CDX-014 — Exact invocation provenance remains incomplete

- **source:** codex
- **SHA:** `4a2e999231486baea66951f8f100bb0b2e5e7572`
- **severity:** Medium
- **category:** provenance / test-quality
- **requirement:** `03-delivery.md` exact commands, revision, environment, and raw evidence
- **location:** [spikes/m0/SP-03/run-probes.mjs:248](<WORKTREE_ROOT>/spikes/m0/SP-03/run-probes.mjs:248); `SP-03/report.md:43`; `SP-03/raw/agy/04-resume.log:1`
- **expected:** Each supported run must have an exact sanitized invocation and input record, or an explicit mapping to the pinned historical runner and fixture that reconstruct them.
- **observed:** Historical command headers remain abbreviated or omit prompts. The current Claude live-input logger also omits `--verbose`, `--no-session-persistence`, and `--tools ""` that are actually passed at line 216. The report’s statement that runners emit full argument vectors is therefore still too broad.
- **evidence:** The fresh provenance check passes and correctly fingerprints 50 source/report files and 54 raw files. Those hashes establish artifact identity, but cannot recover omitted arguments or stdin. Historical provenance categories identify a range of rounds rather than an exact invocation record.
- **status:** Open
- **kind:** reproduced

Preserve historical logs, but attach reconstructible per-run invocation/input references or narrow their evidence claims. Generate current command records from the actual argument arrays and retain the stdin fixture or its exact reference.

### CDX-024 — Backup crash test can pass without reaching the intended crash point

- **source:** codex
- **SHA:** `4a2e999231486baea66951f8f100bb0b2e5e7572`
- **severity:** Medium
- **category:** test-quality / crash-recovery evidence
- **requirement:** SP-05 real crash-injection evidence at the claimed staging boundary
- **location:** [spikes/m0/SP-05/src/main.rs:30](<WORKTREE_ROOT>/spikes/m0/SP-05/src/main.rs:30); `tests/persistence_tests.rs:835`
- **expected:** The test must distinguish reaching the intended post-staging abort from an ordinary earlier backup error.
- **observed:** The child discards the backup helper’s result and unconditionally calls `abort()` afterward. Any returned error therefore produces the same non-success, non-panic outcome accepted by the test.
- **evidence:** `let _ = store.crash_probe_backup_staging_abort(...).await; std::process::abort();`. A failure before the intended abort leaves the old backup intact and the target absent—also satisfying the test’s principal assertions. Thus the test can remain green if staging regresses.
- **status:** Open
- **kind:** risk

Fail distinctly when the helper returns. Record and assert a checkpoint immediately before the intended abort, so the parent verifies that the tested crash boundary was reached.

## 5. Gate Recommendation

**`REWORK_REQUIRED`**

**CDX-021 is a High blocker:** concurrent backup failure can invalidate another completed backup by deleting a referenced blob.

Before approving Wave 1 evidence:

1. Fix shared-blob publication/cleanup ownership and exercise concurrent success-versus-failure interleavings.
2. Close the classifier false-positive cases.
3. Make the backup crash test prove its injection point.
4. Complete invocation provenance or explicitly limit the affected claims.

Review and independently verify the resulting **new pinned SHA**. SP-02 macOS and native shortcut verification remain **Blocked / Incomplete**.

All four ADRs correctly remain **Proposed**. This review does not approve the ADRs or authorize progression to M1.