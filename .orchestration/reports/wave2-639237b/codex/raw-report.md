**Gate recommendation: `REWORK_REQUIRED`.** The candidate contains useful feasibility evidence, but security guarantees and several reported verification results exceed what the code and committed evidence establish.

**1. Verification header**

| Check | Result |
|---|---|
| Candidate HEAD | Verified: `639237b18142b8eef36203b04d74f3b8019341bf` |
| Original design unchanged | Verified: `git diff main -- SKIFF_FINAL_DESIGN` empty; explicit quiet check returned `0` |
| Required specifications | Read all seven requested files |
| Wave 2 scope | Inspected all five spikes, their source/tests/raw evidence/reports, and ADR-005–009 |
| ADR status | All five remain **Proposed** |
| M1 directories | Zero root `apps/`, `crates/`, `packages/` directories |
| Working tree | Clean before and after review; no repository files created or edited |
| Reviewer environment | Windows `10.0.26300.0`; Git `2.52.0.windows.1`; Rust/Cargo `1.100.1`; Node `24.13.0`; npm `11.6.2` |

This was an independent source-and-evidence review, **not a fresh runtime verification run**. Existing test commands create fixtures/build outputs, so I did not execute them in this read-only worktree. I independently parsed the Playwright JSON evidence. Git emitted a global-ignore permission warning; the explicit design-diff check succeeded.

**2. Per-spike and ADR verdicts**

| Spike | Verdict | ADR | Verdict | Principal reason |
|---|---|---|---|---|
| SP-04 | **Needs Rework** | ADR-005 | **Needs Rework** | Cancellation success is unreliable; replay can corrupt UTF-8; UI-close survival is untested |
| SP-08 | **Needs Rework** | ADR-006 | **Needs Rework** | ACL probe mislabeled as L2; approval authenticity and race-safe containment missing |
| SP-09 Windows | **Needs Rework** | ADR-007 | **Needs Rework** | Several “verified” properties are weaker proxies rather than outcome checks |
| SP-09 macOS | **Blocked** | ADR-007 macOS applicability | **Blocked** | No WKWebView evidence; correctly identified as Blocked |
| SP-10 | **Needs Rework** | ADR-008 | **Needs Rework** | Non-equivalent history benchmark; unconditional forced worktree removal |
| SP-11 | **Needs Rework** | ADR-009 | **Needs Rework** | Referenced success JSON contains zero tests; export exclusion is not tested |

These are evidence verdicts, not rejection of the underlying technology candidates.

**3. Required coverage gap matrix**

“Verified” below means supported by inspected implementation **and committed evidence**, not independently rerun here. “Constrained” limits precisely what that evidence establishes.

