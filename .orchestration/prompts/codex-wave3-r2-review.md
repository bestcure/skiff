# Independent Codex Re-Review — M0 Wave 3 Round 2 (Targeted Remediation)

You are **Codex**, acting as the **independent code, architecture, security, and performance reviewer** for Skiff.
You are running in an **isolated read-only Git worktree**. Do NOT edit or create any repository files.

## Mandatory Preconditions
1. Verify `git rev-parse HEAD` equals **`{{CANDIDATE_SHA}}`**.
2. Verify `git diff main -- SKIFF_FINAL_DESIGN` is **empty**.
3. Check the Round 1 -> Round 2 diff (`git diff ba91b417aa4fd3c725b51043b83acc7bae72294b..HEAD --stat`) and confirm `SP-08-security-probe` was untouched (`Acceptable` in Round 1, while formal `SP-08` stays `REWORK_REQUIRED`, real-agent `L2`/`L3` = `Not Verified`, unattended `Autonomous`/`Custom` denied).

## Targeted Verification of All Round 1 Findings

Verify whether EVERY prior finding (`CDX-W3-001`..`013` and `CLD-W3-001`..`014`) is resolved or if any new Blocking defect was introduced:

1. **`SP-06` + `ADR-010` (`CDX-W3-001`..`004`)**:
   - `CDX-W3-001`: Confirm `complete_pairing` generates full 128-bit UUIDv4 `device_id`, rejects collisions, cross-verifies `rec.token_hash == token_hash` in `authenticate()`, and tests 8 concurrent mixed-role pairings without collision.
   - `CDX-W3-002`: Confirm `PinnedCertVerifier` delegates TLS 1.2/1.3 signatures to `rustls::crypto::ring` and `RogueCertResolver` over-the-wire forged handshake test fails when private key mismatches pinned cert.
   - `CDX-W3-003`: Confirm `RemoteBindPolicy::validate` rejects globally routable IPs (`8.8.8.8`), funnel guard middleware runs across `/api/host-info`, `/api/pairing/complete`, and authenticated endpoints, and report/ADR accurately scope loopback + policy/header evidence vs Wave 4 physical interface/Funnel testing.
   - `CDX-W3-004`: Confirm `handle_ws_connection` cancels BOTH initial replay sends and slow-consumer sleep/writes via `tokio::select! { biased; ... }` vs `revoke_rx.changed()`, tested by `< 1s` cancellation under `4000ms` slow writer stall. Also confirm negative envelope (`protocol_version`/`host_id`/`actor_device_id`) assertions.

2. **`SP-07` + `ADR-011` (`CDX-W3-005`, `CDX-W3-013`)**:
   - `CDX-W3-005`: Confirm `app.js` persists `{ command_id, payload }` to `localStorage` **before** `fetch`, removes only on `2xx` ack, handles both `snapshot_required` and `backpressure_snapshot_required`, and Playwright tests real request abortion (`page.route("**/api/commands", r => r.abort("failed"))`) -> queue preserved -> restore single deduplicated delivery.
   - `CDX-W3-013` / `CLD-W3-011`: Confirm normative `#17171c` / `#c5c8ed` tokens, safe `textContent` approval DOM rendering (no `innerHTML`), wired Demo Fixture host selector handler, and honest `--ignore-certificate-errors` / `Blocked` physical iPhone disclosure.

3. **`SP-10-gix-probe` (`CDX-W3-011`, `CDX-W3-012`, `CLD-W3-001`, `CLD-W3-007`)**:
   - Confirm `SP-10-gix-probe/src/main.rs` actually calls & asserts `gix::Repository::add_worktree` + `remove_worktree(Force::Never)` (dirty rejection + clean removal), asserts 500-OID parity BOTH before and after commit-graph, propagates status iterator errors, accurately documents transitive licenses (`MPL-2.0` `uluru`, `Zlib`, permissive) in `report.md`, and avoids broken `ADR-008` relative links.

4. **`SP-12` + `ADR-012` (`CDX-W3-009`, `CDX-W3-010`, `CLD-W3-002`..`006`)**:
   - Confirm concurrent `tokio::join!` bounded flood + consumer-received `TruncationMarker` + simultaneous `Critical` lane dispatch, real `Arc<Semaphore>` admission tightening (`4 -> 1 -> paused`) with `tasks_spawned == tasks_joined`, `JoinSet` soak tracking, separate child PTY process memory accounting, real in-process ADE handler vs loopback HTTPS E2E vs actual 60ms forwarding TCP proxy latencies (zero synthetic constant addition), `double-rAF` post-paint measurement labeling in `bench.mjs`, and committed `raw/sp12-bench.log` + `raw/sp12-benchmark.json`. Confirm initial targets `50MB`/`200MB`/`1.5s`/`500ms` stay UNCHANGED.

5. **`SP-13` + `ADR-013` (`CDX-W3-006`..`008`, `CLD-W3-012`)**:
   - Confirm Win32 kernel-exclusive `share_mode(0)` runtime lock guard + 6-way simultaneous process contention test (`1` winner / `5` exit 3) + fail-closed `ERROR_ACCESS_DENIED` handling.
   - Confirm single-read SHA-256 verification into exclusive staging DB + atomic rename without second read of `backup.sqlite` (`CDX-W3-007`).
   - Confirm real `--ui-client` child exit survival, real `--crash-mid-tx` child `child.kill()` WAL rollback + `interrupted` reconciliation, and `auto_retry_eligible = 1 -> 0` transition check.

## Finding Classification Policy & Output Format
Classify every remaining or new finding explicitly as **`[BLOCKING]`** or **`[NON-BLOCKING]`** per Spike criteria; keep all ADRs **`Proposed`** and confirm zero M1 dirs (`apps/`, `crates/`, `packages/`) and zero privacy leaks.
Output:
1. Verification Header (`HEAD == {{CANDIDATE_SHA}}`, clean `SKIFF_FINAL_DESIGN/`).
2. Prior Findings Disposition Table (`CDX-W3-001`..`013` + `CLD-W3-001`..`003`: `CLOSED` | `OPEN` | `DOWNGRADED`).
3. Updated Per-Spike & ADR Verdicts Table (`Acceptable` | `Needs Rework` | `Blocked`).
4. Any Residual / New Structured Findings (`CDX-W3R2-xxx`).
5. Gate Recommendation: `APPROVE_WAVE3_EVIDENCE` | `REWORK_REQUIRED` | `BLOCKED`.
