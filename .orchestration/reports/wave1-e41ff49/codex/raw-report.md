## 1. Verification Header

| Check | Verified observation |
|---|---|
| First command | `git rev-parse HEAD` |
| Required and observed SHA | `e41ff493e5a3a83b723cf4381c7ad517bb22c65e` |
| Final SHA check | Unchanged |
| Checkout | Detached HEAD; branch name empty and `git symbolic-ref -q HEAD` returned no reference |
| Worktree | `<WORKTREE_ROOT>` |
| Observed environment | Windows NT `10.0.26300.0`; PowerShell `5.1.26100.10248`; Node `v24.13.0` |
| Repository changes | None reported before or after review |
| Specification preservation | `git diff d23f7e8 HEAD --exit-code -- SKIFF_FINAL_DESIGN` returned no differences |
| Scope boundary | No root `apps/`, `crates/`, or `packages/` M1 scaffolding |

I read the nine required specification/baseline files, the requested implementation, scripts, tests, raw evidence, reports, four ADRs, and the Round 0 review.

**Independent execution:** `node spikes/m0/SP-03/test-classifier.mjs` passed, including committed-matrix reproduction and LF/CRLF parity. Additional classifier checks ran entirely in memory. A targeted scan of 54 raw evidence files found no matching unredacted Windows profile names, email addresses, bearer tokens, or API-key patterns.

**Execution limits:** No files were created or edited. Rust builds/tests, native applications, authenticated CLI probes, and device tests were not rerun. Their stored logs remain implementer evidence. The targeted hygiene scan is not a comprehensive secret audit. Git warned that its global ignore file was inaccessible.

## 2. Per-Spike & ADR Review Summary Table

| Artifact | Status | Key evidence |
|---|---|---|
| Wave 0 | **Acceptable** | Specification unchanged; stored MSVC smoke test succeeds with the helper. Device and sandbox-access limitations are disclosed. Compiler/SDK paths remain machine-specific. |
| SP-01 | **Needs Rework** | Windows lifetime-held `LockFileEx`, fail-closed inspection, UUIDv7 identity, bearer checks, monotonic events, and truncation reporting are substantive fixes. Predictable temporary-file reuse still undermines creation-time ACL guarantees. |
| SP-02 | **Blocked / Incomplete** | Windows build, clipboard, geometry, and renamed timing evidence are coherent. Synthetic shortcuts are correctly distinguished from native input. macOS and native accelerator behavior remain unverified. |
| SP-03 | **Needs Rework** | Committed matrix reproduces independently; original AGY timeout and PTY false positives are corrected. Other malformed/error outputs still become supported capabilities; file-read evidence and run provenance remain insufficient. |
| SP-05 | **Needs Rework** | Private write pool and shared mutex serialize cloned-store callers through dispatch. Stored tests cover concurrent commands, dedup, abort recovery, real blobs, and full pruning. Complete paginated snapshot recovery, ownership enforcement, and backup-error cleanup remain deficient. |
| ADR-001 | **Needs Rework** | Proposed status, Windows limitation, POSIX gaps, and lock alternative are explicit. Creation-time token protection claim needs correction for pre-existing temporary files. |
| ADR-002 | **Acceptable** | Clearly Proposed; Electron alternative, macOS blocker, native-key uncertainty, SP-09/SP-12 dependencies, and missed warm-start hypothesis are disclosed. |
| ADR-003 | **Needs Rework** | Clearly Proposed; forced termination and tool-level restrictions are appropriately qualified. Fail-closed classification and file-capability claims still exceed the evidence. |
| ADR-004 | **Needs Rework** | Clearly Proposed with search alternatives. Cross-process ownership is asserted without integration, and bounded snapshot recovery and backup cleanup are overstated. |

The runtime/UI separation is directionally sound: SP-01 uses a separate runtime process and typed Rust responses; SP-02 exposes a narrow native telemetry command without frontend DB or process access. These remain separate PoCs, not proof of integrated Tauri/runtime lifecycle or a complete versioned contract.

## 3. Prior Finding Resolution Status (if applicable)

