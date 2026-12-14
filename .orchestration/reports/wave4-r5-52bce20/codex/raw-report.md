**Verification: `HEAD == 52bce208262ab1ec86b83096fade1463ddb2d968` — PASS**

- `git diff main -- SKIFF_FINAL_DESIGN` is empty.
- All 11 changed files since `022fe513a4a805619f986d7136d1262be74ef8e5` are under `spikes/m0/SP-14/`; no `apps/`, `crates/`, or `packages/` changes.
- ADR-014 remains **Proposed**.
- Repository unchanged. This review inspected source and committed evidence; tests were **not independently rerun**.

**Findings closure table**

| Finding | Result | Verification |
|---|---|---|
| CDX-W4R4-001 | CLOSED | Guarded `changed()` branches replaced with `wait_for`. `PrePollRevokeSink` triggers revocation during future construction and asserts `Revoked`, close called, and send future never polled within 250 ms versus a 10-second write timeout. |
| CDX-W4R4-002 | PARTIAL | Queue remains 64; subscription precedes DB read; cancellation-aware `reserve()` retains the pending message across incoming frames. Recorded test delivers sequences 1–270 with zero overflow. General ordering remains unproven and unsafe; see R5-001. |
| CDX-W4R4-003 | CLOSED | `Quote-Win32Arg` handles whitespace, embedded quotes, and trailing backslashes. Space/Korean-path launcher regression and passing log present. |
| CDX-W4R4-004 | CLOSED | Caller directory is preserved; cleanup targets a unique `skiff-run-*` directory after parent/name checks using `-LiteralPath`. “TCP endpoint” accurately describes the check. |
| CDX-W4R4-005 | CLOSED | Explicit `overflow_drops >= 1` assertion; stalled client retained through `host.shutdown()`. Committed log records one overflow. |
| CDX-W4R4-006 | CLOSED | `MISSING_TOOLS` populated in parent shell. Step 4b checks restricted-PATH results against JSON; passing log present. |
| CLD-W4R4-001 | PARTIAL | Same replay/order qualification as CDX-W4R4-002. |
| CLD-W4R4-002 | NOT VERIFIABLE BY ID | Original finding definition absent from supplied request and searched repository Markdown. |
| CLD-W4R4-003 | NOT VERIFIABLE BY ID | Original finding definition absent; cannot assign closure by inference. |
| CLD-W4R4-004 | NOT VERIFIABLE BY ID | Original finding definition absent; cannot assign closure by inference. |

CLD-W4R4-005 is also mentioned in the task heading without a finding definition.

**CDX-W4R5-001 — Core Capability Failure — BLOCKING**

**Live publication can violate the required contiguous sequence ordering.**

In [lib.rs:957](<WORKTREE>/spikes/m0/SP-14/src/lib.rs:957), command events are broadcast **after** `with_db` releases its mutex. `append_event` likewise releases the DB lock before broadcasting.

On the host’s multithreaded runtime, producer A can commit sequences 261–262, pause before publishing, and producer B can commit and publish 263–264 first. The [live consumer](<WORKTREE>/spikes/m0/SP-14/src/lib.rs:1461) forwards that arrival order. Its watermark filters replay overlap but does not enforce live ordering or advance after ordinary live delivery.

The new test uses a default single-threaded Tokio test runtime and sequential live requests, so its passing 1–270 result does not exercise this race.

**Required correction:** serialize committed event publication with sequence allocation, or deliver live events through an ordered DB-backed cursor. Add a deterministic concurrent-producer regression. Merely advancing the watermark would discard late lower sequences.

**CDX-W4R5-002 — Product Hardening — NON-BLOCKING**

**The 2,000-event threshold does not bound replay preparation.**

At [lib.rs:1357](<WORKTREE>/spikes/m0/SP-14/src/lib.rs:1357), the query reads and serializes the entire backlog before checking `evs.len() > MAX_WS_REPLAY_EVENTS`. Large histories therefore allocate unbounded replay data while holding the DB mutex before falling back to a snapshot.

Use a bounded query such as `LIMIT 2001` or a preliminary threshold check. The snapshot’s own size remains a separate consideration. No dedicated above-limit regression is present.

**Track B gate recommendation: `REWORK_REQUIRED`**

Resolve R5-001 before approving SP-14 Windows/package closure. Physical MacBook, iPhone, live Tailscale, and reboot validation remain explicitly **Blocked pending hardware**; the committed Windows evidence does not close those gates.