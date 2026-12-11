## 1. Verification Header

**Verified candidate:** `abd7f23eb4db8a357cadc08b76ab62e4e765296a`

| Check | Observed |
|---|---|
| First command | `git rev-parse HEAD` returned the required SHA |
| Final SHA check | Same SHA |
| Checkout state | Detached HEAD; `git branch --show-current` returned empty; `git symbolic-ref -q HEAD` exited 1 |
| Worktree | `<WORKTREE_ROOT>` |
| Environment | Windows NT `10.0.26300.0`, 64-bit OS; PowerShell `5.1.26100.10248` |
| Working-tree changes | None reported before or after review |
| Specification preservation | `git diff d23f7e8 HEAD -- SKIFF_FINAL_DESIGN` returned no differences |
| Scope layout | Root contains `.gitignore`, `SKIFF_FINAL_DESIGN`, `docs`, `scripts`, `spikes`; no M1 `apps/`, `crates/`, or `packages/` scaffolding |

I read all nine required specification/baseline files before reviewing the implementation, then inspected the requested source, scripts, tests, raw evidence, reports, and four ADRs.

This was a **read-only review**. I did not build, launch the spikes, run authenticated CLI probes, or modify files. Fresh checks consisted of repository inspection and in-memory evaluation of selected algorithms/classifier expressions. Existing test logs are implementer evidence, not independent test reruns. Windows CIM inventory was denied; the OS version above came from `.NET Environment.OSVersion`. Git also warned that the global ignore file was inaccessible.

## 2. Per-Spike & ADR Review Summary Table

| Artifact | Status | Key evidence |
|---|---|---|
| Wave 0 | **Acceptable** | Baseline preserved; compiler-helper log records successful compilation; unavailable device access is disclosed. MSVC/SDK paths remain machine-specific. |
| SP-01 | **Needs Rework** | Typed Rust responses, loopback binding, bearer checks, detach/reattach and stale-PID logs are present. Lock acquisition is not exclusive, event sequences repeat after trimming, and cleanup kills processes by name. |
| SP-02 | **Blocked / Incomplete** | Stored release build and clipboard/geometry evidence exist. macOS is explicitly blocked. Synthetic keyboard events do not establish native shortcut behavior; timing labels overstate what is measured. |
| SP-03 | **Needs Rework** | Useful auth/headless/stream/resume/file/image evidence exists. Capability generation can turn failures into support; several capability claims use help/no-op evidence. Personal username remains in logs. |
| SP-05 | **Needs Rework** | Atomic transaction and sequential dedup implementation are credible; stored logs report five passing tests, including `abort()`. Single-writer enforcement, full-prune recovery, consistent snapshots, and bounded replay remain deficient. |
| ADR-001 | **Needs Rework** | Clearly Proposed; transport alternatives and non-Windows limitations are explicit. Runtime-authority claims need qualification following SP-01 findings. User-only token permissions are required but not implemented. |
| ADR-002 | **Acceptable** | Clearly Proposed; Electron alternative, blocked macOS, SP-09/SP-12 dependencies, and missed warm-start hypothesis are disclosed. Acceptance applies to its conditional candidate status, not platform validation. |
| ADR-003 | **Needs Rework** | Clearly Proposed and distinguishes Claude tool restrictions from OS isolation. Queue/cancellation claims exceed the recorded behavioral evidence; capability-generation defects undermine reproducibility. |
| ADR-004 | **Needs Rework** | Clearly Proposed with search alternative. The `MIN(host_seq)` retention proposal fails when all events are pruned; central-write and snapshot guarantees exceed implementation coverage. |

The architecture direction is consistent with the baseline: SP-01 separates runtime and client, and SP-02 exposes narrowly scoped native probe commands without frontend DB/process access. These remain separate PoCs; they do not demonstrate an integrated Tauri-to-runtime lifecycle or the complete versioned runtime contract.

## 3. Structured Findings

**No Critical findings identified. Six High findings block progression.**

For `reproduced` findings below, the evidence specifies whether reproduction concerns a read-only algorithm check or directly observable artifact inconsistency. It does not imply that the spike binaries were independently executed.

### CDX-001 — Lock publication does not establish exclusive runtime ownership