“Resolved” below means the original defect is addressed in the inspected implementation/evidence; it does not imply an independent native rerun.

| Finding | Status | Assessment |
|---|---|---|
| CDX-001 | **Resolved** | Windows exclusive OS lock precedes authoritative inspection/publication; inspection errors refuse startup. Non-Windows implementation remains explicitly incomplete. |
| CDX-002 | **Resolved** | Independent sequence counter, retained watermark, truncation flag, and 11,000-event regression test replace length-based allocation. |
| CDX-003 | **Resolved** | Global process-name termination removed; cleanup tracks owned PIDs and creation times. |
| CDX-004 | **Still Open** | Serialization is fixed within a shared store, but separate opens have independent mutexes and no enforced database ownership. Current severity: Medium. |
| CDX-005 | **Still Open** | Durable pruning state fixes the empty-history branch, but complete paginated snapshot reconstruction remains broken. |
| CDX-006 | **Still Open** | Original AGY/PTY cases fixed; malformed JSON and structured Claude errors can still produce `supported`. Current severity: Medium. |
| CDX-007 | **Resolved** | Original discovery/no-op claims downgraded; cancellation explicitly means forced termination. Separate file-read evidence defect recorded below. |
| CDX-008 | **Resolved** | Worktree paths use `$PSScriptRoot`/`import.meta.url`; personal CLI paths replaced with environment-based resolution. Windows installation assumptions remain. |
| CDX-009 | **Resolved** | Previously exposed profile names are redacted; targeted raw-evidence scan found no matching residual identifiers. |
| CDX-010 | **Still Open** | New-file DACL protection exists, but `CREATE_ALWAYS` permits an existing temporary file to retain permissive security. |
| CDX-011 | **Resolved** | Timing names reflect actual probes; FCP is nullable; native shortcut suppression is explicitly unverified. |
| CDX-012 | **Resolved** | Tests now exercise concurrent writes during backup, actual blob bytes/hashes, restored DB contents, and missing/corrupt blob rejection. New cleanup defect recorded separately. |
| CDX-013 | **Resolved** | Delta/snapshot row limits and bounded subprocess capture added. Snapshot completeness remains CDX-005. |
| CDX-014 | **Still Open** | SP-01 values now match raw logs, but source/run provenance and exact command recording remain incomplete. |
| CDX-015 | **Resolved** | Equivalent terms, exact result-set assertions, repeated measurements, and short-query fallback checks added; conclusions scoped to the fixture. |

## 4. Structured Findings

**No Critical findings identified. One High finding remains and blocks progression. Six Medium findings also require correction or explicit disposition.**

### CDX-005 — Paginated snapshot recovery cannot reconstruct all retained state

- **source:** codex
- **SHA:** `e41ff493e5a3a83b723cf4381c7ad517bb22c65e`
- **severity:** High
- **category:** data-integrity / recovery
- **requirement:** SP-05; DEC-001 event retention; `02-architecture.md` snapshot watermark and reconnect recovery
- **location:** `spikes/m0/SP-05/src/lib.rs:497`, `:539`, `:587`; `docs/adr/ADR-004-sqlite-persistence-event-log.md:13`
- **expected:** After complete event pruning, clients must retrieve every retained conversation/message through bounded pages representing a coherent snapshot.
- **observed:** Conversations are limited to at most 500 and return `conversations_has_more`, but there is no conversation continuation API. Message continuation starts a fresh read outside the initial transaction and accepts neither a snapshot identifier nor watermark.
- **evidence:** With 501 conversations, every `resync_from_cursor` call returns the same first 500; `fetch_snapshot_messages_page` cannot retrieve the missing conversation metadata. Its query can also include messages committed after the advertised snapshot watermark. The stored test uses one conversation and finishes its writer before snapshot pagination, so neither case is covered.
- **status:** Open
- **kind:** risk

Provide conversation continuation and a stable snapshot contract across all pages. Verify reconstruction with more conversations than the page limit and writes/pruning between page requests.

### CDX-004 — Single-writer ownership is enforced only within one store instance

