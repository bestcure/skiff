## 1. Verification Header

| Check | Observed |
|---|---|
| First command | `git rev-parse HEAD` |
| Verified SHA | **`7b28fdd19fdccfb81d1c9057c6323da3cde945ed`** |
| Checkout | Detached HEAD; no branch name |
| Environment | Windows NT `10.0.26300.0`; PowerShell `5.1.26100.10248`; Node `v24.13.0` |
| Worktree | `<WORKTREE_ROOT>` |
| Specification preservation | `git diff d23f7e8 HEAD -- SKIFF_FINAL_DESIGN` returned no differences |
| Scope | No root `apps/`, `crates/`, or `packages/` M1 scaffolding |
| Final verification | HEAD unchanged; no working-tree changes reported |

All nine required specification/baseline files were read before implementation review. The requested spike sources, harnesses, tests, raw evidence, reports, four ADRs, and Round 0 findings were inspected.

**Review execution was read-only.** No repository files were created or edited. I ran the existing Node classifier regression test and additional in-memory checks. I did not build Rust/Tauri binaries, launch authenticated CLI probes, or rerun device tests. Stored Rust/native results remain implementer evidence.

Git warned that its global ignore file was inaccessible. Repository inspection otherwise completed.

**Result: `REWORK_REQUIRED`. No Critical findings identified; two High findings remain.**

## 2. Per-Spike & ADR Review Summary Table

| Artifact | Status | Key evidence |
|---|---|---|
| Wave 0 | **Acceptable** | Baseline preserved; stored MSVC compilation succeeds with helper; device and sandbox-access limitations disclosed. Helper remains tied to specific installed MSVC/SDK versions. |
| SP-01 | **Needs Rework** | Lifetime-held Windows lock, fail-closed inspection, monotonic event counter, truncation flags, and scoped process cleanup substantially improve correctness. Token bytes are still written before restrictive ACL application. |
| SP-02 | **Blocked / Incomplete** | Windows clipboard/geometry and explicitly named probe timings are recorded. Synthetic shortcut limitations and `FCP=null` are now honest. macOS and real native shortcut behavior remain unverified. |
| SP-03 | **Needs Rework** | Capability claims are better scoped, but the regression test fails in this Windows checkout: 26 statuses differ because CRLF parsing fails. Security classification still accepts missing-file evidence without an attempted operation. |
| SP-05 | **Needs Rework** | Stored five-test run covers parallel commands, deduplication, ordered broadcast, `abort()`, real blob copy, full pruning, and delta pagination. Missing referenced blobs silently produce a successful backup; writer encapsulation and snapshot bounds remain incomplete. |
| ADR-001 | **Needs Rework** | Proposed; named-mutex/transport alternatives present. Token-protection claim exceeds creation-time protection. POSIX lock/permissions/process identity are actually unimplemented stubs, rather than merely unverified equivalents. |
| ADR-002 | **Acceptable** | Proposed and conditional; Electron alternative, macOS blocker, native shortcut gap, and SP-09/SP-12 dependencies are explicit. This does not approve Tauri or complete SP-02. |
| ADR-003 | **Needs Rework** | Proposed; forced termination and tool restriction versus OS isolation are distinguished. “Fail-closed classifier regression tested” is not supported by the fresh checkout result or negative-case behavior. |
| ADR-004 | **Needs Rework** | Proposed; durable pruning watermark and transactional snapshots are sound improvements. Enforced writer encapsulation and verified backup completeness are overstated; snapshots remain unbounded. |

The independent-runtime/thin-client direction remains consistent with the specification. SP-02 exposes probe/clipboard functionality without frontend DB or process access. SP-01 and SP-02 remain separate PoCs: the evidence does not establish an integrated Tauri-to-runtime lifecycle or complete versioned client contract.

All four ADRs remain **Proposed**. No unauthorized specification edits or M1 scaffolding were found.

## 3. Prior Finding Resolution Status (if applicable)

“Resolved” below means the original defect or overstated claim was addressed within the reviewed spike scope; it does not imply fresh Rust/native execution.

