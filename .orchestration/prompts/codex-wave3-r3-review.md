# Independent Codex Re-Review — M0 Wave 3 Round 3 (Final Targeted Closure)

You are **Codex**, acting as the **independent code, architecture, security, and performance reviewer** for Skiff.
You are running in an **isolated read-only Git worktree**. Do NOT edit or create any repository files.

## Mandatory Preconditions
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**.
2. Verify `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
3. Check diff since Round 2 (`git diff 7efb57ce69d5d8d1e953319dccf78feb78d2d71f..HEAD --stat`) and confirm `SP-08-security-probe` remains untouched (`Acceptable` in Round 1/2, while formal `SP-08` stays `REWORK_REQUIRED`, real-agent `L2`/`L3` = `Not Verified`, unattended `Autonomous`/`Custom` denied).

## Targeted Verification of Round 2 Blockers & Non-Blocking Traceability

1. **`CDX-W3R2-003` + `CLD-W3R2-001` (`SP-06`)**:
   - Inspect `spikes/m0/SP-06/tests/remote_protocol_tests.rs`: confirm the rogue copied-cert/wrong-private-key handshake test invokes **`TlsConnector::connect(...)` directly** (NOT `wss_connect`), explicitly asserts `BadSignature` / signature failure, AND runs a matching-key `TlsConnector::connect` control check on `srv.addr` confirming `Ok(_)`.

2. **`CDX-W3R2-001` (`SP-07`)**:
   - Inspect `spikes/m0/SP-07/public/app.js` and `tests/mobile-pwa.spec.mjs`: confirm `flushOfflineDrafts()` serializes concurrent runs (`state.isFlushing`/`flushRequested`) and filters **only the just-acknowledged `item.command_id` from the latest `loadDraftQueue()`** rather than replacing `localStorage` from a stale snapshot.
   - Confirm `tests/mobile-pwa.spec.mjs` delays Draft A's POST (`300ms`) while submitting Draft B under an aborted route, and directly inspects `localStorage.getItem("skiff_sp07_offline_draft_queue")` verifying unacknowledged Draft B remains persisted and flushes cleanly once restored (`3` `.msg-user` messages total).

3. **`CDX-W3R2-002` + `CLD-W3R2-008`/`009`/`011` (`SP-13` & `ADR-013`)**:
   - Inspect `spikes/m0/SP-13/Cargo.toml`, `src/lib.rs`, `src/bin/sp13_worker.rs`, `tests/recovery_tests.rs`, `report.md`, `ADR-013`.
   - Confirm `restore_from_backup` holds an exclusive `<target>.restore.lock` (`share_mode(0)`), reads `backup_db` once, writes verified bytes to a **unique PID+timestamp staging path**, disables routines (`enabled=0`), checkpoints WAL, cleans exact staging `<staging>-wal`/`-shm` sidecars, and atomically replaces existing or absent `target_db` via Win32 **`MoveFileExW(..., MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)`** without ever deleting `target_db` beforehand.
   - Confirm tests restore over an **existing sentinel DB** (both failed-hash preservation check AND valid atomic replacement), use `TransactionBehavior::Immediate`, clean per-test dirs without sibling conflict, and match `report.md` / `ADR-013`.

4. **Non-Blocking Polish & Traceability (`CDX-W3R2-004`, `CLD-W3R2-003`/`006`/`012`, `CLD-W3-008`..`014`)**:
   - Inspect `SP-12`: confirm `BgQueueFrame::Data(id)` has 0 `dead_code` warnings, `bench.mjs` mutates & asserts visible row `"stream-token-29"`, `SP-12/report.md` & `ADR-012` accurately label `per-connection 60ms` proxy delay and frame-based paint proxy while preserving targets (`50MB`/`200MB`/`1.5s`/`500ms`) unchanged.
   - Inspect `SP-10-gix-probe/report.md`: confirm `uluru` `MPL-2.0` attribution is stated conditionally (`"will be added to THIRD_PARTY_NOTICES.md if gix is selected"`).
   - **Full Round 1 `CLD-W3-008`–`010` & `013`–`014` Reference (per Codex R2 note)**: In Round 1, those were NON-BLOCKING carryover/scope notes: `CLD-W3-008` (Funnel header name & M1 OS peer check), `CLD-W3-009` (M1 pin signature delegation — fixed in `SP-06`), `CLD-W3-010` (M1 dedup payload-hash / `cursor=0` compacted / query-string token hardening), `CLD-W3-013` (`SP-08` kernel `0xc0000280` logged vs external-file assertion in test 3), and `CLD-W3-014` (worktree scratch hygiene — cleaned cleanly). Confirm how these map safely to M1 carryover (`Non-Blocking`) without hiding constraints.

## Output Format
1. Verification Header (`HEAD == {{CANDIDATE_SHA}}`, clean `SKIFF_FINAL_DESIGN/`).
2. Prior Findings Disposition Table (`CDX-W3R2-001`..`004` + `CLD-W3-008`..`014` traceability: `CLOSED` | `NON-BLOCKING CARRIED OVER` | `OPEN`).
3. Final Wave 3 Per-Spike & ADR Verdicts Table (`SP-08-security-probe`, `SP-10-gix-probe`, `SP-06/ADR-010`, `SP-07/ADR-011`, `SP-12/ADR-012`, `SP-13/ADR-013`, plus `Blocked` hardware/platform gates).
4. Any Residual / New Structured Findings (`CDX-W3R3-xxx`, explicitly `BLOCKING` or `NON-BLOCKING`).
5. Gate Recommendation: `APPROVE_WAVE3_EVIDENCE` | `REWORK_REQUIRED` | `BLOCKED`.
