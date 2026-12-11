# SP-03 — Agent CLI Capability Matrix Spike Report (Round 3 Rework)

- **Spike ID**: SP-03
- **Parent Revision Tested**: `e41ff493e5a3a83b723cf4381c7ad517bb22c65e` -> classifier & harness fixes verified on `2026-12-11` (`spike/m0-wave1`)
- **Branch**: `spike/m0-wave1` (Rework Round 3 addressing `CDX-006`, `CDX-014`, `CDX-020`, `CLD-014`)
- **Environment (Probed Host)**: Windows 11 (`10.0.26300.0`, `x86_64`), Node `v24.13.0`
  - **Claude Code**: `2.1.341 (Claude Code)` (parsed from [`raw/claude/03-stream.log`](raw/claude/03-stream.log))
  - **Codex CLI**: `codex-cli 0.175.0` (parsed from [`raw/codex/02-headless.log`](raw/codex/02-headless.log))
  - **AGY CLI**: unlogged inside SP-03 raw probe files; pre-probe check recorded `1.5.27` in [`../wave0-env/raw/agy-cli-check.log`](../wave0-env/raw/agy-cli-check.log) (Claude Code verification later observed AGY `1.5.28` installed)
- **Verdict**: **Validated with Constraints**

## 1. Objective
Empirically probe 13 capabilities (`auth`, `headless`, `stream`, `pty`, `resume`, `image`, `file`, `mcp`, `approval`, `live_input`, `cancel`, `sandbox`, `usage`) across all three installed CLIs using existing authenticated subscriptions (no API keys, no credential copying, zero PII/username leaks) against disposable fixtures (`hello.txt`, `sample.png`, `echo-mcp.mjs`, temp Git repo), with deterministic strict-JSON fail-closed matrix classification reproduced directly from raw logs.

## 2. Commands & Fixtures
- Fixture setup (worktree-portable via `$PSScriptRoot`): [`setup-fixture.ps1`](setup-fixture.ps1), [`echo-mcp.mjs`](echo-mcp.mjs)
- Shared portable helpers, strict NDJSON/JSON parser & redactor (2 MB capture cap + `C:\Users\<REDACTED_USER>`): [`lib-probes.mjs`](lib-probes.mjs)
- Probe runners: [`run-probes.mjs`](run-probes.mjs), [`run-reprobes.mjs`](run-reprobes.mjs)
- Fail-closed strict-schema deterministic classifier & in-memory regression test: [`classify-matrix.mjs`](classify-matrix.mjs), [`test-classifier.mjs`](test-classifier.mjs)
- Machine-readable matrix: [`raw/capability-matrix.json`](raw/capability-matrix.json)

## 3. Observed Capability Matrix (Reproduced by `classify-matrix.mjs`)

