**1. Verification header**

- `HEAD == 7efb57ce69d5d8d1e953319dccf78feb78d2d71f` — **PASS**.
- `git diff main -- SKIFF_FINAL_DESIGN` — **empty**.
- Round 1 → Round 2: **34 files changed**; `SP-08-security-probe` **untouched**.
- Worktree remains clean; no repository files created or edited.
- Zero tracked `apps/`, `crates/`, or `packages/` paths. ADR-010–013 remain **Proposed**.
- **No privacy leaks detected** in reviewed evidence and targeted scans of all 90 tracked files. This is not a fresh full-history gitleaks certification.

Review used source inspection, committed test/benchmark evidence, and a read-only Node reproduction. Rust and Playwright suites were **not independently rerun**.

**2. Prior findings disposition**

“CLOSED” below applies to the targeted Windows spike scope, preserving documented hardware and production limitations.

| Prior finding | Disposition | Verification |
|---|---|---|
| CDX-W3-001 | CLOSED | Full UUIDv4 IDs, collision rejection, token-hash cross-check, eight concurrent mixed-role pairings. |
| CDX-W3-002 | **OPEN** | Signature verification fixed; forged-handshake test has a false-positive path. R2-003. |
| CDX-W3-003 | CLOSED | Public-IP rejection and router-wide Funnel guard; physical-network limitations disclosed. |
| CDX-W3-004 | CLOSED | Initial/live sends and slow-writer delay race revocation; `<1s` assertion under `4000ms` delay; negative envelopes asserted. |
| CDX-W3-005 | **OPEN** | Pre-fetch persistence and transport-abort test added, but reconnect flush can delete unacknowledged drafts. R2-001. |
| CDX-W3-006 | CLOSED | Kernel-exclusive guard, six-process contention assertions, fail-closed access-denied handling. |
| CDX-W3-007 | **OPEN** | Single-read verification fixed; existing-target publication is not atomic. R2-002. |
| CDX-W3-008 | CLOSED | Separate UI child, killed transaction child, WAL rollback/reconciliation, retry eligibility `1 → 0`. |
| CDX-W3-009 | CLOSED | Concurrent flood/consumer/Critical lane, semaphore admission and tracked task completion implemented. |
| CDX-W3-010 | CLOSED | Separate PTY memory, in-process handler, actual HTTPS and delayed TCP forwarding measurements. |
| CDX-W3-011 | CLOSED | Native gix add/remove calls and dirty/clean assertions present. |
| CDX-W3-012 | CLOSED | Both 500-OID parity checks, consumed status-item error handling, expanded license inventory and corrected references. |
| CDX-W3-013 | CLOSED | Normative colors, safe approval text rendering, fixture selector, honest certificate/iPhone disclosures. |
| CLD-W3-001 | CLOSED | Targeted gix API remediation verified. |
| CLD-W3-002 | CLOSED | Targeted SP-12 remediation verified.* |
| CLD-W3-003 | CLOSED | Targeted SP-12 remediation verified.* |
| CLD-W3-004 | CLOSED | Targeted SP-12 remediation verified.* |
| CLD-W3-005 | CLOSED | Targeted SP-12 remediation verified.* |
| CLD-W3-006 | CLOSED | Targeted SP-12 remediation verified.* |
| CLD-W3-007 | CLOSED | Targeted gix documentation/license remediation verified. |
| CLD-W3-008 | **OPEN** | Original finding description unavailable. |
| CLD-W3-009 | **OPEN** | Original finding description unavailable. |
| CLD-W3-010 | **OPEN** | Original finding description unavailable. |
| CLD-W3-011 | CLOSED | Targeted mobile rendering/UI/disclosure remediation verified. |
| CLD-W3-012 | CLOSED | Targeted recovery remediation verified, subject to R2-002. |
| CLD-W3-013 | **OPEN** | Original finding description unavailable. |
| CLD-W3-014 | **OPEN** | Original finding description unavailable. |

\*The prompt groups CLD-W3-002–006 under SP-12; closure covers those listed mechanisms. Original Round 1 reports are absent from this worktree, so the five unspecified CLD findings cannot honestly be certified closed.

**3. Updated spike and ADR verdicts**

