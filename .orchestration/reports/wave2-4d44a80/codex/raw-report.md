**Verification header**

- HEAD verified: `4d44a803fd550e3b60b648476b7d94797b49184f`.
- `git diff main -- SKIFF_FINAL_DESIGN`: empty; exit code `0`.
- M1 directories: `apps/`, `crates/`, `packages/` all absent.
- Remediation range reviewed: `639237b18142b8eef36203b04d74f3b8019341bf..4d44a803fd550e3b60b648476b7d94797b49184f`.
- Repository left unchanged. Wave 1 was not rerun.
- Verification comprised source/diff inspection, committed evidence review, and an independent in-memory scan of the SP-11 exported PNG. Build, integration, and browser suites were not rerun in this read-only review.

**Round 1 blocking dispositions**

The original Round 1 finding texts are not present in this checkout. Dispositions below use the supplied checklist; overlapping IDs remain open where their shared verification surface is incomplete.

| ID | Spike | Status | Evidence |
|---|---|---|---|
| CDX-W2-001 | SP-04 | STILL_OPEN | Kill/wait errors now propagate, but Job assignment errors are discarded and exited-parent cleanup is bypassed. See CDX-W2-011. |
| CDX-W2-002 | SP-04 | STILL_OPEN | Decoder helper passes split-Hangul test; snapshot integration still corrupts splits across calls and can misreport truncation. See 012/014. |
| CDX-W2-003 | SP-08 | RESOLVED | Relative candidates join `canon_root` before existence checks; expanded secret patterns implemented. |
| CDX-W2-004 | SP-08 | RESOLVED | Host-issued approval records reject unknown IDs, wrong actors, command/revision/target mismatches, expiry and replay; delegation/profile gates implemented. |
| CDX-W2-005 | SP-08 | RESOLVED | Suspended spawn → Job assignment → resume; handle checks and external-syscall limitations documented; real-agent L2/L3 explicitly unverified. |
| CDX-W2-006 | SP-10 | STILL_OPEN | Matched-sort measurements added, but strict merge-DAG order assertion is missing. See 013. |
| CDX-W2-007 | SP-10 | RESOLVED | `--force` only appended when requested; offline fetch helper returns errors with `GIT_TERMINAL_PROMPT=0`. |
| CDX-W2-008 | SP-09 | RESOLVED | Per-panel inactive ticks `6 → 10`, structural roundtrip, successful move IPC log and visible fallback lifecycle evidence. |
| CDX-W2-009 | SP-11 | RESOLVED | Full exported redaction rectangle independently scanned: `20,350` pixels, zero mismatches; artifact hash matches. |
| CDX-W2-010 | SP-11 | RESOLVED | Clean report: `expected=3`, `unexpected=0`; preserved deliberate failure: `unexpected=1`; DPR=2 clip evidence present. |
| CLD-W2-001 | SP-08 | RESOLVED | ACL/Docker evidence explicitly primitive-only; real-agent overall status is `Not Verified`. |
| CLD-W2-002 | SP-08 | RESOLVED | Hardlink/reparse/post-open checks, suspended Job launch, actor-bound approvals and unattended Custom denial present. |
| CLD-W2-003 | SP-10 | STILL_OPEN | License review explicitly flagged and force handling corrected, but shared strict benchmark-parity requirement remains incomplete. |
| CLD-W2-004 | SP-04 | STILL_OPEN | Startup/resize/output-only scope is honest; shared lifecycle and streaming/truncation requirements remain incomplete. |
| CLD-W2-005 | SP-11 | RESOLVED | Serialized bundle contains redacted PNG and separate annotation/feedback records; synthetic token absent; original PNG is not exported. |
| CLD-W2-006 | SP-09 | RESOLVED | IPC-only claims, Tauri unstable/pinning risk and macOS `Blocked` status documented consistently. |

**Per-spike and ADR verdicts**

All five ADRs remain **Proposed**. “Acceptable” below assesses the scoped evidence and proposal, not final stack approval.

| Spike / platform | Verdict | ADR | Verdict | Basis |
|---|---|---|---|---|
| SP-04 Windows | Needs Rework | ADR-005 | Needs Rework | Process-tree cleanup and streaming/truncation claims exceed implemented guarantees. |
| SP-08 Windows | Acceptable | ADR-006 | Acceptable | L1 primitives and policy gates supported; real-agent L2/L3 remains explicitly `Not Verified`. |
| SP-09 Windows | Acceptable | ADR-007 Windows scope | Acceptable | Committed IPC success evidence supports the narrowed claims. |
| SP-09 macOS | Blocked | ADR-007 macOS scope | Blocked | No macOS execution evidence; reproduction document retains the block. |
| SP-10 | Needs Rework | ADR-008 | Needs Rework | Strict merge-DAG parity assertion missing; cold terminology needs qualification. License approval remains pending. |
| SP-11 | Acceptable | ADR-009 | Acceptable | JSON reports, region dimensions and independently checked exported redaction agree. |

