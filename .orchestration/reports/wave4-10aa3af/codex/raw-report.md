**Verification Header**

- `HEAD == 10aa3af4ff64abc22c1a2c3f5fe69e91d420b6d1` — **PASS**.
- Worktree clean: porcelain status empty. No repository files created or modified.
- `git diff main -- SKIFF_FINAL_DESIGN` — empty.
- Parent is `ff1e44b`; SP-13 unchanged, explicitly retained as `REWORK_REQUIRED`, and absent from SP-14 runtime dependencies.
- Root `apps/`, `crates/`, `packages/` absent. ADR-014 remains **Proposed**.

Review used source inspection and committed evidence. The recorded Windows suite reports **2/2 passing**; I did not rerun write-producing tests in this read-only worktree. Git emitted a permission warning for the global ignore file.

**SP-14 & Kit Verification Matrix**

| Verification | Result | Assessment |
|---|---|---|
| Default loopback; wildcard/public bind rejection | PASS | Defaults to `127.0.0.1`; rejects IPv4/IPv6 unspecified and public addresses. |
| Public Funnel disabled | PASS | No enabling command; public-exposure option rejected. |
| Funnel ingress consistently returns 403 | FAIL | Static asset routes omit the ingress guard. |
| One-time expiring pairing; independent device authentication | PASS | Transactional ticket consumption; reused/expired tickets and unauthenticated APIs return 401. |
| Immediate WSS revocation | FAIL | Subscription race and unchecked test result. |
| Revoked device remains unauthorized after restart | PASS | Persistent revocation lookup; committed test asserts HTTP 401. |
| Complete state continuity across clean host restart | FAIL | Persistent storage exists, but full restart coverage and actual shutdown are insufficient. |
| Exclusive terminal lease and handoff | FAIL | Sequential observer rejection works; write authorization races with handoff. |
| Artifact integrity | PASS | Harness checks upload SHA-256 and downloaded byte equality; browser merely displays the returned digest. |
| Command deduplication | FAIL | Concurrent retries can execute twice. |
| Compacted-cursor recovery | FAIL | HTTP-only synthetic floor test; WSS bypasses snapshot handling. |
| RTT versus `ade_proc_us` separation | PASS | Separate measurements; report values differ from committed evidence. |
| Four kit files contain no real personal identifiers/secrets | PASS | Inspected contents use placeholders and generic paths. |
| MacBook TLS pin enforcement | FAIL | Actual authenticated requests use fresh, unverified connections. |
| Read-only prerequisite checks; SP-13 excluded | PASS | No system-setting mutation; explicit blocked skip cites both unresolved findings. |
| Physical-device status and unchanged targets | PASS | Hardware limitations clearly separated; `50MB`/`200MB`/`1.5s`/`500ms`, `24h`/`72h` retained. |
| Physical MacBook/iPhone, Direct/DERP, reboot validation | BLOCKED | Physical execution remains outstanding. |

**Structured Findings**

1. **CDX-W4-001 — BLOCKING — TLS pin does not protect authenticated requests.**  
   [run-macbook-wave4.sh:99](<WORKTREE>/spikes/m0/SP-14/kit/run-macbook-wave4.sh:99) verifies one socket, closes it, then uses `_create_unverified_context()` for separate `urlopen` calls carrying the pairing code and bearer token. An endpoint substitution between connections bypasses the pin while output still reports `tls_pin_verified: true`. Enforce HTTPS and verify the pin on every connection before sending credentials.

2. **CDX-W4-002 — BLOCKING — Revocation can miss a newly opening WSS session.**  
   [lib.rs:895](<WORKTREE>/spikes/m0/SP-14/src/lib.rs:895) authenticates before registering the watch receiver. Revocation in that interval can find no watcher, or `send(true)` can fail with no receivers; the subsequent session subscribes without rechecking database revocation. Backlog transmission also precedes revocation selection. Coordinate authentication/subscription with revocation, recheck before streaming, and make backlog writes cancellable.

3. **CDX-W4-003 — BLOCKING — Deduplication is not atomic with command effects.**  
   [lib.rs:592](<WORKTREE>/spikes/m0/SP-14/src/lib.rs:592) checks for a receipt, releases the database lock, applies effects, and only then executes `INSERT OR IGNORE`. Two concurrent requests can both append messages or create approvals; ignoring the second receipt insertion does not undo duplicate effects. Commit command reservation, effects, and receipt in one transaction; verify simultaneous retries.

4. **CDX-W4-004 — BLOCKING — Lease handoff can leave an old controller authorized to write.**  
   [lib.rs:712](<WORKTREE>/spikes/m0/SP-14/src/lib.rs:712) reads the holder, releases the lock, then awaits PTY access before writing. Another device can acquire the lease during that interval. Serialize lease transfer and terminal writes under a shared authorization boundary, including revocation checks.

5. **CDX-W4-005 — BLOCKING — Snapshot recovery is incomplete for live reconnects.**  
   [lib.rs:924](<WORKTREE>/spikes/m0/SP-14/src/lib.rs:924) replays WSS events without checking the retained floor; broadcast lag is silently ignored. HTTP snapshots contain messages but omit approval state, while the client advances to the snapshot watermark. A reconnect can therefore miss approval transitions or silently lose events. Apply snapshot/gap handling to WSS and include the authoritative state needed to resume.

6. **CDX-W4-006 — BLOCKING — Windows evidence overstates tested guarantees.**  
   [cross_device_tests.rs:506](<WORKTREE>/spikes/m0/SP-14/tests/cross_device_tests.rs:506) discards the WSS timeout/result instead of asserting Close/EOF, yet emits `device_revocation_immediate_ok: true`. The suite never transfers the lease to the second device or verifies dedup receipts, artifacts, approvals, and lease after restart. Moreover, [shutdown_sync:1096](<WORKTREE>/spikes/m0/SP-14/src/lib.rs:1096) stops the listener without joining connection/PTY tasks, so reopening the database does not prove a clean process restart. Add explicit assertions and process-level restart coverage; narrow report/ADR claims until verified.

7. **CDX-W4-007 — NON-BLOCKING — Funnel rejection is not universal.**  
   [lib.rs:516](<WORKTREE>/spikes/m0/SP-14/src/lib.rs:516) serves manifest, service worker, and icon without inspecting ingress headers. These are public static assets, but this contradicts the blanket 403 claim. Apply router-wide middleware or qualify that claim.

8. **CDX-W4-008 — NON-BLOCKING — Report metrics do not match checked-in evidence.**  
   [report.md:26](<WORKTREE>/spikes/m0/SP-14/report.md:26) reports **2.44 ms / 59 µs**; both committed raw artifacts report **2.356 ms / 51 µs**. Reconcile or identify the separate run.

**Gate Recommendation: `REWORK_REQUIRED`**

The hardware block is honestly documented, but independent TLS, authorization, concurrency, continuity, and verification defects prevent `APPROVE_WAVE4_WINDOWS_PREP`.