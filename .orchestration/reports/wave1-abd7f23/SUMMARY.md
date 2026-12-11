# M0 Wave 1 Independent Verification Summary (Round 0)

- **Candidate SHA**: `abd7f23eb4db8a357cadc08b76ab62e4e765296a`
- **Branch**: `spike/m0-wave1`
- **Generated At**: 2026-12-11T10:12:00+09:00
- **Overall Gate Status**: **`REWORK_REQUIRED`** (Codex reported 6 High Blocking Findings; Claude Code hit 900s `TIMEOUT`)

## 1. Execution Status & Integrity

| Stage | Status | Elapsed | Worktree Clean | Bypass Flags | Raw Artifact & SHA-256 |
|---|---|---|---|---|---|
| Preflight (`verify-orchestration-prereqs.ps1`) | `PASSED` (8/8 checks) | ~29s | `true` | `false` | [`preflight.json`](preflight.json) |
| Codex Independent Review (`invoke-codex-review.ps1`) | `COMPLETED` (`REWORK_REQUIRED`) | `285.6s` | `true` | `false` (`-s read-only`) | [`codex/raw-report.md`](codex/raw-report.md) (`3c787ba08bf2b9ff7909590cea23d070270e880c0c157143828273809d70fca0`) |
| Claude Code Independent Verification (`invoke-claude-verify.ps1`) | **`TIMEOUT`** (`REPORT=False`) | `900.6s` | `true` (`tracked_diff_empty: true`) | `false` (`dontAsk + disallowedTools`) | [`claude/raw-stream.jsonl`](claude/raw-stream.jsonl) (`2350957295ae468e890587ed5787a7e084421cce412460c7d035d83bcd28a6ef`) |

> **Claude Code Timeout Observation**: `claude/raw-stream.jsonl` (897,596 bytes) shows Claude Code completed independent execution of Wave 0, SP-01, SP-05, SP-03, and SP-02 (cold Rust/Tauri compiles + 5 warm runs) and was preparing its final report when the 900s process timeout triggered (`CLAUDE_STATUS=TIMEOUT EXIT=-1 REPORT=False`). Because no final `result` message was emitted, Claude Code verification is recorded strictly as **`TIMEOUT`** (not a pass).

## 2. Consolidated Findings (Unmodified Verifier Classification)

### 2.1 Blocking Findings (Critical: 0, High: 6 — Source: Codex)
All 6 High findings below are **implementation/harness/evidence defects within approved M0 Wave 1 scope** (none require altering `SKIFF_FINAL_DESIGN/` or relaxing security policy):

| ID | Source | Severity | Category | Location | Summary | Kind |
|---|---|---|---|---|---|---|
| `CDX-001` | `codex` | **High** | concurrency | `spikes/m0/SP-01/src/lib.rs:127`, `runtime.rs:137` | Lock publication (`exists` + `remove` + `rename`) is not mutually exclusive; inspect error branch deletes lock instead of failing closed | `risk` |
| `CDX-002` | `codex` | **High** | data-integrity | `spikes/m0/SP-01/src/bin/runtime.rs:244` | `next_seq = guard.len() + 1` causes sequence numbers to regress (`10001 -> 9002`) after `drain(0..1000)`, stalling `/events?after_seq=` catch-up | `reproduced` |
| `CDX-003` | `codex` | **High** | security | `spikes/m0/SP-01/run-sp01.ps1:14,143` | `Get-Process -Name runtime | Stop-Process -Force` kills unrelated `runtime` processes across worktrees/apps instead of tracking test-owned PID + creation time | `risk` |
| `CDX-004` | `codex` | **High** | concurrency | `spikes/m0/SP-05/src/lib.rs:175,273` | Multi-connection pool allows concurrent `pool.begin()` without serialized write mutex/queue; `report.md` claims "50 concurrent writes" though test loops sequentially | `risk` |
| `CDX-005` | `codex` | **High** | data-integrity | `spikes/m0/SP-05/src/lib.rs:348,359`, `ADR-004` | When all `events` are pruned (`min_seq=0, max_seq=0`), `resync_from_cursor` returns empty `DeltaEvents` instead of `SnapshotRequired`; durable watermark missing; snapshot payload not included | `risk` |
| `CDX-006` | `codex` | **High** | test-quality | `spikes/m0/SP-03/run-reprobes.mjs:218,258` | Generator predicates misclassify AGY `print_timeout` (`exit=3`) as `agy.sandbox=supported` and Claude pipe timeout as `claude.pty=supported` (committed JSON had manual fixes not reproduced by script) | `reproduced` |

### 2.2 Non-Blocking Findings (Medium: 8, Low: 1 — Source: Codex)
- **`CDX-007`** (Medium, `spec-compliance`): `SP-03` labels (`codex.live_input`, `agy.mcp`, `codex/agy.approval`, `cancel`) overstate discovery/`--help`/process-kill evidence as full behavioral support.
- **`CDX-008`** (Medium, `portability`): `run-sp01.ps1`, `setup-fixture.ps1`, `run-probes.mjs`, `run-reprobes.mjs` hardcode `<REPO_ROOT>` and user profile paths instead of resolving relative to `$PSScriptRoot` / `import.meta.dirname`.
- **`CDX-009`** (Medium, `security`): Committed `SP-03` raw logs (`raw/claude/01-auth.log`, etc.) retain Windows profile paths containing the personal username.
- **`CDX-010`** (Medium, `security`): `SP-01` writes `auth_token` in lockfile with default inherited OS permissions without enforcing/testing user-only ACLs.
- **`CDX-011`** (Medium, `test-quality`): `SP-02` synthetic `KeyboardEvent` dispatch does not prove native WebView2 accelerator suppression (`F5` missing); `firstPaintMs` / `domLoadedMs` labels overstate timing measurement points.
- **`CDX-012`** (Medium, `test-quality`): `SP-05` backup test asserts hardcoded `secrets_excluded: true` and dummy `"abc123sha"` without concurrent-write backup or actual blob restoration.
- **`CDX-013`** (Medium, `performance`): `SP-05` `resync_from_cursor` lacks pagination `LIMIT`, and `SP-03` `run-probes.mjs` buffers unbounded stdout/stderr strings.
- **`CDX-014`** (Medium, `test-quality`): `SP-01/report.md` cites PID `19140` / cursor `16` whereas committed `raw/` logs are from PID `28260` / cursor `23`; reports cite base SHA rather than implementation SHA.
- **`CDX-015`** (Low, `test-quality`): `SP-05` FTS5 benchmark compares slightly different predicates (`SQLite WAL` vs `SQLite`), checks hit counts once without ID equality or `< 3` char fallback tests.

### 2.3 Blocked / Unverified Items
- **SP-02 macOS Shell Verification**: **`Blocked`** (no macOS device locally accessible).
- **Claude Code Full Verification**: **`TIMEOUT`** at 900s (requires increased timeout e.g. `1800s` on next candidate SHA).

## 3. Next Action Required
- Review findings above and execute **Auto-Fix Round 1/3** within approved Wave 1 scope (fixing `CDX-001..CDX-015` implementation/script/hygiene/report defects + increasing Claude verification timeout to `1800s`), pin a **new Candidate SHA**, and run sequential Codex + Claude Code re-verification.
- **No ADR approval, Wave 2 entry, or M1 start is permitted** until rework passes independent verification and receives user approval.
