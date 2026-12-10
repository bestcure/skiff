# SP-03 — Agent CLI Capability Matrix Spike Report

- **Spike ID**: SP-03
- **Branch**: `spike/m0-wave1` (base `d23f7e8`)
- **Environment**: Windows 11 (`10.0.26300.0`, `x86_64`), Node `v24.13.0`
  - **Claude Code**: `2.1.341 (Claude Code)`
  - **Codex CLI**: `codex-cli 0.175.0`
  - **AGY CLI**: `1.5.27` (`AppData\Local\agy\bin\agy.exe`)
- **Verdict**: **Validated with Constraints**

## 1. Objective
Empirically probe the 13 capabilities (`auth`, `headless`, `stream`, `pty`, `resume`, `image`, `file`, `mcp`, `approval`, `live_input`, `cancel`, `sandbox`, `usage`) across all three installed CLIs using existing authenticated subscriptions (no API keys, no credential copying) against disposable fixtures (`hello.txt`, `sample.png`, `echo-mcp.mjs`, temp Git repo).

## 2. Commands & Fixtures
- Fixture setup: [`setup-fixture.ps1`](setup-fixture.ps1), [`echo-mcp.mjs`](echo-mcp.mjs)
- Probe scripts: [`run-probes.mjs`](run-probes.mjs), [`run-reprobes.mjs`](run-reprobes.mjs)
- Machine-readable matrix: [`raw/capability-matrix.json`](raw/capability-matrix.json)

## 3. Observed Capability Matrix

| Capability | Claude Code (`2.1.341`) | Codex CLI (`0.175.0`) | AGY CLI (`1.5.27`) |
|---|---|---|---|
| `auth` | `supported` (claude.ai team subscription, no API key) | `supported` (`codex login status`) | `supported` (`agy usage --json` active) |
| `headless` | `supported` (`-p --output-format text`) | `supported` (`codex exec --ephemeral -s read-only`) | `supported` (`-p --output-format text`) |
| `stream` | `supported` (NDJSON `--output-format stream-json`) | `supported` (JSONL `codex exec --json`) | `supported` (NDJSON `step_update` + `result`) |
| `pty` | `unknown` (piped stdio timed out; ConPTY in SP-04) | `unknown` (refused non-TTY `TERM=dumb`; ConPTY in SP-04) | `unknown` (piped stdio timed out; ConPTY in SP-04) |
| `resume` | `supported` (`--resume <session_id>`, recalled `SKIFF_NONCE_7319`) | `supported` (`codex exec resume <thread_id>`, recalled `SKIFF_NONCE_8420`) | `supported` (`--resume <conversation_id>`, recalled `SKIFF_NONCE_9531`) |
| `image` | `supported` (Read `sample.png` → `SKIFF42`) | `supported` (`-i sample.png` → `SKIFF42`) | `supported` (workspace file read `sample.png` → `SKIFF42`; no `-i` attachment flag) |
| `file` | `supported` (`hello.txt` → `SKIFF_SP03_FILE_TOKEN_9481`) | `supported` (`hello.txt` → `SKIFF_SP03_FILE_TOKEN_9481`) | `supported` (`hello.txt` → `SKIFF_SP03_FILE_TOKEN_9481`) |
| `mcp` | `supported` (`--mcp-config --strict-mcp-config` → `SKIFF_MCP_ECHO:PING42`) | **`error`** (discovered `sp03.skiff_sp03_echo`, blocked in `exec`: `MCP tool call requires approval, but approval policy is never`) | `supported` (global registry `agy mcp add/list`; no per-run `--mcp-config` flag; `acp` mode also available) |
| `approval` | `supported` (`dontAsk` + `--permission-prompts none` denied `Write`) | `supported` (`approval_policy` config; `exec` rejects interactive human prompts) | `supported` (`--mode plan/accept-edits/auto`) |
| `live_input` | `supported` (2-turn `--input-format stream-json` recalled `LIVE_TOKEN_111`) | `supported` (`codex queue --thread` for daemon/remote threads; `exec` lacks stream stdin) | **`unknown`** (`--input-format stream-json` exists, rejected `type=user` with `missing the "event" field`) |
| `cancel` | `supported` (terminated mid-stream in `1.10s`) | `supported` (terminated mid-stream in `2.06s`) | `supported` (terminated mid-stream in `3.30s`) |
| `sandbox` | `supported` (`--restricted` removes Bash/WebFetch; tool-level, not OS isolation) | `supported` (`-s read-only` triggered OS `UnauthorizedAccessException`) | **`error`** (`--sandbox --mode auto` hit `print_timeout` at 20s; denial unconfirmed) |
| `usage` | `supported` (`usage` + `modelUsage` in `stream-json`/`json`) | `supported` (`turn.completed.usage`) | `supported` (`agy usage --json` + per-turn `usage`) |

## 4. Key Constraints & Integration Findings
1. **Per-Run vs Global MCP**: Only Claude Code supports clean per-invocation `--mcp-config --strict-mcp-config`. Codex `exec` rejected inline `-c mcp_servers` tool calls requiring approval even under `approval_policy="never"` (needs trusted project/config or `--dangerously-bypass-approvals-and-sandbox` testing). AGY manages MCP via global `agy mcp` registry (or `agy acp`), not per-run config file flags.
2. **Heterogeneous Stream & Input Schemas**:
   - Claude uses `{"type":"system"|"assistant"|"result"}` and accepts `{"type":"user", "message": ...}` via stdin.
   - Codex uses `{"type":"thread.started"|"turn.started"|"item.completed"|"turn.completed"}` and queues follow-ups via `codex queue` or `exec resume`.
   - AGY uses `{"event":"init"|"step_update"|"result"}` and expects an `"event"` key for `--input-format stream-json` (exact input schema still needs verification).
3. **Windows `codex.cmd` Spawning**: On Windows, `codex` is an npm `.cmd` shim (`codex.js`), so Rust/Node must invoke `node codex.js` (or resolve `.cmd` safely) rather than assuming a `.exe` binary.
4. **Sandbox Enforcement Divergence**: Codex `-s read-only` enforces Windows filesystem denial (`Access Denied`) at OS level, whereas Claude `--restricted` is application-level tool restriction (still requiring OS/container isolation in SP-08 for L2/L3 guarantees).
5. **Interactive PTY Untested Here**: Pipe-based non-TTY checks confirmed all 3 CLIs require a real ConPTY/TTY for interactive mode (`SP-04` scope).

## 5. Raw Evidence
- Capability Matrix JSON: [`raw/capability-matrix.json`](raw/capability-matrix.json)
- Claude logs (12 files): [`raw/claude/`](raw/claude/)
- Codex logs (12 files): [`raw/codex/`](raw/codex/)
- AGY logs (12 files): [`raw/agy/`](raw/agy/)
