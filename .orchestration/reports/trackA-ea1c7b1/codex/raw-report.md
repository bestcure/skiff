**1. Verification header**

- **HEAD verified:** `ea1c7b1f814615f7aee38b1622bfd01ebf68693d`
- **Comparison base:** `4a2e999231486baea66951f8f100bb0b2e5e7572`
- **Environment:** Windows `10.0.26300.0`, x64; PowerShell `5.1.26100.10248`; Node `v24.13.0`; Cargo `1.100.1`.
- Read the specification baselines under `SKIFF_FINAL_DESIGN/`. Its diff against the base is **empty**.
- No repository files created or edited. Review remained within Track A and its direct regression surface.

Fresh execution passed:
- `node spikes/m0/SP-03/test-classifier.mjs`
- `node spikes/m0/generate-provenance.mjs --verify` — **50 sources, 54 raw files**, matching hashes.
- Targeted `git diff --check`.

Rust tests were **inspected, not rerun** in this read-only review. Committed evidence reports 12 passing tests; this is not independent execution evidence.

**2. Track A finding resolution**

Paths below are relative to the worktree.

| Finding | Resolution | Exact location and evidence |
|---|---|---|
| **CDX-021** | **Resolved — Windows scope** | `SP-05/src/lib.rs:30` canonicalizes the store and opens its lock with `share_mode(0)`. At `:1294`, acquisition precedes `PublishCleanupGuard`, so cleanup runs before unlock. Existing blobs are reused without deletion registration. `SP-05/tests/persistence_tests.rs:903` exercises competing publication/failure and verifies both completed backups; `:1034` checks cross-process junction/`..` exclusion, abort recovery, and a subsequent backup. Recorded passes: `SP-05/raw/test-output.log:34`, `:37`. |
| **CDX-024** | **Resolved** | `SP-05/src/lib.rs:1286` syncs the checkpoint immediately before abort; `SP-05/src/main.rs:58` exits **42** on premature return. Positive checkpoint/content/non-42 assertions at `SP-05/tests/persistence_tests.rs:846`; negative existing-destination case at `:868` requires 42 and no checkpoint. Recorded pass: `SP-05/raw/test-output.log:36`. |
| **CDX-006** | **Still Open** | Structural checks improved at `SP-03/classify-matrix.mjs:48`, `:76`, `:96`, and committed tests pass. However, fresh in-memory probes reproduced three remaining false positives, detailed below. |
| **CDX-014** | **Resolved with disclosed historical limitations** | `SP-03/run-probes.mjs:220`, `:229`, `:258` share the actual argument array with `formatCmd()` and record the stdin hash. `SP-03/report.md:47` and `provenance-manifest.json:6` explicitly disclose abbreviated historical captures. Hash verification passed. Historical omissions remain omissions; they are not represented as reconstructed executions. |
| **CLD-021** | **Resolved** | `SP-03/lib-probes.mjs:58` applies the init allowlist and non-fixture MCP-name redaction; tests at `SP-03/test-classifier.mjs:284`. Fresh scan of **all 37 raw logs** found none of the specified personal metadata fields, and every log was sanitizer-idempotent. Generic warning lines remain with `<REDACTED_USER_MCP>`; personal server names are removed. |

For CDX-021, mixed-case exclusion and external-kill release follow from the Windows file-handle mechanism, but the committed test explicitly exercises **junction/`..` aliases and abort**, not separate mixed-case or external-kill cases. Non-Windows locking remains the disclosed in-process stub.

**3. Direct regression assessment**

| Surface | Assessment | Reason |
|---|---|---|
| SP-05 | **Acceptable** | Publication and cleanup ownership address the original race; checkpoint tests distinguish intended abort from early failure. Windows-only qualification applies. |
| SP-03 | **Needs Rework** | CDX-006 still permits failed or incomplete evidence to establish support. |
| ADR-003 | **Needs Rework** | `docs/adr/ADR-003-agent-cli-adapters.md:9` claims fail-closed structural/termination validation more broadly than the implementation supports. |
| ADR-004 | **Acceptable** | `docs/adr/ADR-004-sqlite-persistence-event-log.md:14` describes the implemented Windows serialization approach. |
| `provenance-manifest.json` | **Acceptable** | Hashes reproduce; historical limitations and sanitized evidence are identified. |

`SKIFF_FINAL_DESIGN/`: **empty diff confirmed**. Excluded spikes and ADRs were not re-reviewed.

**4. Structured blocking finding**

**CDX-006 — Failed or incomplete evidence can still produce support**

- **Source / candidate:** Codex / `ea1c7b1f814615f7aee38b1622bfd01ebf68693d`
- **Severity:** Medium
- **Category:** Capability integrity / verification reliability
- **Status:** Still Open
- **Evidence type:** Reproduced through in-memory inputs to the actual classifier; no files changed.
- **Requirement:** Fail-closed, operation-specific evidence; incomplete/error outcomes must not count as passes.

| Reproduced input | Actual result | Defect location |
|---|---|---|
| Completed MCP item with `error: null`, but `result.isError: true`; error text and agent explanation both contain `SKIFF_MCP_ECHO:PING42` | `codex.mcp = supported` | [classify-matrix.mjs:82](<WORKTREE_ROOT>/spikes/m0/SP-03/classify-matrix.mjs:82): searches serialized result text without rejecting tool-level failure. |
| Nonzero cancellation log containing terminal `turn.failed` and `killedAtMs=150` | `codex.cancel = supported` | [classify-matrix.mjs:110](<WORKTREE_ROOT>/spikes/m0/SP-03/classify-matrix.mjs:110): rejects `turn.completed`, but accepts terminal failure as termination evidence. |
| AGY `ACTIVE` step lacking `step_index`, followed by final successful `result` | `kind = ok` | [classify-matrix.mjs:55](<WORKTREE_ROOT>/spikes/m0/SP-03/classify-matrix.mjs:55): silently skips malformed step state. A missing-state step also returns `ok`. |

Cancellation evidence has an additional limitation: `run-probes.mjs:279`, `:436`, and `:627` suppress `taskkill` errors, so absence of logged kill errors does not prove successful process-tree termination.

**Concrete design alternatives:**

1. Define strict evidence contracts: validate MCP result success and fixture identity; reject malformed AGY steps; record kill outcome separately from attempt time and reject terminal failures as cancellation proof. Add the reproduced cases as negative tests.
2. Keep insufficient historical evidence classified as **unknown/error** until dedicated probes supply these contracts, and narrow ADR-003 accordingly.

**5. Targeted gate recommendation**

**`REWORK_REQUIRED`**

CDX-006 remains an unresolved Medium finding. The other four targeted findings are resolved within the qualifications above.