- **source:** `codex`
- **SHA:** `abd7f23eb4db8a357cadc08b76ab62e4e765296a`
- **severity:** High
- **category:** concurrency
- **requirement:** SP-01; `02-architecture.md` runtime authority
- **location:** `spikes/m0/SP-01/src/lib.rs:127`; `spikes/m0/SP-01/src/bin/runtime.rs:137`
- **expected:** Concurrent launches must acquire one exclusive ownership primitive. An indeterminate identity check must not authorize replacing a potentially live runtime.
- **observed:** Inspection and publication are separate operations. Publication removes an existing lock before renaming the temporary file. Inspection errors also remove the lock and continue. Two launches can both pass inspection, and a later publisher can replace the first runtime’s record.
- **evidence:** `if lock_path.exists() { let _ = fs::remove_file(lock_path); }`; error branch: `eprintln!("WARN: lock inspect error: {}", e);` followed by `remove_file`.
- **status:** Open
- **kind:** risk

Use a lifetime-held OS lock/mutex or equivalent exclusive mechanism, fail closed on identity-query errors, and verify ownership before cleanup. The sequential duplicate-launch test does not cover this race.

### CDX-002 — Buffer trimming repeats sequence numbers and permanently stalls catch-up

- **source:** `codex`
- **SHA:** `abd7f23eb4db8a357cadc08b76ab62e4e765296a`
- **severity:** High
- **category:** data-integrity
- **requirement:** SP-01; `02-architecture.md` ordered events and explicit truncation
- **location:** `spikes/m0/SP-01/src/bin/runtime.rs:244`
- **expected:** Event sequence numbers must increase independently of retained buffer length; expired cursors must receive an explicit gap/resync response.
- **observed:** Sequence allocation uses vector length. After length reaches 10,001, draining 1,000 entries makes the next sequence 9,002. Subsequent cycles never exceed 10,001. `/events` silently filters by `seq > after`.
- **evidence:** `let next_seq = (guard.len() as u64) + 1;` and `guard.drain(0..1000);`. Fresh in-memory evaluation of these operations returned: `ticks=11000 retained=9001 regressions=1 max_seq=10001 events_after_10001=0`.
- **status:** Open
- **kind:** reproduced

This reproduces the algorithm defect, not a running-binary test. Maintain an independent monotonic counter and expose the retained lower watermark.

### CDX-003 — Test cleanup can terminate unrelated runtimes

- **source:** `codex`
- **SHA:** `abd7f23eb4db8a357cadc08b76ab62e4e765296a`
- **severity:** High
- **category:** security
- **requirement:** SP-01; `02-architecture.md` process lifecycle safety
- **location:** `spikes/m0/SP-01/run-sp01.ps1:14`; `spikes/m0/SP-01/run-sp01.ps1:143`
- **expected:** Cleanup must target only processes owned by this test, with verified process identity.
- **observed:** Both initial cleanup and `finally` forcibly stop every accessible process named `runtime`, including other worktrees’ spikes or unrelated applications.
- **evidence:** `Get-Process -Name runtime -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue`
- **status:** Open
- **kind:** risk

Track spawned PIDs and OS creation times; do not use global process-name cleanup.

### CDX-004 — Persistence API does not enforce the claimed single-writer discipline

- **source:** `codex`
- **SHA:** `abd7f23eb4db8a357cadc08b76ab62e4e765296a`
- **severity:** High
- **category:** concurrency
- **requirement:** SP-05; `02-architecture.md` central writes and host ordering; ADR-004
- **location:** `spikes/m0/SP-05/src/lib.rs:175`; `spikes/m0/SP-05/src/lib.rs:273`
- **expected:** Concurrent commands must enter a serialized write path, preserve dedup behavior, and dispatch committed events in host order.
- **observed:** Any caller can begin a transaction on the multi-connection pool. Receipt lookup precedes mutation without a writer queue/mutex. Concurrent read-then-write transactions can conflict; independently resumed tasks can dispatch after commit out of sequence. The concurrency test has one writer executing 50 awaited calls sequentially.
- **evidence:** `let mut tx = pool.begin().await?;`; `tx.commit().await?;` followed by `sender.send(...)`. `tests/persistence_tests.rs:31` starts one writer loop. Nevertheless, `report.md:25` says “50 concurrent writes”.
- **status:** Open
- **kind:** risk

Add enforced serialization and concurrent-command/duplicate-command tests that assert both committed order and received order.

### CDX-005 — Fully pruned histories return an empty delta instead of requiring a snapshot