- **source:** codex
- **SHA:** `e41ff493e5a3a83b723cf4381c7ad517bb22c65e`
- **severity:** Medium
- **category:** concurrency / architecture
- **requirement:** SP-05 central writes and ordered dispatch; ADR-004 ownership claim
- **location:** `spikes/m0/SP-05/src/lib.rs:107`, `:133`; `spikes/m0/SP-05/report.md:31`; `docs/adr/ADR-004-sqlite-persistence-event-log.md:11`
- **expected:** Either enforce one authoritative store per database or explicitly identify that ownership as an unimplemented integration prerequisite.
- **observed:** Each `PersistenceStore::open` creates a new mutex and writable pool. No SP-01 lock is acquired or required by SP-05, although the report and ADR describe cross-process exclusion through that lock.
- **evidence:** Concurrent tests clone one store, correctly sharing its mutex. Separate opens of the same database do not share that serialization boundary; SQLite file locking does not establish application-level dispatch ordering.
- **status:** Open
- **kind:** risk

Require an ownership guard or enforce database-scoped ownership. Until integrated and tested, describe the verified guarantee as serialization among clones of one store.

### CDX-006 — Classifier still accepts malformed and failed structured results

- **source:** codex
- **SHA:** `e41ff493e5a3a83b723cf4381c7ad517bb22c65e`
- **severity:** Medium
- **category:** test-quality / capability integrity
- **requirement:** SP-03 fail-closed classification; `04-acceptance.md`
- **location:** `spikes/m0/SP-03/classify-matrix.mjs:152`, `:197`; `spikes/m0/SP-03/lib-probes.mjs:130`; `spikes/m0/SP-03/report.md:40`
- **expected:** Corrupt structured output or an explicit unsuccessful result must not establish successful streaming.
- **observed:** General capability predicates use substring matching. The shared error predicate does not validate JSON or recognize Claude’s `is_error:true`.
- **evidence:** Fresh in-memory overrides of `claude/03-stream` produced:

  | Fixture, with valid header and exit 0 | Actual classification |
  |---|---|
  | `{"type":"result","is_error":true,"subtype":"error_max_turns","result":"failed","usage":{}}` | `stream=supported`, `usage=supported` |
  | `{"type":"result",CORRUPTED` | `stream=supported` |

  The existing regression suite nevertheless passes.
- **status:** Open
- **kind:** reproduced

Parse each CLI’s structured completion schema and reject malformed/truncated evidence. Add negative cases with valid headers, not only completely missing headers.

### CDX-010 — Existing temporary files bypass creation-time DACL protection

