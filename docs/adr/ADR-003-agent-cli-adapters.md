# ADR-003: Agent CLI Adapter Capabilities & Per-CLI Constraints (Proposed)

- **Status**: Proposed (Pending M0 SP-04/SP-08, Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (SP-03)
- **Candidate Approach**: Multi-adapter CLI runtime (Headless Structured Stream primary, ConPTY Interactive fallback, explicit per-CLI capability matrix)

## Context
Skiff must orchestrate existing authenticated CLIs (Claude Code, Codex CLI, AGY CLI) without requiring API keys or copying credentials, while accurately surfacing what each CLI supports per version/OS (`supported`, `unsupported`, `unknown`, `error`).

## Proposed Decision
1. Model each CLI behind a normalized **Adapter Capability Matrix** rather than assuming uniform flags/protocols:
   - **Structured Stream Adapter (Primary)**:
     - Claude Code: `-p --output-format stream-json --verbose` (+ `--input-format stream-json` for live multi-turn, `--mcp-config --strict-mcp-config` for ADE MCP bridge).
     - Codex CLI: `codex exec --json` + `codex exec resume` + `codex queue --thread` for live queue; resolve Windows npm `codex.js` shim cleanly.
     - AGY CLI: `-p --output-format stream-json` + `--resume <conversation_id>`; evaluate `agy acp` vs `-p` for ADE MCP/live-input in M2/M5.
   - **Interactive PTY Adapter (Fallback / Terminal Pane)**: Deferred to `SP-04` ConPTY verification for all three CLIs.
2. Treat **Approval & Sandbox flags** per CLI explicitly (`02-architecture.md` Security Separation):
   - Codex `-s read-only` provides OS-level write denial on Windows (`SP-08` will test symlink/secret/network boundaries).
   - Claude `--restricted` provides tool-level confinement (not OS sandbox); unattended autonomous execution remains blocked unless real OS isolation is verified.
   - Codex inline `-c mcp_servers` in `exec` mode failed with approval-required error; ADE MCP bridge integration for Codex must test trusted config / `app-server` / `exec-server` in M5.
3. Never map unsupported capabilities (e.g., AGY missing `-i` image attachment flag, AGY unverified `stream-json` input `"event"` schema) to silent no-ops; expose capability flags in UI Composer.

## Consequences & Limitations
- **Pros**: Proven end-to-end headless, stream, resume, file, image, cancel, and usage support using existing subscriptions across all 3 CLIs.
- **Constraints**: Interactive PTY behavior (`unknown` for all 3), AGY `--input-format stream-json` schema (`unknown`), AGY `--sandbox` timeout (`error`), and Codex `exec` MCP approval (`error`) require targeted follow-up before M2/M5.
- **Alternatives**: Direct vendor SDK/HTTP APIs (rejected for P0 because user requires existing CLI subscriptions with zero mandatory API keys).
