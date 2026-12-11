# SP-03 — Agent CLI Capability Matrix Spike Report (Track A Remediation)

- **Spike ID**: SP-03
- **Provenance & Code Commit Policy**: See [../provenance-manifest.json](../provenance-manifest.json) (Track A remediation over `4a2e999231486baea66951f8f100bb0b2e5e7572`). Shareable logs in `raw/` were sanitized via `sanitizeShareableLogContent()` (`CLD-021`); local unredacted backups are retained outside Git under `tmp/local-raw-backup/`.
- **Branch**: `spike/m0-wave1` (Track A remediation addressing `CDX-006`, `CDX-014`, `CLD-021`)
- **Environment (Probed Host)**: Windows 11 (`10.0.26300.0`, `x86_64`), Node `v24.13.0`
  - **Claude Code**: `2.1.341 (Claude Code)` (parsed from [`raw/claude/03-stream.log`](raw/claude/03-stream.log); `05-file.log` re-probed `2026-12-11T03:07:14Z`)
  - **Codex CLI**: `codex-cli 0.175.0` (parsed from [`raw/codex/02-headless.log`](raw/codex/02-headless.log); `05-file.log` re-probed `2026-12-11T03:07:14Z`)
  - **AGY CLI**: pre-probe `1.5.27` recorded in [`../wave0-env/raw/agy-cli-check.log`](../wave0-env/raw/agy-cli-check.log); Round 4 host version `1.5.28` (`05-file.log` re-probed `2026-12-11T03:07:14Z`)
- **Verdict**: **Validated with Constraints**

## 1. Objective
Empirically probe 13 capabilities (`auth`, `headless`, `stream`, `pty`, `resume`, `image`, `file`, `mcp`, `approval`, `live_input`, `cancel`, `sandbox`, `usage`) across all three installed CLIs using existing authenticated subscriptions (no API keys, no credential copying, zero PII/username leaks) against disposable fixtures (`hello.txt`, `sample.png`, `echo-mcp.mjs`, temp Git repo), with deterministic strict-JSON fail-closed matrix classification reproduced directly from raw logs.

## 2. Commands & Fixtures
- Fixture setup (worktree-portable via `$PSScriptRoot`): [`setup-fixture.ps1`](setup-fixture.ps1), [`echo-mcp.mjs`](echo-mcp.mjs)
- Shared portable helpers, strict NDJSON/JSON parser, SHA-256 helper & redactor (2 MB capture cap + `C:\Users\<REDACTED_USER>`): [`lib-probes.mjs`](lib-probes.mjs)
- Probe runners: [`run-probes.mjs`](run-probes.mjs), [`run-reprobes.mjs`](run-reprobes.mjs), Round 4 undisclosed-token file re-probe [`run-file-reprobe.mjs`](run-file-reprobe.mjs)
- Fail-closed strict-schema deterministic classifier & in-memory regression test: [`classify-matrix.mjs`](classify-matrix.mjs), [`test-classifier.mjs`](test-classifier.mjs)
- Machine-readable matrix: [`raw/capability-matrix.json`](raw/capability-matrix.json)

## 3. Observed Capability Matrix (Reproduced 1:1 by `classify-matrix.mjs`)

| Capability | Claude Code (`2.1.341`) | Codex CLI (`0.175.0`) | AGY CLI (`1.5.27` preserved / `1.5.28` R4) |
|---|---|---|---|
| `auth` | `supported` (claude.ai team subscription, no API key) | `supported` (`codex login status`) | `supported` (`agy usage --json` active) |
| `headless` | `supported` (`-p --output-format text`) | `supported` (`codex exec --ephemeral -s read-only`) | `supported` (`-p --output-format text`) |
| `stream` | `supported` (NDJSON `--output-format stream-json`) | `supported` (JSONL `codex exec --json`) | `supported` (nested envelope `init -> step_update -> result.status==SUCCESS`) |
| `pty` | `unknown` (piped stdio timed out; ConPTY in SP-04) | `unknown` (refused non-TTY `TERM=dumb`; ConPTY in SP-04) | `unknown` (piped stdio timed out; ConPTY in SP-04) |
| `resume` | `supported` (`--resume <session_id>`, recalled `SKIFF_NONCE_7319`) | `supported` (`codex exec resume <thread_id>`, recalled `SKIFF_NONCE_8420`) | `supported` (`--resume <conversation_id>`, recalled `SKIFF_NONCE_9531`) |
| `image` | `supported` (Read `sample.png` → `SKIFF42`) | `supported` (`-i sample.png` → `SKIFF42`) | `supported` (workspace file read `sample.png` → `SKIFF42`; no `-i` attachment flag) |
| `file` | `supported` (R4 fresh reprobe: undisclosed nonce in `hello.txt`, verified `Read` `tool_use` + `tool_result` + SHA-256 response parity) | `supported` (R4 fresh reprobe: undisclosed nonce in `hello.txt`, verified `command_execution` `Get-Content` + SHA-256 response parity) | `supported` (R4 fresh reprobe: undisclosed nonce in `hello.txt`, verified `stream-json` `read_file` `DONE` step + SHA-256 response parity) |
| `mcp` | `supported` (`--mcp-config --strict-mcp-config` → `SKIFF_MCP_ECHO:PING42`) | **`error`** (discovered `sp03.skiff_sp03_echo`, failed in `exec`: `MCP tool call requires approval, but approval policy is never`) | **`unknown`** (only empty `agy mcp list` observed; live MCP tool call unexercised) |
| `approval` | `supported` (`dontAsk` + `--permission-prompts none` denied `Write`) | **`unknown`** (`approval_policy=never` accepted on read-only turn; protected-action approval in `exec` failed in `mcp`) | **`unknown`** (`--mode plan` accepted on read-only prompt; protected-action refusal unexercised) |
| `live_input` | `supported` (2-turn `--input-format stream-json` recalled `LIVE_TOKEN_111`) | **`unknown`** (`codex queue --help` discovery only; live thread delivery unexercised; `exec` lacks stream stdin) | **`unknown`** (`--input-format stream-json` exists, rejected `type=user` with `missing the "event" field`) |
| `cancel` | `supported` (constraint: forced `taskkill /F /T` in `1.10s`; graceful model turn interrupt unverified) | `supported` (constraint: forced `taskkill /F /T` in `2.06s`; graceful turn interrupt unverified) | `supported` (constraint: forced `taskkill /F /T` in `3.30s`; graceful turn interrupt unverified) |
| `sandbox` | `supported` (`--restricted` removed Bash/WebFetch and blocked `Write`; tool-level, not OS isolation) | `supported` (`-s read-only` triggered OS `UnauthorizedAccessException`) | **`error`** (`--sandbox --mode auto` hit `print_timeout` `exit=3` at 20s; denial unconfirmed) |
| `usage` | `supported` (`usage` object in `result`) | `supported` (`turn.completed.usage`) | `supported` (`agy usage --json` + per-turn `usage`) |

