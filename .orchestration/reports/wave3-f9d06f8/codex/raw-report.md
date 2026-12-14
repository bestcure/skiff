**Verification: `HEAD == f9d06f8c1f50bee1f4830b4b714e263e46a0d945`; `SKIFF_FINAL_DESIGN/` unchanged against `main`.**

Round 2→HEAD contains 22 changed files; `SP-08-security-probe` is untouched. Working-tree status is clean. No repository files were created or edited. Git emitted an inaccessible global-ignore warning, but the verification commands completed successfully.

Review basis: source inspection and committed evidence. Tests were **not rerun** in this read-only review. Recorded results are SP-06 **3/3**, SP-07 **1/1**, SP-13 **2/2**; inspected SP-12 build evidence contains no `dead_code` warnings.

**Gate recommendation: `REWORK_REQUIRED`** — one residual SP-13 failure-preservation defect prevents unconditional closure.

| Prior finding | Disposition | Verification / remaining obligation |
|---|---|---|
| `CDX-W3R2-001` | **CLOSED** | SP-07 serializes flushes using `isFlushing`/`flushRequested`; acknowledgment filters only that `command_id` from the latest queue. Test delays A by 300ms, aborts B, directly checks persisted B, then verifies an empty queue and 3 user messages. |
| `CDX-W3R2-002` | **OPEN** | Requested main-file replacement changes are present, but target WAL deletion before publication leaves a failure-preservation hole; see `CDX-W3R3-001`. |
| `CDX-W3R2-003` / `CLD-W3R2-001` | **CLOSED** | Rogue test directly calls `TlsConnector.connect`, requires `BadSignature`/`Signature`, and checks successful matching-key TLS on `srv.addr`. No WebSocket failure is substituted for TLS evidence. |
| `CDX-W3R2-004` | **CLOSED** | SP-12 consumes the `Data(id)` field, updates the bottom visible rows, asserts `stream-token-29`, and accurately describes the timing proxies. |
| `CLD-W3R2-003`/`006`/`012` | **CLOSED within supplied polish scope** | Conditional `uluru` attribution and SP-12 code/report corrections are present. Individual original finding texts were not available for a broader claim. |
| `CLD-W3R2-008`/`009`/`011` | **CLOSED for specified edits; restore closure remains OPEN** | Immediate transaction, test-directory isolation, existing sentinel tests, staging and Win32 replacement implemented. Residual restore issue below still applies. |
| `CLD-W3-008` | **NON-BLOCKING CARRIED OVER** | Synthetic Funnel headers do not establish actual ingress protection. Official header verification and OS peer/socket checks remain M1/Wave 4 obligations. |
| `CLD-W3-009` | **CLOSED** | TLS signature delegation and direct negative/positive handshake controls verified. |
| `CLD-W3-010` | **NON-BLOCKING CARRIED OVER** | Payload-hash dedup conflicts, compacted `cursor=0` snapshot handling, and query-string token removal remain explicit M1 work. |
| `CLD-W3-011` | **NON-BLOCKING CARRIED OVER** | Mobile credential storage, actual multi-host routing, and physical-device visual/lifecycle validation remain constrained. |
| `CLD-W3-012` | **OPEN — traceability only, NON-BLOCKING** | Original finding text is absent from the supplied reference and was not located in repository records. No invented mapping or closure asserted. |
| `CLD-W3-013` | **NON-BLOCKING CARRIED OVER** | `0xc0000280` is observed/logged; test 3 asserts no external-file escape, not that exact status. Preserve this distinction in M1 broker validation. |
| `CLD-W3-014` | **CLOSED** | Current worktree is clean; no scratch artifacts introduced by this review. |

| Spike / ADR | Final verdict |
|---|---|
| `SP-08-security-probe` | **Acceptable, unchanged feasibility evidence only.** Formal `SP-08` stays **`REWORK_REQUIRED`**; real-agent L2/L3 **Not Verified**; unattended Autonomous/Custom **denied**. |
| `SP-10-gix-probe` | **Acceptable provisional comparison.** `uluru` MPL-2.0 attribution explicitly “will be added … if gix is selected.” Engine selection remains Proposed. |
| `SP-06 / ADR-010` | **Validated with Constraints**; ADR remains Proposed, with M1 protocol and real-ingress obligations retained. |
| `SP-07 / ADR-011` | **Validated with Constraints** for desktop mobile emulation; ADR remains Proposed. |
| `SP-12 / ADR-012` | **Validated with Constraints**; per-connection 60ms proxy delay and frame-based paint proxy accurately labeled. Targets **50MB / 200MB / 1.5s / 500ms unchanged**; warm-start miss and browser-memory warning retained. |
| `SP-13 / ADR-013` | **REWORK_REQUIRED** for restore failure preservation. Other inspected Windows recovery evidence remains usable; ADR remains Proposed. |
| Hardware/platform gates | **Blocked:** physical iPhone Safari/PWA and TLS/lifecycle behavior; real Tailscale direct/DERP/ingress; macOS/POSIX locking and recovery; physical reboot verification. Windows/emulation evidence does not clear these gates. |

**`CDX-W3R3-001` — BLOCKING — Target WAL is deleted before restore publication**

Location: [SP-13/src/lib.rs:489](<WORKTREE>/spikes/m0/SP-13/src/lib.rs:489).

`restore_from_backup` correctly holds an exclusive `.restore.lock`, reads the backup once, verifies its hash, writes PID+timestamp staging bytes, disables routines, checkpoints staging WAL, removes exact staging sidecars, and calls `MoveFileExW(REPLACE_EXISTING | WRITE_THROUGH)` without deleting the target main file.

However, it **also deletes the target’s `-wal` and `-shm` before `MoveFileExW`**. A crashed target can contain committed transactions only in its WAL. If execution stops or replacement fails after WAL deletion, the surviving main file no longer represents the intact previous database. The restore lock excludes other restores, not normal database users.

The sentinel test closes its database cleanly and exercises an early hash failure. It therefore does not cover this publication-stage failure window.

Required closure: enforce exclusive database ownership and safely recover/checkpoint the old target before publication, or implement a recoverable replacement protocol preserving its WAL state. Add a regression with committed, uncheckpointed target WAL and a publication failure/interruption; verify the old committed data survives. Update the report and ADR to state the enforced ownership requirement.

**`CDX-W3R3-002` — NON-BLOCKING — Missing `CLD-W3-012` source mapping**

Supply the original finding text/reference in the traceability record before marking that identifier closed. This documentation gap does not independently block Wave 3.

**Final gate: `REWORK_REQUIRED`**, specifically for `CDX-W3R3-001`; existing hardware and formal SP-08 restrictions remain unchanged.