- **source:** `codex`
- **SHA:** `abd7f23eb4db8a357cadc08b76ab62e4e765296a`
- **severity:** High
- **category:** data-integrity
- **requirement:** SP-05; DEC-001 domain-event retention; ADR-004
- **location:** `spikes/m0/SP-05/src/lib.rs:348`; `spikes/m0/SP-05/src/lib.rs:359`; `docs/adr/ADR-004-sqlite-persistence-event-log.md:13`
- **expected:** Retention must preserve a durable high watermark/pruning boundary independently of surviving events. Stale clients must recover retained state after all old events expire.
- **observed:** Empty `events` yields `min_seq=0`, `max_seq=0`, so the snapshot condition is false even when messages remain. The result is `DeltaEvents` with `latest_seq=0` and no events. Backup watermark calculation has the same dependence on surviving rows.
- **evidence:** `COALESCE(MIN(host_seq), 0)` / `COALESCE(MAX(host_seq), 0)` and `if max_seq > 0 && requested_after_seq + 1 < min_seq`. Tests only delete an initial subset of events.
- **status:** Open
- **kind:** risk

Also, `SnapshotRequired` carries only a message count, not recoverable snapshot contents. Metadata and event reads occur in separate queries without a consistent read transaction. Test full pruning, concurrent writes/pruning, and actual snapshot-plus-delta reconstruction.

### CDX-006 — Reprobe generator converts recorded failures into supported capabilities

- **source:** `codex`
- **SHA:** `abd7f23eb4db8a357cadc08b76ab62e4e765296a`
- **severity:** High
- **category:** test-quality
- **requirement:** SP-03; `04-acceptance.md`; AC-SEC-01
- **location:** `spikes/m0/SP-03/run-reprobes.mjs:218`; `spikes/m0/SP-03/run-reprobes.mjs:258`
- **expected:** CLI errors, timeouts and non-TTY probes must remain Error/Unknown. Regenerating evidence must preserve those classifications.
- **observed:** AGY’s own `print_timeout` exits 3 while the wrapper records `TIMED_OUT: false`. The classifier considers absence of a created file sufficient for sandbox support. Claude’s piped timeout is explicitly classified as PTY support. The committed matrix has corrected Error/Unknown values that these predicates do not reproduce.
- **evidence:** `raw/agy/11-sandbox.log:2`: `EXIT_CODE: 3 ... TIMED_OUT: false`; line 5 contains `"status":"ERROR"` and `"finished_reason":"print_timeout"`. Fresh evaluation against stored logs returned `agy.sandbox=supported` and `claude.pty=supported`.
- **status:** Open
- **kind:** reproduced

Parse structured outcomes and require positive enforcement/behavioral evidence. Keep corrected classifications in the generator, with regression checks for these exact logs.

### CDX-007 — Several supported capability labels exceed the actual probes

- **source:** `codex`
- **SHA:** `abd7f23eb4db8a357cadc08b76ab62e4e765296a`
- **severity:** Medium
- **category:** spec-compliance
- **requirement:** SP-03; ADR-003; `04-acceptance.md`
- **location:** `spikes/m0/SP-03/run-probes.mjs:386`; `spikes/m0/SP-03/run-probes.mjs:517`; `spikes/m0/SP-03/run-probes.mjs:525`
- **expected:** Operational capability support must reflect exercised behavior, with discovery/configuration distinguished from execution.
- **observed:** Codex live input is inferred from `queue --help`; AGY MCP support from an empty registry listing; Codex/AGY approval support from prompts requesting no protected action. Cancellation probes kill after initial output size thresholds, before demonstrating model-output interruption.
- **evidence:** `raw/codex/09-live-input.log:1`: `COMMAND: codex queue --help`; `raw/agy/07-mcp.log:4`: `No MCP servers configured.`; `raw/codex/10-cancel.log:5`–6 contain only thread/turn start events. Claude cancellation contains startup-hook events.
- **status:** Open
- **kind:** reproduced

Label these narrowly as discovery, configuration acceptance, or forced process termination. Exercise delivery, MCP invocation, approval decisions, and cancellation during actual output before claiming broader support.

### CDX-008 — Harnesses escape the selected worktree through hardcoded paths

- **source:** `codex`
- **SHA:** `abd7f23eb4db8a357cadc08b76ab62e4e765296a`
- **severity:** Medium
- **category:** portability
- **requirement:** SP-01; SP-03; pinned-worktree verification
- **location:** `spikes/m0/SP-01/run-sp01.ps1:2`; `spikes/m0/SP-03/setup-fixture.ps1:2`; `spikes/m0/SP-03/run-probes.mjs:6`; `spikes/m0/SP-03/run-reprobes.mjs:6`
- **expected:** Executing a harness from the review checkout must use that checkout’s code, fixtures and outputs.
- **observed:** Paths target the original repository, regardless of script location. CLI paths additionally embed a specific user profile. In this worktree, the scripts would use another checkout’s binaries/files or fail.
- **evidence:** `$spRoot = "<REPO_ROOT>\spikes\m0\SP-01"` and `const SP03_DIR = "<REPO_ROOT>\\spikes\\m0\\SP-03";`.
- **status:** Open
- **kind:** risk

