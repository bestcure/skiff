## 1. Verification Header

| Check | Verified observation |
|---|---|
| First command | `git rev-parse HEAD` |
| Required and observed SHA | `373e37d8afde23340110e8e3fb8bc65d4f096f3f` |
| Final SHA check | Unchanged |
| Checkout | Detached HEAD; no branch reference |
| Worktree | `<WORKTREE_ROOT>` |
| Observed environment | Windows NT `10.0.26300.0`; PowerShell `5.1.26100.10248`; Node `v24.13.0` |
| Repository changes | None reported before or after review |
| Specification preservation | `git diff d23f7e8 HEAD --exit-code -- SKIFF_FINAL_DESIGN` returned no differences |
| Scope boundaries | No root `apps/`, `crates/`, or `packages/` M1 scaffolding |

I read all nine required specification/baseline files before reviewing the requested implementation, scripts, tests, raw evidence, reports, and ADRs. I also inspected the Round 0 findings and subsequent review history.

**Independent checks performed:**

- `node spikes/m0/SP-03/test-classifier.mjs` passed, including matrix reproduction, negative cases, and LF/CRLF parity.
- Additional read-only checks reproduced the AGY classification/report discrepancy and verified that Claude/AGY file-probe logs remain unchanged from the previous candidate.
- Snapshot SQL extracted from the current implementation was exercised against an in-memory SQLite database.
- A targeted scan of 54 raw evidence files found no matching unredacted Windows profile names, email addresses, bearer tokens, or API-key patterns.

**Execution limits:** No repository files were created or edited. Rust builds/tests, native applications, authenticated CLI probes, and device tests were not rerun. Their stored logs remain implementer evidence. The hygiene scan is not a comprehensive secret audit. Git warned that its global ignore file was inaccessible.

## 2. Per-Spike & ADR Review Summary Table

| Artifact | Status | Key evidence |
|---|---|---|
| Wave 0 | **Acceptable** | Baseline preserved; stored MSVC smoke test succeeds with the helper. Device-access limitations are disclosed. MSVC/SDK paths remain explicitly machine-specific. |
| SP-01 | **Acceptable** | Windows lifetime-held OS lock, fail-closed inspection, PID/start-time/UUIDv7 identity, creation-time protected DACL, bearer authentication, independent event counter, and explicit truncation are implemented. Stored suite reports eight passing tests; lifecycle values now match the report. POSIX remains incomplete. |
| SP-02 | **Blocked / Incomplete** | Windows build, clipboard, geometry, and accurately named timing evidence are present. Native accelerator behavior remains unverified; macOS remains blocked. Warm probe timings exceed the original 500 ms hypothesis. |
| SP-03 | **Needs Rework** | Regression suite and matrix reproduction pass, but AGY streaming is misclassified and contradicts the report. Preserved file-probe logs do not establish the newly claimed undisclosed-token experiment. |
| SP-05 | **Needs Rework** | Windows database ownership, serialized writes through dispatch, deduplication, abort recovery, full pruning, and bounded snapshot continuation have substantive fixes. Backup cleanup can delete existing backup blobs; snapshot queries do not preserve host scoping. |
| ADR-001 | **Acceptable** | Clearly Proposed; Windows implementation, POSIX prerequisites, and named-mutex alternative are explicit. |
| ADR-002 | **Acceptable** | Clearly Proposed; Electron alternative, macOS blocker, native-key uncertainty, and SP-09/SP-12 dependencies are disclosed. |
| ADR-003 | **Needs Rework** | Clearly Proposed and appropriately distinguishes forced termination and tool restrictions from broader capabilities. Streaming and file-evidence claims need reconciliation. |
| ADR-004 | **Needs Rework** | Clearly Proposed with search alternatives and POSIX limitations. Existing-target protection is overstated for blobs; the host/snapshot contract needs correction. |

Runtime/UI separation is appropriate for these PoCs: SP-01 uses a separate process and typed responses; SP-02 exposes narrow native telemetry and clipboard operations without frontend DB/process access. They do not yet demonstrate an integrated Tauri/runtime lifecycle or the complete versioned production contract.

## 3. Prior Finding Resolution Status (if applicable)

“Resolved” means the original defect is addressed in inspected code/evidence, not that native tests were independently rerun.

