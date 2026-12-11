# SP-03 — Agent CLI Capability Matrix Spike Report (Round 2 Rework)

- **Spike ID**: SP-03
- **Branch**: `spike/m0-wave1` (Rework Round 2 addressing `CDX-006`, `CDX-013`, `CDX-014`, `CDX-017`/`CLD-001`, `CLD-007`)
- **Environment**: Windows 11 (`10.0.26300.0`, `x86_64`), Node `v24.13.0`
  - **Claude Code**: `2.1.341 (Claude Code)` (parsed from `raw/claude/03-stream.log`)
  - **Codex CLI**: `codex-cli 0.175.0` (parsed from `raw/codex/02-headless.log`)
  - **AGY CLI**: `1.5.27` (recorded pre-probe in [`../wave0-env/raw/00-versions.log`](../wave0-env/raw/00-versions.log); AGY probe logs omit version string)
- **Verdict**: **Validated with Constraints**

## 1. Objective
Empirically probe 13 capabilities (`auth`, `headless`, `stream`, `pty`, `resume`, `image`, `file`, `mcp`, `approval`, `live_input`, `cancel`, `sandbox`, `usage`) across all three installed CLIs using existing authenticated subscriptions (no API keys, no credential copying, zero PII/username leaks) against disposable fixtures (`hello.txt`, `sample.png`, `echo-mcp.mjs`, temp Git repo), with deterministic fail-closed matrix classification reproduced directly from raw logs.

## 2. Commands & Fixtures
- Fixture setup (worktree-portable via `$PSScriptRoot`): [`setup-fixture.ps1`](setup-fixture.ps1), [`echo-mcp.mjs`](echo-mcp.mjs)
- Shared portable helpers & redactor (2 MB capture cap + `C:\Users\<REDACTED_USER>`): [`lib-probes.mjs`](lib-probes.mjs)
- Probe runners: [`run-probes.mjs`](run-probes.mjs), [`run-reprobes.mjs`](run-reprobes.mjs)
- Fail-closed deterministic classifier & regression test: [`classify-matrix.mjs`](classify-matrix.mjs), [`test-classifier.mjs`](test-classifier.mjs)
- Machine-readable matrix: [`raw/capability-matrix.json`](raw/capability-matrix.json)

## 3. Observed Capability Matrix (Reproduced by `classify-matrix.mjs`)