Resolve repository paths from the script location and discover/configure CLI executables. `scripts/env-msvc.ps1:3` also hardcodes one MSVC version and silently skips missing directories; validate or document its exact-machine limitation.

### CDX-009 — Redacted logs retain a personal username

- **source:** `codex`
- **SHA:** `abd7f23eb4db8a357cadc08b76ab62e4e765296a`
- **severity:** Medium
- **category:** security
- **requirement:** SP-03 raw-log hygiene; `02-architecture.md` diagnostics redaction
- **location:** `spikes/m0/SP-03/raw/claude/01-auth.log:9`; `spikes/m0/SP-03/run-probes.mjs:24`
- **expected:** Committed diagnostics must remove personal identifiers, including usernames embedded in filesystem paths.
- **observed:** Email and organization fields are redacted, but `projectsDirectory`, `configDirectory`, plugin/memory paths and command paths retain the personal Windows username.
- **evidence:** The auth log’s `projectsDirectory` is a `C:\Users\<personal-name>\.claude\projects` path; the redactor handles email/secret patterns and selected JSON keys, but not profile paths. The exact personal value is intentionally omitted here.
- **status:** Open
- **kind:** reproduced

Sanitize both ordinary and JSON-escaped paths. I did not identify an exposed bearer token or API key in the inspected evidence; that does not constitute a comprehensive secret-scan certification.

### CDX-010 — Bearer-token file permissions are assumed, not enforced

- **source:** `codex`
- **SHA:** `abd7f23eb4db8a357cadc08b76ab62e4e765296a`
- **severity:** Medium
- **category:** security
- **requirement:** SP-01; ADR-001 token-storage constraint
- **location:** `spikes/m0/SP-01/src/lib.rs:126`; `docs/adr/ADR-001-independent-runtime.md:20`
- **expected:** Token-bearing temporary and final files must have verified user-only access.
- **observed:** The record includes the bearer token and is written with ordinary inherited permissions. No ACL validation or restriction is applied. A permissive parent directory could expose control credentials, including access to `/shutdown`.
- **evidence:** `fs::write(&tmp_path, json)?;`; `RuntimeLockRecord` includes `pub auth_token: String`.
- **status:** Open
- **kind:** risk

Actual unauthorized access was not demonstrated. Enforce permissions at creation and test access denial; do not infer protection from loopback binding.

### CDX-011 — Desktop probes do not establish native shortcut or first-paint behavior

- **source:** `codex`
- **SHA:** `abd7f23eb4db8a357cadc08b76ab62e4e765296a`
- **severity:** Medium
- **category:** test-quality
- **requirement:** SP-02; `01-product-ux.md` platform shortcuts
- **location:** `spikes/m0/SP-02/src/App.tsx:59`; `spikes/m0/SP-02/src/App.tsx:87`; `spikes/m0/SP-02/raw/shortcuts-matrix.md:10`
- **expected:** Native accelerator conflicts require real input. Performance measurements must name their actual start/end points.
- **observed:** The probe dispatches synthetic `KeyboardEvent`s directly to its own listener. This cannot prove suppression of native reload/find/print actions. `firstPaintMs` samples `performance.now()` after clipboard work in a requestAnimationFrame callback, or a timeout fallback. `domLoadedMs` is sampled inside a React effect.
- **evidence:** `window.dispatchEvent(ev);`; `const firstPaintMs = Math.round(performance.now() * 100) / 100;`. The matrix nevertheless says JS `preventDefault()` “blocks reload”; F5 is not among the generated candidates.
- **status:** Open
- **kind:** risk

Rename the timing metrics or instrument actual lifecycle/paint events. Keep native shortcut behavior unverified until exercised on Windows and macOS. The documented macOS blocker is honest and remains unresolved.

### CDX-012 — Backup evidence is narrower than the reported restore guarantees

- **source:** `codex`
- **SHA:** `abd7f23eb4db8a357cadc08b76ab62e4e765296a`
- **severity:** Medium
- **category:** test-quality
- **requirement:** SP-05; `02-architecture.md` online backup/restore
- **location:** `spikes/m0/SP-05/src/lib.rs:338`; `spikes/m0/SP-05/tests/persistence_tests.rs:252`; `spikes/m0/SP-05/report.md:35`
- **expected:** Evidence must distinguish a consistent database copy from validated backup/restore policy, artifact preservation and secret exclusion.
- **observed:** `secrets_excluded` is a constant. The test asserts that constant, opens the copied DB, and counts messages. Artifact references use a synthetic string without backing blob restoration. Backup starts after fixture writes complete, so concurrent-write backup behavior is not exercised.
- **evidence:** `secrets_excluded: true`; `assert!(manifest.secrets_excluded);`; `artifact_sha256: Some("abc123sha".to_string())`.
- **status:** Open
- **kind:** risk