## 4. Key Constraints, Reproducibility & Historical Evidence Limitations
1. **Strict Classifier Checks (`CDX-006`, `CDX-022` / `CLD-017`)**:
   - `classifyAgyStream()` validates the AGY NDJSON envelope (`init`, `step_update`, terminal `result`), rejects trailing events or unfinished `ACTIVE` steps after/before `result`, and requires strictly one terminal `result` at stream end.
   - `verifyCodexMcpSuccess()` requires a completed non-error `mcp_tool_call` item + matching `agent_message` text (never matching error payloads).
   - `verifyCancelTermination()` requires non-timed-out kill with `killedAtMs > 0`, non-zero exit code or signal termination, absence of kill-failure errors, and absence of normal turn completion (`result` / `turn.completed`).
2. **Allowlist Sanitization for Shareable Logs (`CLD-021`)**: `sanitizeShareableLogContent()` (`sp03-allowlist-v1` + non-fixture Codex MCP server-name redaction) strips personal `mcp_servers`, `skills`, `slash_commands`, `plugins`, `agents`, `memory_paths`, `powershell_path`, `messaging_socket_path`, and non-fixture Codex startup warnings from `raw/` shareable logs while retaining exact local copies outside Git in gitignored `tmp/local-raw-backup/`.
3. **Fresh Undisclosed-Token `05-file` Re-Probe (`CDX-020`)**: Round 4 executed [`run-file-reprobe.mjs`](run-file-reprobe.mjs) across Claude, Codex, and AGY with a random nonce stored exclusively in `hello.txt` (`expected_token_sha256=1a6e05dbad5e8691d2b990a1165d29e7c229d9df6bc983b0e2ea4d86667981ea`). All 3 logs verify exact sanitized `COMMAND:` headers (zero `...`), positive parsed file-read tool telemetry, and exact SHA-256 output parity.
4. **Historical Evidence Limitation (`CDX-014`)**:
   - `run-probes.mjs` (updated for `09-live-input` full `formatCmd("claude", liArgs)` + `stdin_payload_sha256`), `run-reprobes.mjs`, and `run-file-reprobe.mjs` emit complete sanitized argument vectors on fresh runs.
   - **Preserved Round 0/1 Logs**: Earlier raw captures preserved under `raw/` retain historical `COMMAND:` headers without retroactively rewriting or fabricating those runs: `claude/{03-stream,04-resume,06-image,07-mcp,08-approval,09-live-input,10-cancel,11-sandbox}.log`, `codex/{04-resume,06-image,07-mcp,08-approval,10-cancel,11-sandbox}.log`, and `agy/{04-resume,06-image,08-approval,10-cancel,11-sandbox}.log` contain abbreviated `...` prompts/flags or omitted runtime flags (e.g., `claude/09-live-input.log` omitted `--verbose --no-session-persistence --tools ""` in the Round 0 log). All such files are explicitly tagged in [`../provenance-manifest.json`](../provenance-manifest.json).
5. **Interactive PTY & Unexercised Flows**: Piped checks leave `pty` (`all 3`), `codex.live_input`, `codex.approval`, `agy.mcp`, `agy.approval`, and `agy.live_input` as `unknown`, plus `codex.mcp` and `agy.sandbox` as `error` until verified in SP-04/SP-08/M2.

## 5. Raw Evidence
- Classifier Regression Test Log (LF/CRLF parity, nested AGY stream states, undisclosed `05-file`, negative security, truncation boundary): [`raw/classifier-tests.log`](raw/classifier-tests.log)
- Capability Matrix JSON: [`raw/capability-matrix.json`](raw/capability-matrix.json)
- Claude logs (12 files; `05-file.log` fresh Round 4): [`raw/claude/`](raw/claude/)
- Codex logs (12 files; `05-file.log` fresh Round 4): [`raw/codex/`](raw/codex/)
- AGY logs (12 files; `05-file.log` fresh Round 4): [`raw/agy/`](raw/agy/)