**New / remaining findings**

1. **CDX-W2-011 — [BLOCKING] SP-04 does not guarantee pane process-tree cleanup.**  
   [PTY host, line 197](/<WORKTREE_ROOT>/spikes/m0/SP-04/pty-host/src/lib.rs:197) starts the process before assigning its Job, then converts assignment failures to `None` with `.ok()`. A child can create descendants before assignment, or run without a Job after assignment failure. `kill_pane` can subsequently report success after terminating only the parent.

   Additionally, [line 423](/<WORKTREE_ROOT>/spikes/m0/SP-04/pty-host/src/lib.rs:423) returns before dropping the Job when the parent has exited. A surviving descendant can therefore remain running; the CLI probe treats `pane_already_exited` as successful tree termination without checking descendants.

   **Required:** fail closed on Job setup failure, establish containment before child execution, and clean up the Job even after parent exit. Add assignment-failure, immediate-grandchild and parent-exits-first coverage.

2. **CDX-W2-012 — [BLOCKING] Incremental UTF-8 state is lost between snapshots.**  
   [PTY host, line 365](/<WORKTREE_ROOT>/spikes/m0/SP-04/pty-host/src/lib.rs:365) creates fresh decoder state for each call and emits `U+FFFD` for an incomplete final sequence. If one snapshot ends with bytes `ED 95` and the next cursor-based snapshot contains `9C`, concatenated `text_tail` values cannot reconstruct `한`. The helper test only proves decoding with a persistent `pending` buffer.

   **Required:** preserve decoder continuity across cursor advances, or make raw-byte streaming with a persistent consumer decoder the explicit contract and narrow the text guarantee. Test two consecutive snapshots across one split character.

3. **CDX-W2-013 — [BLOCKING] Merge-DAG order parity is recorded but not enforced.**  
   [Benchmark, line 363](/<WORKTREE_ROOT>/spikes/m0/SP-10/src/main.rs:363) computes vector equality but asserts only set equality. A reordered 500-OID result can finish successfully and print the verification success message.

   The committed JSON currently records exact-order equality as true; the defect is the missing mandatory regression assertion, not evidence of a current mismatch.

   **Required:** assert full vector equality for the merge fixture before producing successful evidence.

4. **CDX-W2-014 — [BLOCKING] An oversized read can lose all buffered output without setting `truncated`.**  
   [PTY host, line 243](/<WORKTREE_ROOT>/spikes/m0/SP-04/pty-host/src/lib.rs:243) evicts whole chunks. With the tested 2-KiB capacity, a single 4-KiB read can evict itself and leave the deque empty. [Line 376](/<WORKTREE_ROOT>/spikes/m0/SP-04/pty-host/src/lib.rs:376) then reports both sequence bounds as zero and `truncated=false`, despite positive dropped bytes.

   **Required:** retain a bounded tail or maintain independent sequence/loss metadata. Cover the empty-buffer-after-overflow case.

5. **CDX-W2-015 — [NON-BLOCKING] “Cold” means first measured iteration, not controlled cold-cache execution.**  
   [Benchmark, line 27](/<WORKTREE_ROOT>/spikes/m0/SP-10/src/main.rs:27) labels iteration zero cold, although fixture generation and preceding benchmark groups have already accessed the repository. Commit-graph separation is explicit and useful.

   **Recommendation:** label these values “first iteration” and document cache/order conditions; retain warm measurements as scoped observations.

6. **CDX-W2-016 — [NON-BLOCKING] SP-09 move success can be reported before IPC succeeds.**  
   [App, line 120](/<WORKTREE_ROOT>/spikes/m0/SP-09/src/App.tsx:120) increments the counter before invoking the command and suppresses rejection. `childWebviewMoveOk` therefore measures attempted calls. The committed Rust log independently confirms success for this run, so the current evidence remains acceptable.

   **Recommendation:** increment a completion counter after fulfilled IPC and include failures in the probe result.

**Gate recommendation: `REWORK_REQUIRED`**

Resolve CDX-W2-011 through CDX-W2-014 and regenerate their targeted evidence. Preserve the explicit macOS block, real-agent L2/L3 `Not Verified` status, and pending license review.