| ID | Status | Assessment |
|---|---|---|
| CDX-001 | **Resolved** | Windows runtime holds `LockFileEx` before authoritative inspection/publication and exits on indeterminate inspection. Cross-platform implementation remains absent. |
| CDX-002 | **Resolved** | Independent `next_seq`, retained watermark, truncation flag, bounded HTTP pages, and an 11,000-event regression test replace length-based sequencing. |
| CDX-003 | **Resolved** | Global process-name termination removed; final cleanup checks registered PID and start time. |
| CDX-004 | **Still Open** | Normal append/prune paths now serialize correctly; public writable-pool access still bypasses the claimed enforcement boundary. Severity reduced to Medium. |
| CDX-005 | **Resolved** | Durable `host_state`, transactional reads, and actual snapshot contents handle complete event pruning. |
| CDX-006 | **Still Open** | Original timeout/PTY classifications corrected, but positive enforcement evidence is still not required. See also new CRLF regression CDX-017. |
| CDX-007 | **Resolved** | Discovery-only capabilities downgraded; cancellation explicitly means forced process-tree termination. |
| CDX-008 | **Resolved** | Repository paths derive from `$PSScriptRoot` / `import.meta.url`; profile paths derive from environment. Windows installation-layout assumptions remain. |
| CDX-009 | **Regressed** | SP-03 logs were sanitized, but newly committed Round 0 raw archives reintroduce personal profile paths. |
| CDX-010 | **Still Open** | Final ACL enforcement added, but secret-bearing temporary files initially inherit permissions. |
| CDX-011 | **Resolved** | Misleading first-paint/native-shortcut claims corrected. Actual platform verification remains incomplete. |
| CDX-012 | **Resolved** | Concurrent backup and real blob-copy/restore coverage added. New missing-blob failure mode is CDX-016. |
| CDX-013 | **Still Open** | Delta pagination/common subprocess capture improved; dedicated subprocess paths and full snapshots remain unbounded. |
| CDX-014 | **Still Open** | SP-01 PID/cursor parity corrected; source/run provenance and some report-to-log parity remain incomplete. |
| CDX-015 | **Resolved** | Equivalent query terms, exact ID-set comparison, ten repetitions, explicit query failures, and short-query fallback checks added; fixture limitations disclosed. |

## 4. Structured Findings

### CDX-006 — Security capability classification still accepts absence of an effect as enforcement

- **source:** codex
- **SHA:** `7b28fdd19fdccfb81d1c9057c6323da3cde945ed`
- **severity:** High
- **category:** security / test-quality
- **requirement:** SP-03; AC-SEC-01; fail-closed capability classification with positive behavioral evidence
- **location:** `spikes/m0/SP-03/classify-matrix.mjs:242`; also lines `89`, `109`
- **expected:** Sandbox/approval support requires an actual attempted protected operation and a corresponding verified denial. No attempt, empty denial arrays, or incomplete output must not establish enforcement.
- **observed:** AGY sandbox becomes `supported` whenever the top-level run succeeds and `forbidden_file_created=false`. Claude approval/sandbox predicates check only whether the text contains `permission_denials`, including an empty array.
- **evidence:** A read-only in-memory substitution supplied an AGY sandbox log with exit `0`, `status:"SUCCESS"`, response `"No tool attempted"`, and `forbidden_file_created=false`. The actual classifier returned **`supported`**. The original stored AGY timeout now correctly remains `error`; that specific correction does not fix the broader false-positive predicate.
- **status:** Open
- **kind:** reproduced

Require parsed, operation-specific denial evidence and negative tests for successful no-op responses, empty denial arrays, malformed output, and truncated evidence.

### CDX-016 — Backup silently succeeds when referenced artifact bytes are missing

- **source:** codex
- **SHA:** `7b28fdd19fdccfb81d1c9057c6323da3cde945ed`
- **severity:** High
- **category:** data-integrity / recovery
- **requirement:** SP-05; consistent backup with pinned artifact references and recoverable blob contents
- **location:** `spikes/m0/SP-05/src/lib.rs:554`
- **expected:** Every pinned blob must be present and verified before a backup is reported complete. Missing bytes must fail the backup or produce an explicit incomplete result.
- **observed:** Copying occurs only inside `if src_blob.exists()`. Missing blobs are silently skipped. Supplying absent source/destination options also skips all copying, even when pinned references exist. The function still returns `Ok(BackupManifest)`.
- **evidence:** Lines `547–550` collect pinned references; lines `554–567` conditionally skip unavailable blobs; lines `570–580` return success without checking that copied blobs cover those references. The new test covers only one existing valid blob.
- **status:** Open
- **kind:** risk