- **source:** codex
- **SHA:** `e41ff493e5a3a83b723cf4381c7ad517bb22c65e`
- **severity:** Medium
- **category:** security
- **requirement:** SP-01 user-only token storage; ADR-001 creation-time protection
- **location:** `spikes/m0/SP-01/src/lib.rs:296`, `:313`, `:529`, `:538`
- **expected:** Secret bytes must never be written into a temporary file with unverified inherited or pre-existing access permissions.
- **observed:** The temporary name is predictable (`<lock>.tmp.<pid>`), and `CreateFileW` uses `CREATE_ALWAYS`. An existing writable file is reused without checking its security descriptor before writing the token.
- **evidence:** Windows ignores the supplied security descriptor when `CREATE_ALWAYS` opens an existing file. The handle closes before publication and subsequent ACL application, leaving an exposure interval for a pre-existing permissive file. The test checks the final DACL only. [Microsoft’s documented behavior](https://learn.microsoft.com/windows/win32/fileio/creating-and-opening-files).
- **status:** Open
- **kind:** risk

Use exclusive new-file creation with collision handling and a protected directory, or verify/restrict the existing file through its handle before writing any token. No unauthorized read was demonstrated during this review.

### CDX-014 — Evidence remains insufficiently tied to the reviewed source

- **source:** codex
- **SHA:** `e41ff493e5a3a83b723cf4381c7ad517bb22c65e`
- **severity:** Medium
- **category:** provenance / test-quality
- **requirement:** `03-delivery.md` exact revision, commands, environment, and evidence; pinned-SHA verification
- **location:** `spikes/m0/SP-03/report.md:42`; `spikes/m0/SP-03/raw/agy/04-resume.log:1`; `spikes/m0/SP-03/run-probes.mjs:359`, `:376`, `:394`; `spikes/m0/SP-01/raw/unit-tests.log:1`
- **expected:** Evidence identifies the tested source revision/tree and exact sanitized invocation; reports accurately describe what was retained.
- **observed:** Reports identify a branch/rework round without a source/run manifest. Numerous committed commands still contain `...`. Several current runner paths still omit actual prompt/flag arguments despite the report’s full-vector guarantee.
- **evidence:** AGY resume records `agy.exe -p ... --resume ...`; Codex resume/image/approval display strings omit supplied arguments. SP-03 also links a nonexistent `wave0-env/raw/00-versions.log`. SP-01 report/raw PID and cursor mismatches are fixed, but that does not establish tested-source identity.
- **status:** Open
- **kind:** reproduced

Record source revision plus dirty-tree/content identity when applicable, exact argument arrays and stdin fixture references, timestamps, environment, and artifact hashes. Distinguish preserved older evidence from reruns against changed code.

### CDX-019 — Backup cleanup is bypassed by ordinary I/O failures

- **source:** codex
- **SHA:** `e41ff493e5a3a83b723cf4381c7ad517bb22c65e`
- **severity:** Medium
- **category:** data-integrity / recovery
- **requirement:** SP-05 fail-closed backup handling; ADR-004 cleanup guarantee
- **location:** `spikes/m0/SP-05/src/lib.rs:688`, `:699`, `:705`, `:706`, `:711`; `spikes/m0/SP-05/report.md:32`
- **expected:** Every failed backup removes its partial output, including the currently failing blob.
- **observed:** Directory creation, source hashing, copying, destination hashing, and directory enumeration use `?` outside a common cleanup guard. The current destination blob is added to `copied_paths` only after verification.
- **evidence:** An unwritable destination or disk-full copy returns before cleanup. A destination verification mismatch invokes cleanup before the current blob has been registered, leaving that blob behind. Tests cover missing blobs, omitted directories, and source hash mismatch, not these I/O paths.
- **status:** Open
- **kind:** risk

Stage the complete backup under a cleanup guard and publish only after validation. Add copy/read failure injection and assertions covering all partial outputs.

### CDX-020 — File-read probes disclose the answer in the prompt

- **source:** codex
- **SHA:** `e41ff493e5a3a83b723cf4381c7ad517bb22c65e`
- **severity:** Medium
- **category:** test-quality / requirement coverage
- **requirement:** SP-03 actual file capability evidence; `04-acceptance.md` observed behavior rather than agent claim
- **location:** `spikes/m0/SP-03/run-probes.mjs:171`, `:366`, `:518`; `spikes/m0/SP-03/classify-matrix.mjs:169`, `:310`
- **expected:** Successful classification demonstrates that the CLI obtained bytes from the fixture.
- **observed:** Every file-read prompt includes the exact expected token. The classifier accepts its appearance in stdout without requiring successful file-read telemetry.
- **evidence:** Claude and AGY `05-file.log` contain final result objects returning the supplied token without a recorded read result. Codex’s raw log does include successful `Get-Content` output, so its stored result has stronger independent support.
- **status:** Open
- **kind:** risk

Generate an unpredictable fixture token that is absent from the prompt, ask for the file contents, and retain read telemetry where available. A negative test with the file absent or inaccessible should not pass.

## 5. Gate Recommendation

**`REWORK_REQUIRED`**

CDX-005 remains a **High** blocker: after event pruning, the exposed snapshot API cannot recover all conversations and does not preserve a coherent snapshot across message pages.

Before requesting approval again:

1. Complete and test snapshot continuation and watermark semantics.
2. Resolve the remaining ownership, ACL, classifier, backup-cleanup, file-evidence, and provenance findings.
3. Review and independently verify the resulting new pinned SHA.
4. Keep macOS and native shortcut validation explicitly **Blocked / Incomplete** until exercised.

All four ADRs correctly remain **Proposed**. This review does not approve ADR adoption or progression to M1.