| Capability | Claude Code (`2.1.341`) | Codex CLI (`0.175.0`) | AGY CLI (unlogged in SP-03 logs) |
|---|---|---|---|
| `auth` | `supported` (claude.ai team subscription, no API key) | `supported` (`codex login status`) | `supported` (`agy usage --json` active) |
| `headless` | `supported` (`-p --output-format text`) | `supported` (`codex exec --ephemeral -s read-only`) | `supported` (`-p --output-format text`) |
| `stream` | `supported` (NDJSON `--output-format stream-json`) | `supported` (JSONL `codex exec --json`) | `supported` (NDJSON `step_update` + `result`) |
| `pty` | `unknown` (piped stdio timed out; ConPTY in SP-04) | `unknown` (refused non-TTY `TERM=dumb`; ConPTY in SP-04) | `unknown` (piped stdio timed out; ConPTY in SP-04) |
| `resume` | `supported` (`--resume <session_id>`, recalled `SKIFF_NONCE_7319`) | `supported` (`codex exec resume <thread_id>`, recalled `SKIFF_NONCE_8420`) | `supported` (`--resume <conversation_id>`, recalled `SKIFF_NONCE_9531`) |
| `image` | `supported` (Read `sample.png` → `SKIFF42`) | `supported` (`-i sample.png` → `SKIFF42`) | `supported` (workspace file read `sample.png` → `SKIFF42`; no `-i` attachment flag) |
| `file` | `supported` (`hello.txt` → `SKIFF_SP03_FILE_TOKEN_9481`, `num_turns >= 2`; tool payload omitted from JSON result) | `supported` (`hello.txt` → `SKIFF_SP03_FILE_TOKEN_9481` verified in `command_execution` output) | `supported` (`hello.txt` → `SKIFF_SP03_FILE_TOKEN_9481`; `--output-format json` omits tool transcript) |
| `mcp` | `supported` (`--mcp-config --strict-mcp-config` → `SKIFF_MCP_ECHO:PING42`) | **`error`** (discovered `sp03.skiff_sp03_echo`, failed in `exec`: `MCP tool call requires approval, but approval policy is never`) | **`unknown`** (only empty `agy mcp list` observed; live MCP tool call unexercised) |
| `approval` | `supported` (`dontAsk` + `--permission-prompts none` denied `Write`) | **`unknown`** (`approval_policy=never` accepted on read-only turn; protected-action approval in `exec` failed in `mcp`) | **`unknown`** (`--mode plan` accepted on read-only prompt; protected-action refusal unexercised) |
| `live_input` | `supported` (2-turn `--input-format stream-json` recalled `LIVE_TOKEN_111`) | **`unknown`** (`codex queue --help` discovery only; live thread delivery unexercised; `exec` lacks stream stdin) | **`unknown`** (`--input-format stream-json` exists, rejected `type=user` with `missing the "event" field`) |
| `cancel` | `supported` (constraint: forced `taskkill /F /T` in `1.10s`; graceful model turn interrupt unverified) | `supported` (constraint: forced `taskkill /F /T` in `2.06s`; graceful turn interrupt unverified) | `supported` (constraint: forced `taskkill /F /T` in `3.30s`; graceful turn interrupt unverified) |
| `sandbox` | `supported` (`--restricted` removed Bash/WebFetch and blocked `Write`; tool-level, not OS isolation) | `supported` (`-s read-only` triggered OS `UnauthorizedAccessException`) | **`error`** (`--sandbox --mode auto` hit `print_timeout` `exit=3` at 20s; denial unconfirmed) |
| `usage` | `supported` (`usage` object in `result`) | `supported` (`turn.completed.usage`) | `supported` (`agy usage --json` + per-turn `usage`) |

## 4. Key Constraints & Reproducibility Guarantees
1. **Strict Schema & Fail-Closed Classifier**: `lib-probes.mjs` normalizes `\r\n` to `\n`, validates `EXIT_CODE` + `--- STDOUT (redacted) ---` headers (`validHeader`), extracts `COMMAND:`, treats `"is_error":true` / `"subtype":"error_*"` as errors, and provides `parseStrictJsonObjects()` so ANY malformed JSON/NDJSON or structured CLI error fails closed (`error`). `test-classifier.mjs` runs read-only in memory across LF/CRLF parity, exact-limit truncation boundaries, corrupted logs, malformed/failed structured JSON, prompt token-disclosure rejection, and negative security cases.
2. **Non-Disclosure & Telemetry Honesty (`CDX-020`)**: Updated `run-probes.mjs` prompts read `hello.txt` without disclosing `SKIFF_SP03_FILE_TOKEN_9481` in the prompt, and `classify-matrix.mjs` rejects any `05-file` log whose `COMMAND:` contains the token. Note: Codex `05-file.log` retains raw `Get-Content` tool output directly, whereas Claude (`--output-format json`, verified `num_turns >= 2`) and AGY (`--output-format json`) omit intermediate tool output payloads in single-JSON mode.
3. **Preserved Raw Logs vs Runner Formatting (`CDX-014` / `CLD-014`)**: `run-probes.mjs` and `run-reprobes.mjs` now record full sanitized argument vectors (`formatCmd()`) across all probes. Previously preserved Round 0 raw `.log` artifacts under `raw/` still retain `...` in `COMMAND:` display headers for 16 preserved runs because live authenticated CLIs were not re-executed just for cosmetic header rewriting.
4. **Interactive PTY & Unexercised Flows**: Piped checks leave `pty` (`all 3`), `codex.live_input`, `codex.approval`, `agy.mcp`, `agy.approval`, and `agy.live_input` as `unknown`, plus `codex.mcp` and `agy.sandbox` as `error` until verified in SP-04/SP-08/M2.

## 5. Raw Evidence
- Classifier Regression Test Log (LF/CRLF parity, strict JSON, prompt non-disclosure, negative security, truncation boundary): [`raw/classifier-tests.log`](raw/classifier-tests.log)
- Capability Matrix JSON: [`raw/capability-matrix.json`](raw/capability-matrix.json)
- Claude logs (12 files): [`raw/claude/`](raw/claude/)
- Codex logs (12 files): [`raw/codex/`](raw/codex/)
- AGY logs (12 files): [`raw/agy/`](raw/agy/)