| Scope | Verdict | Qualification |
|---|---|---|
| SP-06 / ADR-010 | **Needs Rework** | Forged-handshake evidence must distinguish TLS rejection from WebSocket failure. |
| SP-07 / ADR-011 | **Needs Rework** | Reproduced persistent-draft loss. Physical iPhone remains **Blocked**. |
| SP-08-security-probe | **Acceptable** | Unchanged limited probe verdict. |
| Formal SP-08 | **Needs Rework** | `REWORK_REQUIRED`; real-agent L2/L3 **Not Verified**; unattended Autonomous/Custom **denied**. |
| SP-10-gix-probe | **Acceptable** | Provisional comparison only; no final engine/ADR approval. |
| SP-12 / ADR-012 | **Acceptable** | Scoped benchmark evidence, with R2-004 below. Targets remain unchanged. |
| SP-13 / ADR-013 | **Needs Rework** | Restore publication violates atomic-replacement claim. |
| Physical remote/Funnel, iPhone and macOS verification | **Blocked** | Existing hardware gates remain outstanding. |

SP-12’s committed log and JSON support `12/12` governor tasks joined, `3820/3820` soak tasks joined, separate child memory, and measured forwarding-proxy latency without synthetic arithmetic. Initial targets remain **50 MB / 200 MB / 1.5 s / 500 ms**.

**4. Residual / new structured findings**

**CDX-W3R2-001 — [BLOCKING] Reconnect flush deletes newly queued drafts**

- **Location:** [app.js:253](<WORKTREE>/spikes/m0/SP-07/public/app.js:253).
- **Observed:** `flushOfflineDrafts()` snapshots the queue, awaits network operations, then replaces storage with `remaining` derived exclusively from that old snapshot. A draft added during those awaits disappears without acknowledgment.
- **Evidence:** Read-only execution of the actual extracted function produced `sent:["A"], remaining:[], unacknowledged_B_lost:true`.
- **Required:** Remove acknowledged IDs from the latest queue; coordinate overlapping flushes. Test delayed A acknowledgment while newly submitted B fails transport and must remain persisted.

**CDX-W3R2-002 — [BLOCKING] Restore deletes the previous database before publication**

- **Location:** [lib.rs:434](<WORKTREE>/spikes/m0/SP-13/src/lib.rs:434).
- **Observed:** Existing `target_db` is removed before staging is renamed. A crash or rename failure leaves no target database, contradicting the report and ADR’s atomic-publication claim.
- **Additional concern:** The predictable staging pathname is reused, and its exclusive handle closes before SQLite opens it; concurrent restores are not serialized.
- **Required:** Preserve the previous database until successful atomic replacement, protect staging ownership throughout restore, and test existing-target replacement plus publication failure. Current tests restore only to a new destination.

**CDX-W3R2-003 — [BLOCKING] Forged-certificate test does not prove TLS rejection**

- **Location:** [remote_protocol_tests.rs:219](<WORKTREE>/spikes/m0/SP-06/tests/remote_protocol_tests.rs:219).
- **Observed:** The rogue server discards `accept()`’s result and closes the connection without serving a WebSocket upgrade. The assertion checks only whether `wss_connect()` fails.
- **Impact:** Even a verifier accepting the forged signature can pass this test because the subsequent WebSocket handshake fails.
- **Required:** Assert failure directly at `TlsConnector::connect`, identify signature-verification failure, and include a successful matching-key control. The provider delegation itself is correctly implemented.

**CDX-W3R2-004 — [NON-BLOCKING] Streaming benchmark measures offscreen append plus frame waits**

- **Location:** [bench.mjs:49](<WORKTREE>/spikes/m0/SP-12/browser-bench/bench.mjs:49).
- **Observed:** After scrolling to approximately row 6750, streaming samples append beyond row 10000 and redraw the unchanged visible slice. Double-rAF timing therefore does not demonstrate visible streamed-text paint latency.
- **Required:** Update a visible message or scroll to the appended content, assert the visible change, and describe double-rAF as a frame-based paint proxy rather than guaranteed compositor completion.
- **Disposition:** Does not invalidate the other scoped SP-12 measurements or change performance targets.

**5. Gate recommendation: `REWORK_REQUIRED`**

Resolve R2-001–003 and supply the missing Round 1 CLD descriptions before claiming complete findings closure. All ADRs remain **Proposed**, and existing hardware/security gates remain unchanged.