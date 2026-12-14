**Gate recommendation: `REWORK_REQUIRED`.** The pinned revision contains useful evidence, but security defects and overstated verification claims prevent Wave 3 evidence approval.

**1. Verification header**

| Check | Result |
|---|---|
| `git rev-parse HEAD` | **Verified:** `ba91b417aa4fd3c725b51043b83acc7bae72294b` |
| `git diff main -- SKIFF_FINAL_DESIGN` | **Empty**, including a final `--exit-code` check |
| Repository changes | None; staged and unstaged diffs empty |
| Review environment | Windows NT `10.0.26300.0`; Rust `1.100.1`; Cargo `1.100.1`; Node `v24.13.0`; Git `2.52.0.windows.1` |
| Specifications | All seven requested specification files read; DEC-003 read from `main` |
| ADR status | ADR-010–013 all **Proposed**. ADR-005–009 are absent from this HEAD and the inspected `main` ADR tree; their status was not independently verified |
| M1 directories | No `apps/`, `crates/`, or `packages/` directories found |
| Tracked privacy scan | No requested workstation paths, OS usernames, identifiable real Tailnet information, or recognizable secret patterns detected in tracked HEAD content. The Tailnet test values are synthetic |
| Execution boundary | **Static independent review plus inspection of committed logs/JSON.** No builds or test suites rerun: their harnesses create files, conflicting with the read-only instruction |

The privacy result is a scoped scan, not a full-history or exhaustive secret certification. Git’s local configuration-access warnings were tool diagnostics, not tracked repository content.

**2. Per-spike and ADR verdicts**

| Item | Verdict | Basis |
|---|---|---|
| SP-08-security-probe | **Acceptable** | Focused Windows feasibility evidence; does **not** close formal SP-08 |
| SP-10-gix-probe | **Needs Rework** | Incorrect worktree API capability claim; incomplete parity enforcement |
| SP-06 | **Needs Rework** | Device identity collision, deficient TLS verifier, exposure and revocation gaps |
| SP-07 — Emulation | **Needs Rework** | Real disconnect can lose submissions; simulated offline test misses this |
| SP-07 — Physical iPhone | **Blocked** | Correctly disclosed; no hardware evidence |
| SP-12 | **Needs Rework** | Memory accounting useful; scheduler, rendering and dispatch claims exceed measurements |
| SP-13 — Windows | **Needs Rework** | Non-exclusive lock acquisition, restore verification race, overstated lifecycle evidence |
| SP-13 — POSIX/macOS | **Blocked** | Correctly disclosed |
| ADR-010 | **Needs Rework** | Security evidence does not substantiate proposed guarantees |
| ADR-011 | **Needs Rework** | Offline delivery behavior needs correction; normative tokens differ |
| ADR-012 | **Needs Rework** | Retain budgets, but correct unsupported performance conclusions |
| ADR-013 | **Needs Rework** | Lock/restore design and recovery evidence need correction |

**3. Required coverage gap matrix**

“Verified” below means the implementation and committed evidence support the stated limited scenario, not a fresh independent execution.