The DB-copy experiment is useful. Limit its claims, and separately verify concurrent-write consistency, manifest/hash validation and any claimed artifact/restore behavior. Full product restore policies can remain future work if explicitly identified as untested.

### CDX-013 — Replay and probe output are not bounded by bytes or page size

- **source:** `codex`
- **SHA:** `abd7f23eb4db8a357cadc08b76ab62e4e765296a`
- **severity:** Medium
- **category:** performance
- **requirement:** SP-05; SP-03; `02-architecture.md` bounded resources
- **location:** `spikes/m0/SP-05/src/lib.rs:369`; `spikes/m0/SP-03/run-probes.mjs:50`
- **expected:** Replay and subprocess capture need explicit resource limits, with pagination/backpressure or visible truncation.
- **observed:** Resync fetches every matching event into memory. Probe stdout/stderr grow as strings without byte limits. Timeouts limit duration, not output volume.
- **evidence:** Event SQL has no `LIMIT` and uses `.fetch_all(pool)`; capture uses `stdout += d.toString("utf8")`.
- **status:** Open
- **kind:** risk

Bound replay pages and captured bytes. SP-01’s event count cap and SP-05’s bounded broadcast channels are useful, but they do not bound these paths.

### CDX-014 — Reports and raw evidence lack consistent run provenance

- **source:** `codex`
- **SHA:** `abd7f23eb4db8a357cadc08b76ab62e4e765296a`
- **severity:** Medium
- **category:** test-quality
- **requirement:** SP-01; all M0 evidence; `03-delivery.md` exact revision/commands
- **location:** `spikes/m0/SP-01/report.md:26`; `spikes/m0/SP-01/raw/lifecycle.log:2`
- **expected:** Reports must summarize their linked run accurately, with source revision and reproducible commands.
- **observed:** The SP-01 report describes PID 19140 and cursor 16, while linked raw evidence records PID 28260 and cursor 23. Reports identify the base commit rather than the tested implementation revision; many CLI command records replace arguments with `...`.
- **evidence:** Report: `Started PID 19140`; raw lifecycle: `"pid":28260`; raw reattach: `LAST_SEQ=23`.
- **status:** Open
- **kind:** reproduced

Reconcile reports with stored runs and add a run manifest containing source revision, dirty-state/source hash where applicable, exact sanitized arguments, environment, timestamps and artifact identifiers.

### CDX-015 — Search benchmark supports a narrower conclusion than general recall/latency claims

- **source:** `codex`
- **SHA:** `abd7f23eb4db8a357cadc08b76ab62e4e765296a`
- **severity:** Low
- **category:** test-quality
- **requirement:** SP-05; ADR-004 search strategy
- **location:** `spikes/m0/SP-05/src/main.rs:145`; `spikes/m0/SP-05/src/main.rs:171`
- **expected:** Recall comparisons should use equivalent query semantics and result identities; latency characterization should distinguish repetitions from different queries.
- **observed:** Some FTS phrases are compared with shorter LIKE predicates, only hit counts are compared, and each query is measured once. Query errors become `-1` without failing the benchmark. Short-query fallback is proposed but not exercised.
- **evidence:** `("mixed_kr_en", "SQLite WAL", "SQLite")`; `.unwrap_or(-1)`; the corpus repeats eight templates across 5,000 rows.
- **status:** Open
- **kind:** risk

The evidence usefully demonstrates selected `unicode61` misses. Describe “100%” as matching counts on this fixture, and test equivalent result sets, short queries and repeated measurements before broader claims.

## 4. Gate Recommendation

**`REWORK_REQUIRED`**

The six High findings block approval of Wave 1 evidence. Priority rework is:

1. Establish exclusive runtime ownership and identity-safe cleanup.
2. Correct event sequencing and fully pruned-history recovery.
3. Enforce serialized persistence writes and ordered dispatch.
4. Make capability generation fail closed and reproducible from its evidence.
5. Correct unsupported claims, redact personal paths, and regenerate traceable reports.

After rework, review and independently verify a **new pinned SHA**, including concurrent launches/writes, buffer overflow, full pruning and classifier failure cases. SP-02 macOS verification remains **Blocked / Incomplete**.

All four ADRs correctly remain **Proposed**. This review does not authorize ADR approval or progression to M1.