| Finding | Status | Assessment |
|---|---|---|
| CDX-001 | **Resolved** | Windows OS lock precedes authoritative inspection/publication; inspection errors fail closed. |
| CDX-002 | **Resolved** | Independent sequence counter, retention watermark, truncation flag, and overflow regression test added. |
| CDX-003 | **Resolved** | Global process-name termination removed; cleanup tracks owned PID/start-time pairs. |
| CDX-004 | **Resolved** | Private write pool and mutex cover commit-through-dispatch; Windows database lock rejects separate opens. |
| CDX-005 | **Resolved** | Durable pruning watermark, conversation/message continuation, and `created_seq` filtering address full-prune and mid-pagination append cases. Separate host-scoping issue: CDX-023. |
| CDX-006 | **Resolved** | Original timeout/PTY false positives and subsequent malformed-result cases are corrected. Separate AGY false-negative regression: CDX-022. |
| CDX-007 | **Resolved** | Discovery-only claims downgraded; cancellation explicitly means forced process termination. |
| CDX-008 | **Resolved** | Worktree paths derive from `$PSScriptRoot`/`import.meta.url`; CLI paths use environment-based resolution. Windows installation assumptions remain disclosed. |
| CDX-009 | **Resolved** | Previously exposed profile names are redacted; targeted raw scan found no matching residual identifiers. |
| CDX-010 | **Resolved** | Unpredictable temporary filenames plus `CREATE_NEW` and creation-time protected DACL; pre-existing-file rejection test added. |
| CDX-011 | **Resolved** | Timing names corrected; FCP remains nullable; native shortcut behavior explicitly unverified. |
| CDX-012 | **Resolved** | Concurrent backup workload, real blob bytes/hashes, restored DB contents, and failure cases added. New destructive cleanup regression: CDX-021. |
| CDX-013 | **Resolved** | Replay/snapshot row limits and bounded subprocess capture added. |
| CDX-014 | **Still Open** | Report/raw values improved, but tested-source identity and exact invocation provenance remain incomplete. |
| CDX-015 | **Resolved** | Equivalent query terms, exact result-set comparisons, repeated measurements, and short-query fallback checks added; conclusions remain fixture-scoped. |

The later CDX-020 file-evidence finding also remains open, as detailed below.

## 4. Structured Findings

**No Critical findings identified. One High and four Medium findings remain open.**

### CDX-021 — Failed backup cleanup can delete blobs belonging to an existing backup

- **source:** codex
- **SHA:** `373e37d8afde23340110e8e3fb8bc65d4f096f3f`
- **severity:** High
- **category:** data-integrity / recovery
- **requirement:** SP-05 consistent backup/restore; protection of existing artifacts; ADR-004 existing-target protection
- **location:** `spikes/m0/SP-05/src/lib.rs:921`; cleanup at `:833`; `docs/adr/ADR-004-sqlite-persistence-event-log.md:14`
- **expected:** A failed backup must remove only outputs created by that attempt and preserve previously valid backups.
- **observed:** Every destination blob is registered for unconditional deletion before `std::fs::copy`. Existing blob files are neither rejected nor distinguished from newly created files. Only the destination database receives an existence check.
- **evidence:** Consider a new database backup filename using an existing backup blob directory. Blob A already belongs to an older backup. The new attempt copies A, then encounters missing blob B. Guard cleanup deletes A, leaving the older backup without a referenced artifact. The existing-target test at `tests/persistence_tests.rs:557` protects the database file only.
- **status:** Open
- **kind:** risk

Stage blobs in an attempt-owned directory, or reuse verified existing blobs without overwriting or registering them for cleanup. Add a regression test proving that a later backup failure preserves every pre-existing destination blob.

### CDX-020 — Preserved file-probe evidence does not prove the corrected undisclosed-token experiment

- **source:** codex
- **SHA:** `373e37d8afde23340110e8e3fb8bc65d4f096f3f`
- **severity:** Medium
- **category:** test-quality / capability integrity
- **requirement:** SP-03 actual file-delivery evidence; `04-acceptance.md` observed behavior
- **location:** `spikes/m0/SP-03/classify-matrix.mjs:199`, `:371`; `spikes/m0/SP-03/report.md:42`; `raw/claude/05-file.log:1`; `raw/agy/05-file.log:1`
- **expected:** An undisclosed-token claim must be supported by a run using the corrected prompt, or by successful read telemetry.
- **observed:** The runner prompt is corrected, but the Claude and AGY logs are unchanged from the previous candidate. Their command headers contain `"..."`. The classifier interprets absence of the token in that abbreviated header as evidence that the prompt did not disclose it.
- **evidence:** Independent normalized-content comparisons against `e41ff49` returned equality for both logs. That revision’s runner explicitly included `SKIFF_SP03_FILE_TOKEN_9481` in all three file prompts. Claude’s `num_turns >= 2` does not establish what was read; AGY retains only the final response. Codex’s recorded successful `Get-Content` output provides stronger evidence and is not the disputed case.
- **status:** Open
- **kind:** reproduced

Rerun the corrected Claude/AGY probes with exact sanitized prompts and an undisclosed fixture token, or downgrade those claims pending new evidence. Abbreviated command records must not satisfy the non-disclosure predicate.

### CDX-022 — AGY’s valid streaming result is rejected, while the report claims support