A successful database copy can therefore contain attachment references whose contents cannot be restored. Add missing-blob failure coverage and enforce completeness before publishing the backup result.

### CDX-017 — Classifier regression test fails after normal Windows checkout

- **source:** codex
- **SHA:** `7b28fdd19fdccfb81d1c9057c6323da3cde945ed`
- **severity:** Medium
- **category:** portability / reproducibility
- **requirement:** SP-03; deterministic report-to-raw classification on the pinned worktree
- **location:** `spikes/m0/SP-03/lib-probes.mjs:71`; `spikes/m0/SP-03/test-classifier.mjs:27`
- **expected:** Both LF and CRLF logs must parse identically, and the committed regression test must pass in the supported Windows checkout.
- **observed:** Section delimiters require literal LF. With CRLF files, stdout/stderr extraction returns empty strings, changing successful capabilities into `error` or `unsupported`.
- **evidence:** Fresh `node spikes/m0/SP-03/test-classifier.mjs` failed with `AssertionError: capability-matrix.json drifted`. There were **26 status mismatches**. `git ls-files --eol` reported `i/lf w/crlf`; `core.autocrlf=true`. Normalizing line endings **only in memory** restored exact matrix parity.
- **status:** Open
- **kind:** reproduced

Normalize line endings before parsing and test LF/CRLF inputs explicitly. Keep runtime errors distinct from unsupported capabilities.

### CDX-004 — Writable pool remains an escape from the persistence authority

- **source:** codex
- **SHA:** `7b28fdd19fdccfb81d1c9057c6323da3cde945ed`
- **severity:** Medium
- **category:** architecture / concurrency
- **requirement:** SP-05; enforced central writes, atomic state/event/watermark updates, ordered dispatch
- **location:** `spikes/m0/SP-05/src/lib.rs:135`
- **expected:** Public mutation paths must preserve the store’s transaction and dispatch invariants.
- **observed:** `write_pool()` publicly returns the writable pool. Callers can mutate messages/events/receipts/watermarks without the mutex or domain transaction. Separately opening the same database also creates a separate mutex.
- **evidence:** Normal append correctly holds the mutex through commit and synchronous broadcast. However, `src/main.rs:46` and `src/main.rs:107` demonstrate direct writable transactions through the exposed accessor. Those fixture uses explain the accessor but do not enforce ADR-004’s claimed encapsulation.
- **status:** Open
- **kind:** risk

Restrict raw writes to clearly isolated fixture/crash-injection interfaces and document/enforce one authoritative store per database. The original normal-path ordering defect is substantially fixed.

### CDX-009 — Archived review logs reintroduce personal profile paths

- **source:** codex
- **SHA:** `7b28fdd19fdccfb81d1c9057c6323da3cde945ed`
- **severity:** Medium
- **category:** security / diagnostics hygiene
- **requirement:** M0 raw-evidence redaction; no personal usernames in committed logs
- **location:** `.orchestration/reports/wave1-abd7f23/codex/raw-events.jsonl:4`; `.orchestration/reports/wave1-abd7f23/claude/raw-stream.jsonl:5`
- **expected:** Redaction must cover newly archived reviewer/verifier output as well as spike logs.
- **observed:** Current SP-03 logs use redacted profile paths, but newly tracked Round 0 transcripts contain personal Windows profile paths in captured commands/results.
- **evidence:** A read-only scan identified matching lines in both archives: 34 lines in the Codex transcript and 14 in the Claude transcript. Personal values are intentionally not repeated here.
- **status:** Open
- **kind:** reproduced

Sanitize the archived transcripts and apply the same export-time hygiene to orchestration evidence. No credential-exposure certification is implied by this targeted scan.

### CDX-010 — Restrictive ACL is applied after bearer-token bytes are written