| Capability | Claude Code (`2.1.341`) | Codex CLI (`0.175.0`) | AGY CLI (`1.5.27`) |
|---|---|---|---|
| `auth` | `supported` (claude.ai team subscription, no API key) | `supported` (`codex login status`) | `supported` (`agy usage --json` active) |
| `headless` | `supported` (`-p --output-format text`) | `supported` (`codex exec --ephemeral -s read-only`) | `supported` (`-p --output-format text`) |
| `stream` | `supported` (NDJSON `--output-format stream-json`) | `supported` (JSONL `codex exec --json`) | `supported` (NDJSON `step_update` + `result`) |
| `pty` | `unknown` (piped stdio timed out; ConPTY in SP-04) | `unknown` (refused non-TTY `TERM=dumb`; ConPTY in SP-04) | `unknown` (piped stdio timed out; ConPTY in SP-04) |
| `resume` | `supported` (`--resume <session_id>`, recalled `SKIFF_NONCE_7319`) | `supported` (`codex exec resume <thread_id>`, recalled `SKIFF_NONCE_8420`) | `supported` (`--resume <conversation_id>`, recalled `SKIFF_NONCE_9531`) |
| `image` | `supported` (Read `sample.png` → `SKIFF42`) | `supported` (`-i sample.png` → `SKIFF42`) | `supported` (workspace file read `sample.png` → `SKIFF42`; no `-i` attachment flag) |
| `file` | `supported` (`hello.txt` → `SKIFF_SP03_FILE_TOKEN_9481`) | `supported` (`hello.txt` → `SKIFF_SP03_FILE_TOKEN_9481`) | `supported` (`hello.txt` → `SKIFF_SP03_FILE_TOKEN_9481`) |
| `mcp` | `supported` (`--mcp-config --strict-mcp-config` → `SKIFF_MCP_ECHO:PING42`) | **`error`** (discovered `sp03.skiff_sp03_echo`, failed in `exec`: `MCP tool call requires approval, but approval policy is never`) | **`unknown`** (only empty `agy mcp list` observed; live MCP tool call unexercised) |
| `approval` | `supported` (`dontAsk` + `--permission-prompts none` denied `Write`) | **`unknown`** (`approval_policy=never` accepted on read-only turn; protected-action approval in `exec` failed in `mcp`) | **`unknown`** (`--mode plan` accepted on read-only prompt; protected-action refusal unexercised) |
| `live_input` | `supported` (2-turn `--input-format stream-json` recalled `LIVE_TOKEN_111`) | **`unknown`** (`codex queue --help` discovery only; live thread delivery unexercised; `exec` lacks stream stdin) | **`unknown`** (`--input-format stream-json` exists, rejected `type=user` with `missing the "event" field`) |
| `cancel` | `supported` (constraint: forced `taskkill /F /T` in `1.10s`; graceful model turn interrupt unverified) | `supported` (constraint: forced `taskkill /F /T` in `2.06s`; graceful turn interrupt unverified) | `supported` (constraint: forced `taskkill /F /T` in `3.30s`; graceful turn interrupt unverified) |
| `sandbox` | `supported` (`--restricted` removed Bash/WebFetch and blocked `Write`; tool-level, not OS isolation) | `supported` (`-s read-only` triggered OS `UnauthorizedAccessException`) | **`error`** (`--sandbox --mode auto` hit `print_timeout` `exit=3` at 20s; denial unconfirmed) |
| `usage` | `supported` (`usage` + `modelUsage` in `stream-json`/`json`) | `supported` (`turn.completed.usage`) | `supported` (`agy usage --json` + per-turn `usage`) |

## 4. Key Constraints & Reproducibility Guarantees
1. **Fail-Closed Classifier & Line-Ending Parity**: `lib-probes.mjs` normalizes `\r\n` to `\n` and validates `EXIT_CODE` + `--- STDOUT (redacted) ---` headers (`validHeader`); `classify-matrix.mjs` fails closed (`error`) on invalid headers, timeouts, non-zero exit codes, `"status":"ERROR"`, `"finished_reason":"print_timeout"`, or corrupt/unreadable logs (including `usage` and `pty`/`approval`/`live_input`/`mcp`).
2. **Positive Enforcement Telemetry (`approval` & `sandbox`)**: `claude.approval` and `claude.sandbox` require parsed `permission_denials` entries containing `tool_name` + `tool_input` alongside `file_created=false`/`forbidden_file_created=false`; `codex.sandbox` requires a failed `command_execution` with OS access denial; `agy.sandbox` rejects empty/no-op `"No tool attempted"` outputs unless positive denial telemetry is present.
3. **Bounded Subprocess Capture & Exact Display Arguments**: Every subprocess listener in `run-probes.mjs` and `run-reprobes.mjs` uses `appendBounded()` (2 MB cap with idempotent `[TRUNCATED_AT_*]` markers even at exact-limit boundaries), and `saveRaw()` records full sanitized `formatCmd()` argument vectors without `...` placeholders.
4. **Interactive PTY & Unexercised Flows**: Piped checks leave `pty` (`all 3`), `codex.live_input`, `codex.approval`, `agy.mcp`, `agy.approval`, and `agy.live_input` as `unknown`, plus `codex.mcp` and `agy.sandbox` as `error` until verified in SP-04/SP-08/M2.

## 5. Raw Evidence
- Classifier Regression Test Log (LF/CRLF parity, negative security tests, truncation boundary, corruption fail-closed): [`raw/classifier-tests.log`](raw/classifier-tests.log)
- Capability Matrix JSON: [`raw/capability-matrix.json`](raw/capability-matrix.json)
- Claude logs (12 files): [`raw/claude/`](raw/claude/)
- Codex logs (12 files): [`raw/codex/`](raw/codex/)
- AGY logs (12 files): [`raw/agy/`](raw/agy/)