| Spike | Checklist item | Assessment |
|---|---|---|
| SP-04 | `portable-pty` / Windows ConPTY | **Verified:** version 0.8.1, shell tests and CLI startup records |
| SP-04 | xterm.js / FitAddon / WebglAddon | **Verified:** synthetic text buffer, grid expansion, WebGL activation. **Constrained:** independent frontend harness; no PTY-to-xterm integration or forced context-loss test |
| SP-04 | ANSI/TUI; Claude/Codex/AGY | **Constrained:** startup ANSI output only. No prompt-response round trip or full interactive TUI compatibility |
| SP-04 | Korean output vs IME input | **Verified:** synthetic xterm Korean output. **Not Verified:** actual IME composition/input. Shell token test can also match echoed command text |
| SP-04 | Resize/size delivery | **Verified:** PowerShell reports `110x35`; FitAddon expands separately. **Constrained:** CLI probe checks resize API success, not application redraw |
| SP-04 | Multi-pane concurrency | **Verified:** four concurrent shell sessions |
| SP-04 | Detach/reattach | **Constrained:** cursor snapshot in the same manager/test; not client disconnection or screen-state reconstruction |
| SP-04 | UI-close CLI survival | **Not Verified:** no UI process is closed |
| SP-04 | Scrollback limits/loss tracking | **Verified:** 2KB cap and dropped-byte counters. **Constrained:** lossy text export |
| SP-04 | Controller lease/concurrency/revoke | **Verified:** mutex-protected ownership and sequential denial/revoke tests. **Not Verified:** competing-client race, network revocation, blocked-write behavior |
| SP-04 | Cancel/process-tree termination | **Not Verified:** errors discarded; no integrated Job Object or descendant check |
| SP-04 | Long-running growth; failure/reconnect consistency | **Not Verified:** no soak, pane removal, read-error reconciliation, or transport recovery test |
| SP-08 | Isolation applied to real Agent CLIs | **Not Verified:** no agent runs inside the tested ACL/container boundary |
| SP-08 | ACL vs L2 vs Docker L3 | **Verified:** one denied-file read; Alpine container rootfs/network probe. **Constrained:** neither establishes real-agent L2/L3 support |
| SP-08 | Outside-worktree, `..`, junction | **Verified:** static fixtures rejected |
| SP-08 | Symlink/path aliases/TOCTOU | **Not Verified:** no symbolic-link matrix or race test; pathname return permits later replacement |
| SP-08 | Dummy secrets/disposable fixtures | **Verified:** synthetic files and temporary fixture paths; no real credential fixture |
| SP-08 | Network restrictions | **Constrained:** Docker command uses `--network none`; failed `wget` recorded. ACL provides no network restriction; no positive connectivity control |
| SP-08 | Approval replay/expiry/tamper | **Verified:** same-registry reuse, changed actual command/revision, expired token rejection. **Not Verified:** forged/altered token authenticity, restart replay, actor binding |
| SP-08 | Job Object child/grandchild kill | **Verified:** recorded PowerShell parent/grandchild test. **Constrained:** assignment occurs after spawn; no adversarial early-descendant test |
| SP-08 | Delegation privilege escalation | **Not Verified:** no parent/worker permission intersection |
| SP-08 | Default unattended Autonomous restriction | **Verified:** unit function rejects supplied L0/L1 enum. **Not Verified:** real launch enforcement and trustworthy level attestation |
| SP-08 | Honest unsupported-level reporting | **Not satisfied:** single-file ACL test is labeled `L2OsSandbox/enforced` |
| SP-09 | Multi-pane layout | **Verified:** five panels created |
| SP-09 | Save/restore | **Constrained:** serialization/deserialization executes; “roundtripEqual” compares only counts |
| SP-09 | Native child attach/Z-order | **Verified:** `add_child` and movement calls return successfully. **Not Verified:** rendered geometry/Z-order |
| SP-09 | Command Palette / Modal / Annotation overlays | **Not Verified:** palette and annotation absent; modal test checks hide/show calls, not pixels or interaction |
| SP-09 | Focus/keyboard routing | **Not Verified** |
| SP-09 | Pane resize | **Constrained:** one scripted native movement; ResizeObserver does not continuously move the child |
| SP-09 | Browser capture | **Not Verified:** SP-11 captures a separate headless browser, not this child WebView |
| SP-09 | Inactive pane resources | **Not Verified:** shared tick counter neither identifies inactive-panel execution nor measures resources |
| SP-09 | Preview Window fallback | **Constrained:** hidden window constructed then closed; usable visible fallback not demonstrated |
| SP-09 | Tauri unstable/version/alternatives | **Verified:** `unstable`, locked Tauri 2.13.0, async commands, iframe/separate-window alternatives documented. Cross-version compatibility untested |
| SP-09 | macOS WKWebView | **Blocked**, explicitly retained |
| SP-10 | 100k history query equivalence/parity | **Not Verified:** different ordering; OIDs discarded; CLI first-page contents/count not checked |
| SP-10 | 50-repo status comparability | **Constrained:** same fixture and ten dirty repos; different untracked/submodule options; no exact status-entry parity |
| SP-10 | Dirty worktree protection | **Verified:** existing untracked file refusal. **Not Verified:** concurrent edits, running-worktree protection; actual deletion always forced |
| SP-10 | Max-two fetch concurrency | **Verified:** semaphore and recorded peak two, local remotes only |
| SP-10 | Korean paths | **Verified:** Korean tree-diff path. **Not Verified:** Korean repository-root/transport path matrix |
| SP-10 | Error/auth failure handling | **Not Verified:** no auth failure fixture; fetch failures panic; status exit codes ignored |
| SP-10 | Cache/incremental query feasibility | **Not Verified:** no cache, invalidation, or incremental-query benchmark |
| SP-10 | Hybrid engine decision | **Constrained:** reasonable candidate, but comparative performance claims cannot establish final selection; ADR remains Proposed |
| SP-11 | Responsive viewport/screenshot capture | **Constrained:** code and metrics support three sizes/DPRs; successful structured report missing; PNGs not retained |
| SP-11 | Region capture | **Not Verified:** no screenshot clip/crop test |
| SP-11 | Scroll/DPR/annotation accuracy | **Constrained:** one DPR=2, vertical-scroll fixture plus border sample; no region-origin, horizontal-scroll, or editable-annotation round trip |
| SP-11 | Real pixel redaction | **Verified at code level:** PNG raster overwritten and re-encoded. **Constrained:** assertion checks one center pixel, not the entire region |
| SP-11 | Excluding original during transmission | **Not Verified:** no serialized export or transport test |
| SP-11 | Original/annotation separation | **Constrained:** original buffer retained separately in memory; no immutable artifact plus annotation model |
| SP-11 | Real JSON/honest failure reporting | **Verified:** deliberate failure JSON. **Not satisfied:** success JSON contains “No tests found” |
| SP-11 | Visual Feedback ↔ Artifact linkage | **Not Verified:** no artifact IDs/hashes or feedback references |