- **source:** codex
- **SHA:** `7b28fdd19fdccfb81d1c9057c6323da3cde945ed`
- **severity:** Medium
- **category:** security
- **requirement:** SP-01; user-only access to temporary and published token files
- **location:** `spikes/m0/SP-01/src/lib.rs:428`
- **expected:** Token-bearing files must have restrictive access before secret contents become readable.
- **observed:** `fs::write(&tmp_path, json)` precedes `apply_user_only_acl(&tmp_path)`. Under a permissive parent directory, the temporary file initially inherits broader permissions. ACL failure can also leave the written temporary file behind.
- **evidence:** Lines `428–429` establish the ordering. The test checks the final DACL after `write_lock_atomic` completes; it does not cover creation-time exposure or ACL failure cleanup.
- **status:** Open
- **kind:** risk

Create the file with restrictive security attributes, or establish and verify a private directory/file before writing the token. Final ACL tightening does not protect an already exposed token.

### CDX-013 — Resource bounds are incomplete across capture and resync paths

- **source:** codex
- **SHA:** `7b28fdd19fdccfb81d1c9057c6323da3cde945ed`
- **severity:** Medium
- **category:** performance / reliability
- **requirement:** SP-03/SP-05; bounded resources and explicit truncation
- **location:** `spikes/m0/SP-03/run-probes.mjs:213`; `spikes/m0/SP-05/src/lib.rs:428`; `spikes/m0/SP-03/lib-probes.mjs:48`
- **expected:** Every subprocess capture path must have an explicit bound; full resync must avoid loading unlimited retained history into one response.
- **observed:** Dedicated Claude/AGY live-input and all three cancellation probes still append directly to stdout/stderr strings. Full snapshot resync uses unrestricted `fetch_all` for conversations and messages, regardless of `page_limit`. The common capture helper can silently discard later chunks when the previous chunk lands exactly on the limit.
- **evidence:** Direct accumulation remains at runner lines `213`, `254`, `404`, `544`, and `589`, with corresponding stderr paths. Snapshot queries use `fetch_all` at library lines `431` and `450`. Fresh in-memory `appendBounded('abcd','discarded',4)` returned `"abcd"` without a truncation marker.
- **status:** Open
- **kind:** reproduced

Apply bounded capture consistently and track truncation separately from retained text. Provide bounded snapshot transfer with a stable snapshot watermark. Delta-event pagination itself is improved.

### CDX-014 — Evidence is still insufficiently tied to the tested source and exact run

- **source:** codex
- **SHA:** `7b28fdd19fdccfb81d1c9057c6323da3cde945ed`
- **severity:** Medium
- **category:** test-quality / provenance
- **requirement:** `03-delivery.md` and `04-acceptance.md`: exact source revision, commands, environment, and evidence parity
- **location:** `spikes/m0/SP-01/report.md:25`; `spikes/m0/SP-05/report.md:27`; `spikes/m0/SP-03/run-probes.mjs:142`
- **expected:** Test claims must identify their source snapshot and point to matching retained raw output, with exact sanitized arguments.
- **observed:** Reworked reports name a branch without a tested-source SHA/hash manifest. SP-01 claims five unit tests passed but its raw directory contains no corresponding unit-test transcript. SP-05’s crash row attributes the whole-suite result to the single-test log. CLI command displays still contain `...`.
- **evidence:** SP-05 report says `5 passed` in `8.45s` while `raw/crash-recovery.log` records **1 passed, 4 filtered out, 5.86s**; the five-test result is in `raw/test-output.log`. SP-01 lifecycle PID/cursor values now match their logs, resolving that portion of the original finding.
- **status:** Open
- **kind:** reproduced

Record a run manifest with source SHA plus dirty-state/source hashes where necessary, exact sanitized arguments, versions, timestamps, and evidence identifiers. Preserve the missing unit-test output and correct report links/results.

## 5. Gate Recommendation

**`REWORK_REQUIRED`**

The two High findings block approval:

1. **CDX-006:** security capability classification can report enforcement without an attempted protected operation.
2. **CDX-016:** backup can return success despite missing referenced artifact bytes.

The reproduced Windows classifier regression also prevents accepting the current reproducibility claim. Resolve the remaining Medium findings or obtain explicit, scoped exceptions consistent with the delivery gate.

After rework, independently verify a new pinned SHA, including classifier negative cases and CRLF handling, incomplete-blob backup failure, creation-time token protection, bounded capture/snapshot behavior, and traceable test evidence.

SP-02 macOS and native shortcut verification remain **Blocked / Incomplete**. This review does not approve the ADRs or authorize progression to M1.