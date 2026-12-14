**Verification: `HEAD == e51b22057c3e506fccdcf065fae909be08c95132` — PASS**

- `git diff main -- SKIFF_FINAL_DESIGN` is empty.
- SP-13 is unchanged across Wave 4 (`ff1e44b..HEAD`); its `REWORK_REQUIRED` containment remains documented.
- No root `apps/`, `crates/`, or `packages/` directories exist.
- ADR-014 remains **Proposed**.
- Worktree remains clean. No files were created or edited.

This was a static review of source and committed evidence. I did not rerun Cargo tests or execute the MacBook kit.

**Findings closure table**

Grouped rows cover the related verification requirements supplied in the request.

| Finding IDs | Closure | Verification |
|---|---|---|
| CDX-W4-001; CLD-W4-002/011 | Closed in source | Leaf SHA-256 verification occurs inside `connect()` before HTTP credentials transmit. Requests reuse one HTTPS connection; warm RTT and ADE processing are separate fields. |
| CLD-W4-003/010 | Closed in source | Detached Wave 1/2 worktrees are implemented; referenced manifests exist in the respective branch trees. SP-13 is explicitly skipped as blocked. Physical execution remains unverified. |
| CDX-W4-002 | Partial | Authentication/subscription/recheck share the watcher mutex; backlog/live sends use cancellation. Backpressure still prevents guaranteed immediate termination: R2-001. |
| CDX-W4-003; CLD-W4-008 | Partial | Lookup, mutations, receipt insertion share one transaction; broadcasts follow commit. Ordinary payload conflicts return 409. Ambiguous fingerprint encoding remains: R2-003. |
| CDX-W4-004; CLD-W4-005 | Closed for terminal boundary | Lease acquisition, target revocation, and terminal authorization/write share `lease_op_lock`; revocation clears the controller record. |
| CDX-W4-005 | Partial | Approval snapshots, lag fallback, and browser snapshot handling exist. Cursor zero bypasses the required gap predicate: R2-004. |
| CDX-W4-006..008; CLD-W4-001/004/007/009 | Partial overall | Funnel checks, concurrent dedup, lease handoff, snapshot and restart assertions exist. Metrics match. Shutdown and test-evidence limitations remain: R2-002/005. Sanitization remains incomplete: R2-006. |
| CLD-W4-006 | Closed in documentation | Both hardware guides disclose certificate regeneration and re-trust after restart. |

The committed metrics JSON exactly matches the test-log metrics payload. Report values are **0.119 ms RTT** and **22 µs ADE**. The **50MB / 200MB / 1.5s / 500ms** targets and **24h / 72h** requirements remain unchanged. Physical MacBook, iPhone, Direct/DERP, and reboot verification remain **Blocked**.

**New/residual findings**

**CDX-W4R2-001 — BLOCKING — Revocation can stall on the same blocked socket**

Location: [lib.rs:1093](<WORKTREE>/spikes/m0/SP-14/src/lib.rs:1093)

When cancellation wins, `send_ws_cancellable` awaits `ws_tx.send(Close)` without a deadline. A non-reading peer that caused the original send to block can also block this close indefinitely. The outer revocation branch has the same problem. Additionally, unbiased `select!` can choose a ready data send when revocation is already pending.

**Required closure:** prioritize an already-observed revocation, bound best-effort Close delivery, and drop the transport on timeout. Test revocation during backpressured backlog/live delivery.

**CDX-W4R2-002 — BLOCKING — Shutdown does not own upgraded WebSocket sessions**

Locations: [lib.rs:1090](<WORKTREE>/spikes/m0/SP-14/src/lib.rs:1090), [lib.rs:1328](<WORKTREE>/spikes/m0/SP-14/src/lib.rs:1328)

The connection `JoinSet` tracks Hyper connection tasks, but `on_upgrade` sessions have no host-shutdown receiver or tracked completion handle. An idle authenticated WebSocket can survive `shutdown().await`, retaining its socket and `Arc<HostState>` after DB cleanup. HTTP handling also aborts connections rather than awaiting graceful drain.

The test closes its WebSockets before shutdown, so it cannot detect this.

**Required closure:** signal and await upgraded sessions as part of shutdown; verify Close/EOF with an authenticated socket deliberately left open.

**CDX-W4R2-003 — NON-BLOCKING — Different command fields can share a dedup fingerprint**

Location: [lib.rs:754](<WORKTREE>/spikes/m0/SP-14/src/lib.rs:754)

Hashing `kind + ":" + payload` is ambiguous. For the same command ID:

- Initial request: `kind="send_message"`, `payload="x:y"`.
- Retry: `kind="send_message:x"`, `payload="y"`.

Both hash identical bytes. The retry receives a duplicate receipt before kind validation, despite different fields.

**Required closure:** compare the stored kind separately or hash an unambiguous structured encoding; add a regression assertion.

**CDX-W4R2-004 — NON-BLOCKING — Cursor zero bypasses snapshot fallback**

Location: [lib.rs:1136](<WORKTREE>/spikes/m0/SP-14/src/lib.rs:1136)

Both HTTP and WSS require `since > 0` before checking the retained floor. Thus `since=0, floor=3` does not emit `snapshot_required`, although zero is below `floor - 1`. The test covers only `since=2`.

**Required closure:** apply the gap predicate to zero too, or explicitly establish and test a separate initial-sync contract.

**CDX-W4R2-005 — NON-BLOCKING — Assertions overstate close and cleanup evidence**

Location: [cross_device_tests.rs:610](<WORKTREE>/spikes/m0/SP-14/tests/cross_device_tests.rs:610)

The revocation assertion treats **any WebSocket error** as successful Close/EOF. Temporary-directory cleanup also ignores its final deletion failure, so passing tests do not establish the report’s “0 leftover temp folders” claim. No test forces broadcast lag.

**Required closure:** distinguish Close/EOF from unexpected errors, assert final cleanup, and exercise `RecvError::Lagged`.

**CDX-W4R2-006 — NON-BLOCKING — Sanitization does not cover all supported addresses**

Location: [run-macbook-wave4.sh:33](<WORKTREE>/spikes/m0/SP-14/kit/run-macbook-wave4.sh:33)

The sanitizer masks IPv4 patterns but leaves IPv6 Tailnet/ULA/link-local addresses intact, despite host support for IPv6. Home/user/hostname values are interpolated as unescaped regular expressions, so names or paths containing regex characters can also undermine masking.

**Required closure:** escape literal identifiers and cover supported IPv6 address forms before describing output as fully masked.

**Gate recommendation: `REWORK_REQUIRED`**

The implemented fixes materially improve Windows preparation, but immediate revocation under backpressure and shutdown with open upgraded sessions remain blocking.