| Area | Verified from source and recorded evidence | Not Verified / Constrained |
|---|---|---|
| SP-08 pathname escape | Hook deterministically applies `FSCTL_SET_REPARSE_POINT`; baseline creates the outside file before rejecting it | General broker confinement across all adversarial filesystem operations |
| SP-08 approaches A/B/C | Raw handle-relative NT open records `0xc0000280`; read-only sharing blocks mutation-handle acquisition; sibling write and simulated watcher-handle coexistence; ADS, existing hardlink and dangling-symlink guards | Watcher test opens a compatible handle rather than running an actual watcher; observations concern tested Windows fixtures |
| SP-08 policy | Formal **`REWORK_REQUIRED`**, real-agent L2/L3 **Not Verified**, unattended Autonomous/Custom **Denied** retained | Real CLI/process-creation isolation remains outstanding |
| SP-10 status/history | 50-repo dirty counts asserted; 100k counts asserted; recorded no-graph linear and skewed-DAG exact-order comparisons true; alternative DAG sorts false; Korean path asserted | Exact OID parity after commit-graph creation is not compared; several correctness booleans do not fail execution |
| SP-10 stack/footprint | Lockfile pins gix `0.91.0`; log records 74,247.2 ms build, 4,410,880-byte executable, 125 crates; recommendation remains provisional | Worktree API absence is false. `MIT OR Apache-2.0` is recorded metadata, not a complete transitive license audit |
| SP-06 authentication | Loopback default, wildcard rejection, unauthenticated Tailnet-header `401`, pairing approval/expiry/replay, read-only command denial | Public-address rejection incomplete; fingerprint mismatch test does not establish secure peer authentication |
| SP-06 commands/revocation | Same-command replay, ordinary live-WSS revocation and subsequent denial, lease conflicts, observer stream, artifact bytes/path/size tests | Concurrent pairing, slow-stream revocation, changed-envelope replay. Host/version/actor guards exist, but negative envelope assertions are absent despite report claims |
| SP-06 replay/backpressure | Positive-cursor replay, stale-cursor snapshot and bounded queue marker recorded | Full filtered-cursor semantics and slow-socket cancellation not established; cross-device Direct/Relay pending Wave 4 |
| SP-07 UI/PWA | Four tabs; right-user/left-agent layout; host-confirmed approval; upload; Secure Context, manifest and active SW under certificate-error bypass | Different color tokens; no physical iPhone trust/installability validation; host selector has no routing handler |
| SP-07 recovery | Manual offline toggle persists and retries a command ID; synthetic resume button exercised | Actual network interruption, reload credential restoration, real visibility transition and backpressure-frame recovery |
| SP-12 accounting | Runtime 6.852 MB WS; Edge tree 820.266 MB/15 processes; runtime-only four-PTY private delta +0.297 MB; iframe removal −0.078 MB | PTY delta excludes shell-process memory; Edge tree is not a thin desktop measurement |
| SP-12 targets/comparisons | **50 MB / 200 MB / 1.5 s / 500 ms unchanged**; warm startup 567–593 ms miss disclosed; no unsupported competitor win/loss claims | Sequential cross-harness execution is reported, not independently established by a tracked orchestration log; referenced `sp12-bench.log` absent |
| SP-12 throughput/governance | 22 DOM rows; bounded queue count; pressure-to-cap mapping; 20-second allocation churn | Painted-frame latency, scheduler reservation under concurrent load, applied governor throttling, real ADE dispatch, task-leak detection; 24h/72h pending |
| SP-13 recovery | Actual worker spawn/kill; OS creation-time checks; transaction rollback; interrupted partials; UnknownOutcome non-retry flag; artifact integrity; routine disabling; cursor fallback; Missed classification | Separate UI-process closure, crash-during-transaction recovery, concurrent lock acquisition, restore source replacement |
| SP-13 reboot | Supplied epoch change and distinct recovery-action variants | No physical reboot or OS-derived boot identity; no explicit live-process-count/catch-up execution counter assertions; POSIX/macOS blocked |

**4. Structured findings**

All findings below are static findings unless explicitly described as recorded test observations. No exploit reproduction was executed during this review.

**CDX-W3-001 — Device ID collisions can merge authorization identities**

