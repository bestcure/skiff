# ADR-003: Agent CLI Adapter Capabilities & Per-CLI Constraints (Proposed)

- **Status**: Proposed (Pending M0 SP-04/SP-08, Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (SP-03, Track A Remediation)
- **Candidate Approach**: Multi-adapter CLI runtime (Headless Structured Stream primary, ConPTY Interactive fallback, fail-closed strict-JSON Capability Matrix)

## Context
Skiff must orchestrate existing authenticated CLIs (Claude Code, Codex CLI, AGY CLI) without API keys or credential copying, accurately tracking per-CLI support (`supported`, `unsupported`, `unknown`, `error`) from verifiable behavioral evidence (positive denial telemetry, strict JSON/AGY terminal `result` validation rejecting incomplete trailing steps, structural Codex MCP item validation, real process-termination `cancel` checks, undisclosed file-read SHA-256 parity, allowlist-sanitized shareable logs, explicit historical evidence limitations, and CRLF/LF parity on Windows) rather than help-flag discovery, substring matching, or absence-of-side-effect alone.

## Proposed Decision
1. Model each CLI behind a normalized **Adapter Capability Matrix** driven by deterministic fail-closed strict-JSON evidence:
   - **Claude Code (`2.1.341`)**: Headless `-p --output-format stream-json`, `--input-format stream-json` live multi-turn, `--mcp-config --strict-mcp-config`, `--resume`, `--permission-mode dontAsk --permission-prompts none`, `--restricted` (tool-level only), `stream-json` `Read` undisclosed-token `file` read, and `usage` verified.
   - **Codex CLI (`0.175.0`)**: `codex exec --json`, `codex exec resume`, `-i` image, `command_execution` undisclosed-token `file` read, `-s read-only` OS write denial, and `usage` verified; invoke `node codex.js` on Windows rather than `.cmd`. `codex queue` live delivery and protected-action approvals remain `unknown`; inline `exec` MCP failed (`error`) due to approval requirement.
   - **AGY CLI (`1.5.27` pre-probe / `1.5.28` R4)**: `-p --output-format stream-json` (validated via nested `init -> step_update -> result.status==SUCCESS` envelope), `stream-json` `read_file` undisclosed-token `file` read, `--resume`, workspace image read, and `agy usage --json` verified. `--input-format stream-json` (`"event"` schema), live MCP calls, protected-action `--mode` refusal (`unknown`), and `--sandbox` timeout (`error`) require targeted follow-up.
2. Treat `cancel` across all three CLIs in M0 as **forced process-tree termination (`taskkill /F /T`)**; graceful in-turn interruption remains to be verified in M2/SP-04.
3. Defer interactive ConPTY verification (`pty = unknown` for all three CLIs) to `SP-04` and real OS isolation verification to `SP-08`.
4. Never map `unknown`/`error`/`unsupported` capabilities to silent no-ops; expose actual adapter capabilities in Skiff's runtime and composer.

## Consequences & Limitations
- **Pros**: Proven end-to-end headless, stream, resume, file, image, forced-cancel, and usage support using existing subscriptions; fail-closed classifier regression tested.
- **Constraints**: Multiple advanced flags (`codex.live_input`, `codex.mcp`, `agy.live_input`, `agy.mcp`, `agy.approval`, `agy.sandbox`, and all `pty`) remain `unknown` or `error` until SP-04/SP-08/M2.
- **Alternatives**: Direct vendor SDK/HTTP APIs (rejected for P0 because existing CLI subscriptions with zero mandatory API keys are required).
