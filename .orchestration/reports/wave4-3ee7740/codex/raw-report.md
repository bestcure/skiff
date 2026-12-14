**Verification: `HEAD == 3ee7740903cc21a3ded53c5f3c43197d063a40d1` — PASS**

- `git diff main -- SKIFF_FINAL_DESIGN`: empty.
- SP-13: unchanged across Wave 4 (`ff1e44b..HEAD`); `REWORK_REQUIRED` remains explicitly retained.
- Root M1 directories (`apps/`, `crates/`, `packages/`): **0**.
- ADR-014: **Proposed**.
- Worktree remains clean; no repository files created or edited.

**Findings closure table**

| Prior finding | Result | Evidence / qualification |
|---|---|---|
| `CDX-W4R2-001` | **Partial** | Both WSS paths prioritize revocation/shutdown with `biased;` and watch checks. Close/send deadlines are 50/25/250 ms. Test does not establish actual backpressure; see R3-002. |
| `CDX-W4R2-002` | **Partial** | Sessions register shutdown watches and completion senders; Hyper connections drain first. Session waits occur **inside the beginning of** `cleanup_resources`, before resource teardown, with ignored 500 ms timeouts. Open-WSS Close/EOF assertion exists; shutdown duration is not measured. |
| `CDX-W4R2-003` | **Closed** | Structured JSON tuple digest and separate kind/hash comparison present. Colon-collision regression asserts `409 Conflict`. |
| `CDX-W4R2-004` | **Closed** | Both HTTP and WSS apply the floor predicate to `since=0`; both paths have assertions. |
| `CDX-W4R2-005` | **Closed, inspected evidence** | 560-event broadcast flood asserts `snapshot_required`; revocation/shutdown panic on WS errors; explicit directory nonexistence assertion present. |
| `CDX-W4R2-006` | **Open** | Requested masking expressions exist and `bash -n` passes, but the Python input wiring discards log input. |
| `CLD-W4R2-001`–`004` | **Requested checks verified collectively** | Runbook specifies the TMPDIR path and no SP-13 log; PTY connection sets `busy_timeout=2000`; revocation emits `lease_changed` with NULL controller; report metrics exactly match JSON and committed log: **0.129 ms / 24 µs**. Original individual ID descriptions were unavailable, so precise per-ID attribution is unverified. |
| `CLD-W4R2-005` | **Closed** | Ctrl+C invokes `host.shutdown().await`. |
| `CLD-W4R2-006` | **Unverified mapping** | Original finding text unavailable. If this refers to collector masking, it remains open under R3-001. |
| `CLD-W4R2-007` | **Unverified** | No original finding definition found or supplied. |
| `CLD-W4R2-008` | **Unverified** | No original finding definition found or supplied. |

**Structured residual findings**

**`CDX-W4R3-001` — BLOCKING — Sanitizer consumes Python source instead of log input**

- **Location:** [run-macbook-wave4.sh:35](<WORKTREE>/spikes/m0/SP-14/kit/run-macbook-wave4.sh:35)
- **Defect:** `python3 - ... <<'PY'` assigns stdin to the Python source heredoc. Consequently, `sys.stdin.read()` sees EOF; piped prerequisites and redirected test logs never reach the masking code.
- **Impact:** Empty collected logs and lost verification evidence; the prerequisite pipeline may also fail through broken-pipe handling.
- **Required correction:** Supply Python source separately from log stdin, then exercise the actual shell function with nonempty fixtures covering every required mask and preservation of `110.2.3.4`.

**`CDX-W4R3-002` — BLOCKING — Backpressure cancellation regression is not demonstrated**

- **Location:** [cross_device_tests.rs:636](<WORKTREE>/spikes/m0/SP-14/tests/cross_device_tests.rs:636)
- **Defect:** Eight small, sequential commands against an already-connected socket do not force a pending send or exercise initial backlog delivery. They can fit entirely in transport buffers.
- **Impact:** The test can pass without exercising cancellation of a blocked send. Its `<1s` measurement covers the revoke HTTP response, followed by a separate one-second Close/EOF allowance.
- **Required correction:** Deterministically establish blocked sending/backlog delivery, revoke without prior draining, and assert the intended end-to-end deadline.

**`CDX-W4R3-003` — NON-BLOCKING — Shutdown completion guarantee is weaker than claimed**

- **Locations:** [lib.rs:606](<WORKTREE>/spikes/m0/SP-14/src/lib.rs:606), [cross_device_tests.rs:759](<WORKTREE>/spikes/m0/SP-14/tests/cross_device_tests.rs:759)
- Session completion timeouts are ignored before teardown; no task handle enforces termination on timeout. The test starts its one-second deadline only after `shutdown().await` returns.
- Handle incomplete sessions explicitly and measure shutdown plus observed closure under one deadline.

Validation was read-only inspection plus successful `bash -n`. The committed Windows log reports **2/2 passing tests**; I did not independently rerun Cargo tests or physical-device checks.

**Gate Recommendation: `REWORK_REQUIRED`**