**4. Structured findings**

Locations below are relative to the verified worktree. Security/race findings describe source-established risks unless explicitly identified as recorded runtime evidence.

**CDX-W2-001 — [BLOCKING] Cancellation reports success without establishing termination**

- **classification:** BLOCKING; **severity:** High; **spike:** SP-04 / SP-08.
- **location:** [SP-04 `lib.rs:259`](<WORKTREE_ROOT>/spikes/m0/SP-04/pty-host/src/lib.rs:259); `src/main.rs:59`; SP-08 `tests/isolation_tests.rs:83–89`.
- **expected:** Cancellation propagates failures and verifies complete process-tree termination, including the concern identified as CDX-006.
- **observed:** `kill_pane` discards both `kill()` and `wait()` errors, sets `exited=true`, and returns success. The CLI probe derives `ctrl_c_or_kill_clean` from this result. SP-08’s Job Object is not integrated into PTY spawning.
- **evidence:** No descendant enumeration or orphan assertion exists in SP-04. SP-08 spawns before assigning the parent to its job, leaving an early-child escape window.
- **design_alternative:** Establish job containment before child execution, integrate it into PTY lifecycle, propagate errors, and verify parent/descendant exits with bounded waits.

**CDX-W2-002 — [BLOCKING] Replay can silently corrupt terminal bytes**

- **classification:** BLOCKING; **severity:** High; **spike:** SP-04.
- **location:** [SP-04 `lib.rs:210`](<WORKTREE_ROOT>/spikes/m0/SP-04/pty-host/src/lib.rs:210), particularly line 230.
- **expected:** Stream cursors preserve terminal bytes across arbitrary read boundaries; truncation remains explicit.
- **observed:** Each snapshot independently applies `String::from_utf8_lossy`. A snapshot ending inside a Korean UTF-8 character replaces partial bytes; the next snapshot cannot recover them.
- **evidence:** Raw reads are arbitrary 4096-byte chunks. In-memory split-byte checking confirmed the underlying corruption behavior. No boundary test exists.
- **design_alternative:** Transport binary chunks/byte offsets and use a persistent decoder; provide explicit resynchronization when history is truncated.

**CDX-W2-003 — [BLOCKING] ACL evidence is promoted to an unproven isolation level**

