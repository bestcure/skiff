# DEC-002: M0 Wave 1 Windows Scope Conditional Closure

- **Status**: Conditionally Accepted — Windows Scope Only (`2026-12-11`)
- **Branch**: `spike/m0-wave1`
- **Verified Candidate SHA (Pre-Rewrite / Post-Rewrite)**:
  - Pre-Rewrite Candidate SHA: `ea1c7b1f814615f7aee38b1622bfd01ebf68693d`
  - Post-Rewrite Candidate SHA: `4db7271e81af3b1c656cee287650f5c992ca75bb`
  - Identical Git Tree SHA: `4180af4b7683b13d14b7c2a2ed037cec320c0081`
- **Original Unmodified Verifier Verdicts (Preserved Verbatim)**:
  - **Codex CLI**: **`REWORK_REQUIRED`** ([codex/raw-report.md](../../.orchestration/reports/trackA-ea1c7b1/codex/raw-report.md))
  - **Claude Code CLI**: **`PASS_WITH_CONSTRAINTS`** ([claude/raw-report.md](../../.orchestration/reports/trackA-ea1c7b1/claude/raw-report.md))
  - **Track A Summary**: [SUMMARY.md](../../.orchestration/reports/trackA-ea1c7b1/SUMMARY.md)

---

## 1. Conditional Acceptance Scope (`SP-01`, `SP-02`, `SP-03`, `SP-05`)

Within the **Windows M0 technical validation boundary** (with `SP-01` & `SP-02` previously acceptable on Windows in Round 4), the following Track A remediations are accepted conditionally:

| Finding | Disposition | Condition / Verification Basis |
|---|---|---|
| **`CDX-021`** (High, `SP-05`) | **Conditionally Accepted (Windows Scope)** | Canonicalized `BackupStoreLock` (`share_mode(0)` `.backup-store.lock`) serializes publish + failure cleanup across processes and junction/`..` aliases, auto-releasing on crash; `12/12` integration tests passed. Follow-up `CLD-024` registered for M1 persistence suite. |
| **`CDX-024`** (Medium, `SP-05`) | **Accepted** | `crash_probe_backup_staging_abort` syncs durable checkpoint before `std::process::abort()` and returns `exit(42)` if aborted early; verified by positive/negative tests and Claude mutation checks. |
| **`CDX-014`** (Medium, `SP-03` / Provenance) | **Conditionally Accepted** | `09-live-input` argument capture + `stdin_payload_sha256` fixed for future runs; 19 preserved Round 0/1 partial logs disclosed honestly as `Historical Evidence Limitation` in [`provenance-manifest.json`](../../spikes/m0/provenance-manifest.json) (`--verify` ok). |
| **`CLD-021`** (Medium, `SP-03`) | **Accepted (Git History Cleaned)** | `sanitizeShareableLogContent()` (`sp03-allowlist-v1` + non-fixture Codex MCP redaction) sanitized committed `raw/` logs and full `d23f7e8..spike/m0-wave1` history (`ALL_BRANCHES_HISTORY_HITS=0`). Follow-up `CLD-026` tracked before public push. |
| **`CLD-024..027`** | **Registered as Follow-Up Requirements** | Tracked in [`.orchestration/FINDING_REGISTER.md`](../../.orchestration/FINDING_REGISTER.md) without re-opening Wave 1 rework loop. |

---

## 2. Combined Policy for Unresolved Finding `CDX-006` (Option A + Option B)

Codex maintained **`CDX-006` (Medium)** open (supported by overlapping Claude `CLD-025`) on 3 classifier/probe contract edge cases. Rather than repeating a full Wave 1 rework cycle, Skiff binds **both** design paths (`Option A + Option B`) as mandatory engineering contracts for `SP-04`, `SP-08`, and `M1 Agent Adapter`:

1. **Codex MCP Error Contract**: Require rejecting `mcp_tool_call` items where `item.result?.isError === true` (in addition to `status === "failed"` or `item.error != null`), preventing error explanations containing expected strings from elevating `mcp` to `supported`.
2. **Process Termination (`Cancel`) Contract**: Probe/adapter runners must explicitly log termination exit evidence (`kill_exit`) and confirm actual process-tree exit rather than suppressing `taskkill` errors. Classifiers must reject terminal failure completions (`turn.failed`, AGY `error`) so normal CLI failures are never conflated with successful cancellation.
3. **AGY Stream Integrity Contract**: Require mandatory structural keys (`step_index`, valid `state`, `result` strictly final) on every `step_update` and reject missing fields or unclosed active steps as `incomplete`/`failed`.
4. **Fail-Closed UI & Documentation Alignment**:
   - Any CLI capability lacking positive verified behavioral evidence **must remain `Unknown` or `Error`** (or be downgraded until re-verified).
   - Capability Matrix, Spike Report, and `ADR-003` (`Proposed`) must match conservatively without overclaiming validation.
   - Product UI (`M1+`) must NEVER surface or enable unverified adapter capabilities as supported.

---

## 3. Preserved Non-Windows & Unverified Constraints (No Substitution)

The following constraints remain explicitly **open / non-accepted** until dedicated validation:
- **macOS (`SP-01`, `SP-02`, `SP-04`, `SP-05`, `SP-08`, `SP-09`, `SP-12`, `SP-14`)**: **`Blocked`** — Windows results NEVER substitute for macOS ([macos-platform-repro.md](../verification/macos-platform-repro.md)).
- **POSIX Runtime & Persistence Locks (`#[cfg(not(windows))]`)**: Unimplemented / unverified (`flock` and POSIX mode stubs in `SP-01` & `SP-05`).
- **Windows Warm Startup 500ms Performance Target (`SP-02`)**: Hypothesis target **retained** (observed Release warm startup `567–683ms > 500ms`; optimization & release gate tracked in `SP-12` / `M1`).
- **Native Hardware Accelerator Suppression (`SP-02`)**: **Unverified** (`native_accelerator_suppression_verified: false` against `Ctrl+R`, `Ctrl+W`, `F5`, etc.).
