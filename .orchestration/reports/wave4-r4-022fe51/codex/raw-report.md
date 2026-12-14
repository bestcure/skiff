**Verification Header — `HEAD == 022fe513a4a805619f986d7136d1262be74ef8e5`: PASS**

- `git diff main -- SKIFF_FINAL_DESIGN`: empty.
- Changes since `3ee7740903cc21a3ded53c5f3c43197d063a40d1`: only `spikes/m0/SP-14/`; zero `apps/`, `crates/`, or `packages/` changes.
- ADR-014: unchanged and **Proposed**.
- No repository files created or edited. Review was static; checked-in test logs report **4/4 Rust tests** and `SP14_KIT_SANITIZER_ALL_PASS`, not independently rerun results.

**Findings Closure Table**

| Prior finding | Closure | Evidence / remaining issue |
|---|---|---|
| CDX-W4R3-001 | Closed for requested fix | Standalone stdin sanitizer removes heredoc collision. Successful sanitization preserves command exit status; regression checks exit `42`. |
| CDX-W4R3-002 | Partial | Queue capacity is 64; all Full branches increment the counter and signal cancellation. Cancellation race and replay behavior remain below. |
| CDX-W4R3-003 | Closed for requested fix | One `1500ms` timeout covers shutdown plus Close/EOF. Cleanup uses `800ms` around `join_all`, then aborts registered writers. |
| CLD-W4R3-001 | Closed for requested sanitizer cases | UTF-8, longest-first literal paths with trailing delimiter checks, `.ts.net`, requested private IP ranges, and empty-input exit `2` are implemented. |
| CLD-W4R3-002 | Not independently attributable | Original finding text/ID mapping is absent from supplied scope and inspected evidence. Relevant queue/backpressure issues are reported below. |
| CLD-W4R3-003 | Not independently attributable | Original finding text/ID mapping is absent. Controlled and real-socket tests are clearly distinguished, but real backpressure assertions remain incomplete. |
| CLD-W4R3-004 | Closed | Explicit latest `lease_changed.controller_device_id.is_none()` assertion exists. |
| CLD-W4R3-005 | Partial | Repo-root resolution, port guard, TCP probe, auth/revocation checks and Funnel-off policy are present. Launcher safety defects prevent package closure. |

Apple Silicon/Intel summary generation and `/api/pair/complete` are present. SP-13 remains an independent test probe, with no restore integration into SP-14.

**Structured Findings**

**CDX-W4R4-001 — BLOCKING: Cancellation can be disabled when its signal becomes true.**  
At [lib.rs:1258](<WORKTREE>/spikes/m0/SP-14/src/lib.rs:1258), each in-flight cancellation branch has `if !*receiver.borrow()`. If a signal becomes true after dequeue but before these guards are evaluated, its branch is disabled and `send_text` can continue until completion or timeout. `biased;` does not fix a disabled branch. Existing controlled tests signal only after send polling begins.

Remove these guards or use cancellation futures that handle both already-true and subsequent signals. Add deterministic coverage for cancellation between dequeue and send polling. The existing scope correctly drops `send_fut` before bounded Close.

**CDX-W4R4-002 — BLOCKING: Healthy reconnects can overflow during historical replay.**  
At [lib.rs:1321](<WORKTREE>/spikes/m0/SP-14/src/lib.rs:1321), replay collects all historical events into a `Vec`, then feeds the 64-slot queue using a synchronous `try_send` loop without yielding. On a single-thread runtime, more than 64 replay events necessarily overflow before the writer can run—even for a healthy client. Multi-thread execution remains scheduling-dependent. The pre-queue allocation also grows with history.

Use bounded, cancellation-aware replay or a snapshot fallback. Verify a healthy reconnect with substantially more than 64 retained events.

**CDX-W4R4-003 — BLOCKING: Launcher recursively deletes caller-supplied directories.**  
At [start-windows-host.ps1:85](<WORKTREE>/spikes/m0/SP-14/kit/start-windows-host.ps1:85), `finally` recursively removes `$DataDir`, including an existing directory supplied through `-DataDir`, without ownership or containment validation. Startup failure also reaches this deletion.

Create a uniquely owned disposable subdirectory, validate its resolved path, and delete only that directory using `-LiteralPath`. Report cleanup failures rather than suppressing them.

**CDX-W4R4-004 — BLOCKING: Paths containing spaces break launcher arguments.**  
At [start-windows-host.ps1:44](<WORKTREE>/spikes/m0/SP-14/kit/start-windows-host.ps1:44), `Start-Process -ArgumentList $argsList` joins arguments without preserving array-element quoting. A data path such as `C:\Users\Jane Doe\...\skiff-sp14-live-host` becomes multiple arguments, causing host startup failure.

Preserve argument boundaries with appropriate quoting or an argument-list API; verify a data directory containing spaces.

**CDX-W4R4-005 — NON-BLOCKING: Real-socket test does not require observed backpressure or teardown.**  
At [cross_device_tests.rs:1199](<WORKTREE>/spikes/m0/SP-14/tests/cross_device_tests.rs:1199), overflow count is printed but not asserted. The test can pass without demonstrating queue saturation. It measures revoke HTTP completion and subsequent `401`, not stalled-socket teardown; it also drops the stalled socket before shutdown.

The submitted log does record one overflow. Strengthen future runs with an asserted saturation signal and an observable server-side session-exit condition.

**CDX-W4R4-006 — NON-BLOCKING: Missing-tool JSON is inaccurate.**  
At [run-macbook-wave4.sh:102](<WORKTREE>/spikes/m0/SP-14/kit/run-macbook-wave4.sh:102), `MISSING_TOOLS` is populated inside the left side of a pipeline, which executes in a Bash subshell. The parent subsequently writes an empty `missing_tools` array. Collect prerequisite state in the parent shell and test with a deliberately missing tool.

**Gate Recommendation for Track B (`SP-14` Windows & Package): `REWORK_REQUIRED`**

Resolve findings 001–004 before approval. Physical MacBook/iPhone verification remains pending separately; ADR-014 should remain **Proposed**.