- **source:** codex
- **SHA:** `373e37d8afde23340110e8e3fb8bc65d4f096f3f`
- **severity:** Medium
- **category:** test-quality / reporting regression
- **requirement:** SP-03 per-CLI capability accuracy and report-to-raw parity
- **location:** `spikes/m0/SP-03/classify-matrix.mjs:35`, `:351`; `spikes/m0/SP-03/raw/capability-matrix.json:139`; `spikes/m0/SP-03/report.md:28`
- **expected:** Parse the observed AGY streaming envelope correctly and keep the generated matrix, report, and ADR consistent.
- **observed:** `getStrictAgySuccess` searches only for a top-level `status`. The streaming log places it inside `{"event":"result","result":{...}}`. Consequently, the classifier and committed matrix say `error`, while the report and ADR describe streaming as verified.
- **evidence:** Fresh read-only execution returned `classification:"error"` for the stored exit-0 log containing `result.status:"SUCCESS"` and `result.response:"STREAM_OK\n"`. The regression suite passes because it checks equality with the already incorrect committed matrix.
- **status:** Open
- **kind:** reproduced

Validate and unwrap AGY’s streaming result envelope separately from its single-JSON format. Add an explicit successful-stream assertion alongside malformed/error cases, then regenerate the report and matrix consistently.

### CDX-023 — Host-filtered event replay becomes unfiltered state during snapshot recovery

- **source:** codex
- **SHA:** `373e37d8afde23340110e8e3fb8bc65d4f096f3f`
- **severity:** Medium
- **category:** data-integrity / architecture boundaries
- **requirement:** Host-authoritative state, host-aware contracts, coherent snapshot-plus-delta recovery
- **location:** `spikes/m0/SP-05/src/lib.rs:628`, `:650`, `:721`, `:762`
- **expected:** Snapshot state must have the same host scope as its watermark and event stream, or the store must reject mixed-host use.
- **observed:** Receipts, pruning state, and delta events are host-filtered. Conversations/messages carry no host identifier; snapshot queries filter only by `created_seq`. Continuation APIs accept no host identifier. The public append API and receipt test explicitly permit multiple host IDs in one database.
- **evidence:** Using the current extracted schema and snapshot SQL in an in-memory database, host B wrote sequence 1 and host A sequence 2. A snapshot using host A’s watermark 2 returned both `conv-b`/`msg-b` and `conv-a`/`msg-a`. This reproduces the SQL behavior, not a deployed remote disclosure.
- **status:** Open
- **kind:** reproduced

For the intended single-host database architecture, persist and enforce one authoritative host identity. Alternatively, consistently scope state and continuation queries. Test that snapshot recovery and delta replay expose the same state domain.

### CDX-014 — Evidence still lacks an exact tested-source and invocation record

- **source:** codex
- **SHA:** `373e37d8afde23340110e8e3fb8bc65d4f096f3f`
- **severity:** Medium
- **category:** provenance / test-quality
- **requirement:** `03-delivery.md` exact revision, commands, environment, and evidence; pinned-SHA verification
- **location:** `spikes/m0/SP-01/report.md:4`; `spikes/m0/SP-05/report.md:4`; `spikes/m0/SP-03/report.md:43`; `spikes/m0/SP-03/raw/agy/04-resume.log:1`
- **expected:** Evidence must identify the tested source tree and distinguish preserved historical runs from verification of changed code.
- **observed:** Reports identify a parent revision plus unspecified Round 3 modifications. There is no source-tree/content manifest binding those modifications to the retained test output. Sixteen preserved CLI command headers remain abbreviated. The report’s claim that current runners record full vectors “across all probes” is also too broad: Codex sandbox still records a descriptive command, and live-input records omit stdin payload provenance.
- **evidence:** `Parent Revision Tested: e41ff49... -> Round 3 changes` does not identify the tested dirty tree. The SP-01 PID/cursor mismatch is fixed, but the unchanged file-probe logs demonstrate why source/run distinction remains material.
- **status:** Open
- **kind:** reproduced

Record a source commit/tree or content manifest, exact sanitized argument arrays, stdin fixture references, environment, timestamps, and artifact hashes. Preserve historical evidence with explicit run identity; do not attribute it to revised probes.

## 5. Gate Recommendation

**`REWORK_REQUIRED`**

CDX-021 is a **High** blocker: failure cleanup can damage a previously valid backup by deleting its blobs.

Before requesting approval again:

1. Make backup cleanup ownership-safe and test preservation of existing blobs.
2. Correct host/snapshot consistency and AGY streaming classification.
3. Replace or downgrade the unsupported file-probe claims and complete run provenance.
4. Independently verify the resulting new pinned SHA.

SP-02 macOS and native accelerator verification remain **Blocked / Incomplete**. All four ADRs correctly remain **Proposed**; this review does not authorize ADR adoption or progression to M1.