- **classification:** BLOCKING; **severity:** High; **spike:** SP-08 / ADR-006.
- **location:** [SP-08 `main.rs:37`](<WORKTREE_ROOT>/spikes/m0/SP-08/src/main.rs:37); `raw/os-isolation-probe.json`; report verdict; ADR-006 consequences.
- **expected:** L2/L3 capability claims identify the executable, principal, enforced boundaries, and tested wrapper.
- **observed:** Denying access to one file for the current user is recorded as `L2OsSandbox/enforced`. The same process removes that deny. Docker runs Alpine `sh`, not an Agent CLI.
- **evidence:** No restricted token/AppContainer launch, real-agent wrapper, delegation constraint, or launch-time gate integration exists. The unattended function trusts its supplied enum.
- **design_alternative:** Record ACL and container primitives separately; mark real-agent L2/L3 **Unknown/Not Verified** until tested. Keep unattended Autonomous denied without verified launch-bound enforcement.

**CDX-W2-004 — [BLOCKING] Approval registry checks self-consistency, not approval issuance**

- **classification:** BLOCKING; **severity:** High; **spike:** SP-08.
- **location:** [SP-08 `lib.rs:115`](<WORKTREE_ROOT>/spikes/m0/SP-08/src/lib.rs:115).
- **expected:** Only a host-issued, authorized, unexpired approval can be consumed once.
- **observed:** Registry stores only spent IDs. Any fresh ID with matching caller-supplied command/target hashes, revision, and future expiry passes.
- **evidence:** No issued-record lookup, signature, actor binding, or durable consumed state exists. Tests change the requested operation while retaining the token; they do not forge or modify the token itself.
- **design_alternative:** Store immutable issued approvals server-side, accept an opaque ID, and atomically validate/consume the stored record using trusted time and actor context.

**CDX-W2-005 — [BLOCKING] Path validation is not a race-safe filesystem boundary**

- **classification:** BLOCKING; **severity:** High; **spike:** SP-08 / ADR-006.
- **location:** [SP-08 `lib.rs:45`](<WORKTREE_ROOT>/spikes/m0/SP-08/src/lib.rs:45).
- **expected:** Host-mediated access remains confined when an agent can mutate directories concurrently.
- **observed:** Function canonicalizes then returns a pathname. An allowed parent can be replaced with a junction before the subsequent operation. Existing relative paths resolve against process CWD, while nonexisting ones resolve against the worktree.
- **evidence:** No opened-handle confinement or atomic operation exists; only static junction traversal is tested. ADR-006’s “eliminates NTFS junction escapes” is too broad.
- **design_alternative:** Resolve relative inputs consistently; use handle-based, reparse-aware access or an actual OS boundary. Qualify static canonicalization as validation, not sandbox enforcement.

**CDX-W2-006 — [BLOCKING] Git history performance comparison is not equivalent**

- **classification:** BLOCKING; **severity:** High; **spike:** SP-10 / ADR-008.
- **location:** [SP-10 `lib.rs:62`](<WORKTREE_ROOT>/spikes/m0/SP-10/src/lib.rs:62); `src/main.rs:169–197`.
- **expected:** Identical roots, sorting, ranges, and exact ordered commit-list parity before comparing performance.
- **observed:** git2 uses `TOPOLOGICAL | TIME`; CLI uses unqualified `rev-list -n 500 HEAD`. git2 discards OIDs; CLI first-page output is not validated.
- **evidence:** Full-history counts agree, but counts do not establish exact ordered history parity. Linear monotonically dated fixtures conceal ordering differences.
- **design_alternative:** Compare ordered OID lists under matched modes, including merge/skewed-date fixtures; retain samples and distinguish warm/cold runs. Keep Hybrid Git provisional and retract the general 12.7× conclusion pending this comparison.

**CDX-W2-007 — [BLOCKING] Non-forced worktree deletion still executes `--force`**

- **classification:** BLOCKING; **severity:** High; **spike:** SP-10.
- **location:** [SP-10 `lib.rs:29`](<WORKTREE_ROOT>/spikes/m0/SP-10/src/lib.rs:29).
- **expected:** `force=false` preserves Git’s final dirty-worktree refusal.
- **observed:** Every removal includes `--force`, after a separate status check.
- **evidence:** A file created or modified between the check and command can be deleted despite the caller refusing force. The fixture tests only preexisting untracked data.
- **design_alternative:** Pass `--force` only for an authorized override; coordinate the worktree lifecycle/write lease and retain Git’s own final safety check.

