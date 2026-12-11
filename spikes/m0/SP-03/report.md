# SP-03 — Agent CLI Capability Matrix Spike Report (Round 4 Rework)

- **Spike ID**: SP-03
- **Provenance & Code Commit Policy**: See [../provenance-manifest.json](../provenance-manifest.json) (Round 4 candidate code commit recorded separately from Round 4 orchestration archive commit). Preserved Round 0/1 raw logs are explicitly distinguished from Round 4 re-probed `05-file.log` evidence.
- **Branch**: `spike/m0-wave1` (Rework Round 4 addressing `CDX-022`/`CLD-017`, `CDX-020`, `CDX-014`)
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

## 4. Key Constraints & Reproducibility Guarantees
1. **Strict Nested AGY Stream Classifier (`CDX-022` / `CLD-017`)**: `classifyAgyStream()` explicitly validates the AGY NDJSON schema (`init`, `step_update`, terminal `result`) and classifies runs cleanly as `ok`, `failed`, `incomplete`, or `unknown_event` — never matching raw `"SUCCESS"` substrings in intermediate deltas.
2. **Fresh Undisclosed-Token `05-file` Re-Probe (`CDX-020`)**: Round 4 executed [`run-file-reprobe.mjs`](run-file-reprobe.mjs) across Claude, Codex, and AGY with a random nonce stored exclusively in `hello.txt` (`expected_token_sha256=1a6e05dbad5e8691d2b990a1165d29e7c229d9df6bc983b0e2ea4d86667981ea`). All 3 logs verify exact sanitized `COMMAND:` headers (zero `...`), positive parsed file-read tool telemetry, and exact SHA-256 output parity.
3. **Preserved vs Fresh Evidence Scope (`CDX-014`)**: `run-probes.mjs`, `run-reprobes.mjs`, and `run-file-reprobe.mjs` emit full sanitized argument vectors (`formatCmd()`); live-input probes use deterministic stdin JSON payloads (`LIVE_TOKEN_111` / `LIVE_TOKEN_222`). Older non-`05-file` Round 0/1 raw logs (16 headers) retain historical `...` displays because those earlier runs were preserved rather than unnecessarily re-executed, and are catalogued with per-file hashes in [`../provenance-manifest.json`](../provenance-manifest.json).
4. **Interactive PTY & Unexercised Flows**: Piped checks leave `pty` (`all 3`), `codex.live_input`, `codex.approval`, `agy.mcp`, `agy.approval`, and `agy.live_input` as `unknown`, plus `codex.mcp` and `agy.sandbox` as `error` until verified in SP-04/SP-08/M2.

## 5. Raw Evidence
- Classifier Regression Test Log (LF/CRLF parity, nested AGY stream states, undisclosed `05-file`, negative security, truncation boundary): [`raw/classifier-tests.log`](raw/classifier-tests.log)
- Capability Matrix JSON: [`raw/capability-matrix.json`](raw/capability-matrix.json)
- Claude logs (12 files; `05-file.log` fresh Round 4): [`raw/claude/`](raw/claude/)
- Codex logs (12 files; `05-file.log` fresh Round 4): [`raw/codex/`](raw/codex/)
- AGY logs (12 files; `05-file.log` fresh Round 4): [`raw/agy/`](raw/agy/)