- **classification: BLOCKING · severity: High · spike: SP-06**
- **location:** [src/lib.rs:538](<WORKTREE>/spikes/m0/SP-06/src/lib.rs:538)
- **expected:** Each paired device has an independent identity, role, token and revocation channel.
- **observed:** `Uuid::now_v7().simple().to_string()[..12]` retains only the timestamp portion. Pairings in the same millisecond can overwrite the same `devices` entry while both token-index entries survive.
- **evidence:** Authentication resolves the token to that shared device record and uses its role without checking the record’s token hash against the presented token. A lower-privilege token can consequently acquire the replacement record’s higher privilege. UUIDv7’s first 48 bits are its millisecond timestamp. [RFC 9562 §5.7](https://www.rfc-editor.org/rfc/rfc9562.html#section-5.7)
- **design_alternative:** Keep the full UUID, reject duplicate insertion, and test concurrent mixed-role pairing and independent revocation.

**CDX-W3-002 — Fingerprint verifier bypasses proof of private-key possession**

- **classification: BLOCKING · severity: High · spike: SP-06 / ADR-010**
- **location:** [remote_protocol_tests.rs:46](<WORKTREE>/spikes/m0/SP-06/tests/remote_protocol_tests.rs:46)
- **expected:** Pinning verifies both certificate identity and handshake signatures.
- **observed:** Both TLS signature callbacks unconditionally return `HandshakeSignatureValid::assertion()`.
- **evidence:** The mismatch test checks certificate bytes, but a copied public certificate is not proof that the peer owns its private key. Rustls explicitly requires these callbacks to verify signatures. This compromises the test client and the claimed authentication evidence; it is not a finding against rustls’s server implementation. [Rustls verifier contract](https://docs.rs/rustls/latest/rustls/client/danger/trait.ServerCertVerifier.html)
- **design_alternative:** Delegate signature verification to the crypto provider while retaining pin validation; add an invalid-signature/same-certificate negative test.

**CDX-W3-003 — Public-exposure denial is not enforced as claimed**

- **classification: BLOCKING · severity: High · spike: SP-06 / ADR-010**
- **location:** [src/lib.rs:61](<WORKTREE>/spikes/m0/SP-06/src/lib.rs:61)
- **expected:** Explicit remote access remains within the documented LAN/Tailscale boundary.
- **observed:** `validate(false)` accepts any specified IP, including globally routable addresses. Funnel rejection depends on request headers and is not applied to pairing completion.
- **evidence:** The code rejects only unspecified addresses and an explicitly true caller-provided exposure flag. The test binary’s `--enable-remote` still binds loopback, so it does not verify actual remote-interface policy.
- **design_alternative:** Validate allowed interface/address classes and enforce a trusted ingress boundary. Label the current evidence as loopback plus header-policy tests until real ingress denial is tested.

**CDX-W3-004 — Slow outbound writes can delay revocation indefinitely**

- **classification: BLOCKING · severity: High · spike: SP-06 / ADR-010**
- **location:** [src/lib.rs:934](<WORKTREE>/spikes/m0/SP-06/src/lib.rs:934), same file at line 995
- **expected:** Revocation cancels existing streams even when the peer stops reading.
- **observed:** Initial replay sends run before the revocation-select loop. Later sends and the simulated slow-consumer sleep are awaited inside a selected branch.
- **evidence:** While those awaits are blocked, `revoke_rx.changed()` is not polled. The E2E-19 test covers a responsive socket, not a blocked writer.
- **design_alternative:** Make every outbound write cancellable by revocation, bound send duration, and abort the transport when graceful closure cannot complete. Add revocation-during-replay and non-reading-peer tests.

**CDX-W3-005 — Real disconnection can discard a mobile submission**

- **classification: BLOCKING · severity: High · spike: SP-07 / ADR-011**
- **location:** [public/app.js:286](<WORKTREE>/spikes/m0/SP-07/public/app.js:286)
- **expected:** Failed delivery preserves the draft and stable command ID for explicit, deduplicated recovery.
- **observed:** The composer clears text and attachment before sending. Persistence occurs only when the manually toggled `offlineForced` flag is true.
- **evidence:** Actual socket closure only changes the banner. A failed HTTP submission escapes without persisting the cleared text. The Playwright test clicks “Go Offline”; it never cuts the network. `backpressure_snapshot_required` is also ignored by the client.
- **design_alternative:** Persist submissions before network delivery, retain failed items, remove only acknowledged IDs, and handle both snapshot frame types. Test real transport loss and restoration without the diagnostic toggle.

**CDX-W3-006 — Runtime lock acquisition is not exclusive**

- **classification: BLOCKING · severity: High · spike: SP-13 / ADR-013**
- **location:** [src/lib.rs:97](<WORKTREE>/spikes/m0/SP-13/src/lib.rs:97)
- **expected:** At most one runtime acquires authority for a host data directory.
- **observed:** Acquisition performs `exists`/read/process-check followed by ordinary `std::fs::write`. No exclusive OS lock or atomic ownership claim is held.
- **evidence:** Two contenders can both observe no lock—or the same stale lock—and both return success. Process-query failure also becomes “stale,” conflating inaccessible with dead. Existing tests acquire only after the worker has already published its lock.
- **design_alternative:** Hold an OS-backed exclusive lock for runtime lifetime; use PID/creation time as diagnostic identity. Fail closed on indeterminate process queries and test simultaneous fresh/stale acquisitions.

**CDX-W3-007 — Restore copies a different read than the bytes it verified**

- **classification: BLOCKING · severity: High · spike: SP-13 / ADR-013**
- **location:** [src/lib.rs:356](<WORKTREE>/spikes/m0/SP-13/src/lib.rs:356)
- **expected:** Only the SHA-verified backup bytes reach the restored database.
- **observed:** Restore hashes `read(backup_db)`, then separately reopens the source through `std::fs::copy`.
- **evidence:** Source replacement between those operations bypasses the advertised pre-open integrity guarantee. The current test supplies an incorrect expected hash; it does not replace the source after verification.
- **design_alternative:** Restore the already-verified bytes to a new staging file, validate and disable routines there, then publish atomically under exclusive runtime ownership.

**CDX-W3-008 — Recovery evidence overstates actual UI closure and crash coverage**

- **classification: BLOCKING · severity: High · spike: SP-13 / ADR-013**
- **location:** [recovery_tests.rs:47](<WORKTREE>/spikes/m0/SP-13/tests/recovery_tests.rs:47), same file at line 132; `report.md:13`
- **expected:** Claimed multi-process UI-close and crash-recovery scenarios exercise those boundaries.
- **observed:** “UI client #1 exited” means `drop(conn1)` inside the still-running test process. The uncommitted transaction exits normally through Rust’s transaction destructor; reconciliation continues on the same connection.
- **evidence:** The worker is real and is hard-killed later, but that kill does not exercise the uncommitted transaction scenario. Reboot is a supplied epoch change, as the report correctly acknowledges.
- **design_alternative:** Use distinct UI clients and a worker paused inside an uncommitted transaction; terminate the relevant processes and reopen from a separate verifier. Until then, label these as connection-close and rollback/reconciliation simulations.

**CDX-W3-009 — Scheduler/governor guarantees are generated labels rather than exercised behavior**

- **classification: BLOCKING · severity: High · spike: SP-12 / ADR-012**
- **location:** [src/main.rs:207](<WORKTREE>/spikes/m0/SP-12/src/main.rs:207)
- **expected:** Critical work progresses under concurrent background saturation; pressure changes actual admission limits; truncation is observable.
- **observed:** Background insertion finishes before the critical producer starts. The governor only formats pressure/cap strings. A local boolean represents the “emitted” truncation marker; `agents_silently_killed` is a literal zero.
- **evidence:** No background workers compete with critical work, no governor-controlled admission occurs, and no consumer receives the claimed marker. The soak’s orphan count is an inline increment/decrement counter, not task-lifecycle accounting.
- **design_alternative:** Exercise a minimal shared scheduler with concurrent workers, actual governor admission and a consumer-visible truncation event; otherwise report these as policy/microbenchmark checks.

**CDX-W3-010 — Render and ADE latency conclusions exceed the measured operations**

- **classification: BLOCKING · severity: High · spike: SP-12 / ADR-012**
- **location:** [browser-bench/bench.mjs:117](<WORKTREE>/spikes/m0/SP-12/browser-bench/bench.mjs:117); `src/main.rs:423`
- **expected:** “Frame/render” latency includes rendering completion; ADE dispatch measures an actual dispatch path.
- **observed:** Browser timing wraps `page.evaluate` without waiting for paint. ADE timing measures JSON serialization. “Injected WAN RTT” is arithmetic addition of `60.0`; the connect measurement is TCP only.
- **evidence:** These measurements do not prove 60-FPS rendering, real dispatch overhead or transport-bound Tailscale latency. The 22-row observation and memory samples remain useful.
- **design_alternative:** Rename the existing metrics precisely, or add paint/frame tracing, a real dispatcher and controlled transport delay. Remove the unsupported ADR conclusions.

**CDX-W3-011 — gix worktree capability comparison is factually incorrect**

- **classification: BLOCKING · severity: Medium · spike: SP-10-gix-probe**
- **location:** [src/main.rs:616](<WORKTREE>/spikes/m0/SP-10-gix-probe/src/main.rs:616); `report.md:24`
- **expected:** Stack recommendations reflect the pinned library’s actual API.
- **observed:** `gix_has_create_remove_worktree_api` is hardcoded `false`; the report claims gix 0.91.0 lacks these APIs.
- **evidence:** That version exposes [`Repository::add_worktree` and removal APIs](https://docs.rs/gix/0.91.0/gix/struct.Repository.html#method.add_worktree), plus [`Proxy::remove`](https://docs.rs/gix/0.91.0/gix/worktree/struct.Proxy.html#method.remove), under the already-enabled `worktree-mutation` feature.
- **design_alternative:** Probe these APIs or mark them untested. Retaining the Git CLI is a valid provisional choice, but API absence cannot justify it.

**CDX-W3-012 — Git correctness observations are incompletely enforced**

- **classification: NON-BLOCKING · severity: Medium · spike: SP-10-gix-probe**
- **location:** [src/main.rs:400](<WORKTREE>/spikes/m0/SP-10-gix-probe/src/main.rs:400), same file at lines 428 and 459
- **expected:** Future runs fail when required parity or worktree safety regresses.
- **observed:** Linear/DAG equality and worktree mutation outcomes are serialized booleans without assertions. Commit-graph history checks only result lengths.
- **evidence:** Current raw JSON honestly records favorable comparisons, so this does not establish that those recorded comparisons failed.
- **design_alternative:** Assert exact order before and after commit-graph creation, expected alternate-sort divergence, and add/remove/dirty-guard outcomes. Propagate status iterator errors rather than counting them as dirty results.

**CDX-W3-013 — Mobile styling and selector behavior need narrower claims**

- **classification: NON-BLOCKING · severity: Low · spike: SP-07 / ADR-011**
- **location:** [public/styles.css:1](<WORKTREE>/spikes/m0/SP-07/public/styles.css:1); `public/index.html`; `ADR-011:12`
- **expected:** Lavender Dark follows the normative palette; host selection represents functional routing or is visibly a fixture.
- **observed:** The implementation uses `#12101a`/`#8f7cff` rather than the specified `#17171c`/`#c5c8ed`. The host selector offers a secondary host without a change handler.
- **evidence:** Playwright asserts the substituted background color and does not exercise host switching.
- **design_alternative:** Restore normative tokens and disable or label the fixture selector until routing is implemented. Keep full visual acceptance pending.

**5. Gate recommendation**

**`REWORK_REQUIRED`**

Preserve the valid primitive tests and memory observations, correct the blocking defects and evidence claims, then independently verify a new pinned candidate.

Formal **SP-08 remains `REWORK_REQUIRED`**; real-agent **L2/L3 remains `Not Verified`**; unattended **Autonomous/Custom remains denied**. Keep all ADRs **Proposed**, physical-device/platform gaps explicit, and **M1 unauthorized**.