**CDX-W2-008 — [BLOCKING] Dockview/native-view success flags overstate tested outcomes**

- **classification:** BLOCKING; **severity:** High; **spike:** SP-09 / ADR-007.
- **location:** [SP-09 `App.tsx:123`](<WORKTREE_ROOT>/spikes/m0/SP-09/src/App.tsx:123); `src-tauri/src/lib.rs:142`.
- **expected:** Layout restoration, inactive-panel behavior, modal suppression, and fallback usability are independently observed.
- **observed:** “RoundtripEqual” checks five-panel count only. All worker panels increment one shared counter. Modal success means API calls returned. Fallback is created invisible and immediately closed; close errors are ignored.
- **evidence:** `raw/sp09-probe.json` presents all these booleans as true without structural, per-panel, visual, or interaction assertions.
- **design_alternative:** Compare normalized restored layouts; track each panel separately; verify overlay pixels/focus and a visible fallback. Until then, report these as API smoke tests.

**CDX-W2-009 — [BLOCKING] Committed successful Playwright JSON is actually a discovery failure**

- **classification:** BLOCKING; **severity:** High; **spike:** SP-11.
- **location:** [SP-11 `raw/playwright-report.json:88`](<WORKTREE_ROOT>/spikes/m0/SP-11/raw/playwright-report.json:88); `report.md:27`.
- **expected:** Cited structured report contains both successful tests and their results.
- **observed:** `suites: []`, `expected: 0`, and `Error: No tests found`.
- **evidence:** Independent JSON parsing confirms the contradiction with the report’s “2 passed.” The separate deliberate-failure JSON correctly records one failed test.
- **design_alternative:** Regenerate success evidence on the reviewed revision, preserve separate run outputs, and reject zero-discovered-test runs. Retain the valid intentional-failure evidence separately.

**CDX-W2-010 — [BLOCKING] Redacted-bundle exclusion is asserted without a bundle test**

- **classification:** BLOCKING; **severity:** High; **spike:** SP-11.
- **location:** [SP-11 `visual-review.spec.mjs:130`](<WORKTREE_ROOT>/spikes/m0/SP-11/tests/visual-review.spec.mjs:130), particularly line 154.
- **expected:** Inspect actual exported payload to prove the original image and sensitive metadata cannot be transmitted.
- **observed:** `secretValueExcludedFromBundle: true` is hardcoded. No bundle construction, artifact selection, or dispatch occurs.
- **evidence:** Raster redaction exists, but the report treats the constant as an observed security property.
- **design_alternative:** Export to a local capture sink, inspect the complete serialized payload and attachments, and verify only redacted bytes are referenced. Mark transmission exclusion unverified until then.

**CDX-W2-011 — [NON-BLOCKING] Remaining integration and endurance scope needs explicit tracking**

- **classification:** NON-BLOCKING; **severity:** Medium; **spike:** SP-04 / SP-09 / SP-10 / SP-11.
- **location:** Respective `report.md` limitations; SP-04 `PtyHostManager`; SP-09 `PreviewHostPanel`; SP-10 benchmark; SP-11 visual tests.
- **expected:** Product-stage features and untested environments remain explicit gaps.
- **observed:** No real UI-close test, IME input, terminal soak, native keyboard/annotation-overlay test, native capture bridge, Git auth/cache test, region capture, or feedback/artifact linkage. PTY panes are never removed from the manager map.
- **evidence:** Coverage matrix above. These omissions do not alone require implementing M1–M8 in M0.
- **design_alternative:** Track focused later acceptance tests and lifecycle cleanup. Keep bounded spike claims; correct the blocking overclaims separately.

**5. Gate recommendation**

**`REWORK_REQUIRED`**

Correct the ten blocking findings and regenerate affected evidence on the replacement candidate SHA. Keep **ADR-005–009 Proposed**, preserve macOS **Blocked**, and do not open M1 based on this evidence package. The documented platform limitations and deferred product features need not all be implemented to resolve this review.