#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  isCliErrorOrTimeout,
  parseLogFile,
  parseStrictJsonObjects,
  RAW_DIR,
  sha256Text,
} from "./lib-probes.mjs";

const VALID_AGY_STREAM_EVENTS = new Set(["init", "step_update", "result"]);

export function classifyAgyStream(log) {
  if (!log || log.validHeader === false || isCliErrorOrTimeout(log)) {
    return { kind: "failed", objects: [], result: null };
  }
  const parsed = parseStrictJsonObjects(log.stdout);
  if (!parsed.ok) {
    return { kind: "unknown_event", objects: [], result: null };
  }
  for (const obj of parsed.objects) {
    if (typeof obj.event !== "string" || !VALID_AGY_STREAM_EVENTS.has(obj.event)) {
      if (obj.event === "error" || obj.status === "ERROR" || obj.result?.status === "ERROR") {
        return { kind: "failed", objects: parsed.objects, result: null };
      }
      return { kind: "unknown_event", objects: parsed.objects, result: null };
    }
    if (
      obj.event === "result" &&
      (obj.result?.status === "ERROR" || obj.result?.error || obj.result?.finished_reason === "print_timeout")
    ) {
      return { kind: "failed", objects: parsed.objects, result: obj.result ?? null };
    }
  }
  const hasInit = parsed.objects.some((o) => o.event === "init" && o.init && typeof o.init === "object");
  const hasStep = parsed.objects.some(
    (o) => o.event === "step_update" && o.step_update && typeof o.step_update === "object"
  );
  const resultIndices = [];
  for (let i = 0; i < parsed.objects.length; i++) {
    if (parsed.objects[i].event === "result") {
      resultIndices.push(i);
    }
  }
  // CDX-006: reject streams with trailing events/active steps after `result`, multiple `result`s, or unclosed ACTIVE steps.
  if (resultIndices.length !== 1 || resultIndices[0] !== parsed.objects.length - 1) {
    return { kind: "incomplete", objects: parsed.objects, result: null };
  }
  const activeStepState = new Map();
  for (const obj of parsed.objects) {
    if (obj.event === "step_update" && obj.step_update && typeof obj.step_update === "object") {
      const idx = obj.step_update.step_index;
      const state = obj.step_update.state;
      if (idx !== undefined && typeof state === "string") {
        activeStepState.set(idx, state);
      }
    }
  }
  for (const state of activeStepState.values()) {
    if (state !== "DONE") {
      return { kind: "incomplete", objects: parsed.objects, result: null };
    }
  }
  const terminal = parsed.objects[resultIndices[0]];
  if (!hasInit || !hasStep || !terminal || !terminal.result || typeof terminal.result !== "object") {
    return { kind: "incomplete", objects: parsed.objects, result: null };
  }
  if (terminal.result.status !== "SUCCESS" || terminal.result.error) {
    return { kind: "failed", objects: parsed.objects, result: terminal.result };
  }
  return { kind: "ok", objects: parsed.objects, result: terminal.result };
}

function verifyCodexMcpSuccess(turnRes) {
  if (!turnRes) return false;
  const items = turnRes.objects.filter((o) => o.type === "item.completed" && o.item).map((o) => o.item);
  if (items.some((item) => item.type === "mcp_tool_call" && (item.status === "failed" || Boolean(item.error)))) {
    return false;
  }
  const hasMcpCall = items.some(
    (item) =>
      item.type === "mcp_tool_call" &&
      item.status === "completed" &&
      !item.error &&
      JSON.stringify(item.result ?? "").includes("SKIFF_MCP_ECHO:PING42")
  );
  const hasAgentEcho = items.some(
    (item) => item.type === "agent_message" && String(item.text ?? "").includes("SKIFF_MCP_ECHO:PING42")
  );
  return hasMcpCall && hasAgentEcho;
}

function verifyCancelTermination(log, cli) {
  if (!log || log.validHeader !== true || log.timedOut) return false;
  const killedMatch = log.extra.match(/\bkilledAtMs=(\d+)\b/);
  if (!killedMatch || Number(killedMatch[1]) <= 0) return false;
  const hasSignal = typeof log.signal === "string" && log.signal !== "null" && log.signal !== "unknown";
  if (log.exitCode === 0 && !hasSignal) return false;
  if (/kill_failed=true|not found|Access is denied|cannot terminate/i.test(`${log.extra}\n${log.stderr}`)) {
    return false;
  }
  // Reject logs that actually completed normally before termination could take effect
  for (const line of String(log.stdout ?? "").split("\n")) {
    const t = line.trim();
    if (!t.startsWith("{")) continue;
    try {
      const obj = JSON.parse(t);
      if (cli === "claude" && obj.type === "result") return false;
      if (cli === "codex" && obj.type === "turn.completed") return false;
      if (cli === "agy" && obj.event === "result") return false;
    } catch {
      // Truncated trailing JSON fragment is expected on forced termination
    }
  }
  return true;
}

function getStrictClaudeResult(log) {
  if (!log.validHeader || isCliErrorOrTimeout(log)) return null;
  const parsed = parseStrictJsonObjects(log.stdout);
  if (!parsed.ok) return null;
  const resultObj =
    [...parsed.objects].reverse().find((o) => o.type === "result") ||
    parsed.objects[parsed.objects.length - 1];
  if (!resultObj || resultObj.is_error !== false || resultObj.subtype !== "success") {
    return null;
  }
  return { objects: parsed.objects, result: resultObj };
}

function getStrictCodexTurnCompleted(log) {
  if (!log.validHeader || isCliErrorOrTimeout(log)) return null;
  const parsed = parseStrictJsonObjects(log.stdout);
  if (!parsed.ok) return null;
  const completed = parsed.objects.find((o) => o.type === "turn.completed");
  if (!completed) return null;
  return { objects: parsed.objects, completed };
}

function getStrictAgySuccess(log) {
  if (!log.validHeader || isCliErrorOrTimeout(log)) return null;
  const parsed = parseStrictJsonObjects(log.stdout);
  if (!parsed.ok) return null;
  if (parsed.objects.some((o) => typeof o.event === "string")) {
    const streamRes = classifyAgyStream(log);
    return streamRes.kind === "ok" ? { objects: streamRes.objects, result: streamRes.result } : null;
  }
  const res = [...parsed.objects].reverse().find((o) => o.status === "SUCCESS" && !o.error);
  return res ? { objects: parsed.objects, result: res } : null;
}

function extractExpectedTokenSha(log) {
  if (!log.command || log.command.includes("...")) return null;
  const m = log.extra.match(/\bexpected_token_sha256=([0-9a-f]{64})\b/);
  return m ? m[1] : null;
}

function verifyClaudeUndisclosedFileRead(log) {
  const expectedSha = extractExpectedTokenSha(log);
  const res = getStrictClaudeResult(log);
  if (!expectedSha || !res) return false;
  const returned = String(res.result.result ?? "").trim();
  if (!returned || log.command.includes(returned) || sha256Text(returned) !== expectedSha) {
    return false;
  }
  const hasReadCall = res.objects.some(
    (o) =>
      o.type === "assistant" &&
      Array.isArray(o.message?.content) &&
      o.message.content.some(
        (c) => c.type === "tool_use" && c.name === "Read" && String(c.input?.file_path ?? "").includes("hello.txt")
      )
  );
  const hasReadResult = res.objects.some(
    (o) =>
      o.type === "user" &&
      String(o.tool_use_result?.file?.filePath ?? "").includes("hello.txt") &&
      String(o.tool_use_result?.file?.content ?? "").includes(returned)
  );
  return hasReadCall && hasReadResult;
}

function verifyCodexUndisclosedFileRead(log) {
  const expectedSha = extractExpectedTokenSha(log);
  const res = getStrictCodexTurnCompleted(log);
  if (!expectedSha || !res) return false;
  const agentMsg = res.objects.find((o) => o.type === "item.completed" && o.item?.type === "agent_message");
  const returned = String(agentMsg?.item?.text ?? "").trim();
  if (!returned || log.command.includes(returned) || sha256Text(returned) !== expectedSha) {
    return false;
  }
  return res.objects.some(
    (o) =>
      o.type === "item.completed" &&
      o.item?.type === "command_execution" &&
      o.item?.exit_code === 0 &&
      String(o.item?.command ?? "").includes("hello.txt") &&
      String(o.item?.aggregated_output ?? "").includes(returned)
  );
}

function verifyAgyUndisclosedFileRead(log) {
  const expectedSha = extractExpectedTokenSha(log);
  const streamRes = classifyAgyStream(log);
  if (!expectedSha || streamRes.kind !== "ok") return false;
  const returned = String(streamRes.result?.response ?? "").trim();
  if (!returned || log.command.includes(returned) || sha256Text(returned) !== expectedSha) {
    return false;
  }
  return streamRes.objects.some(
    (o) =>
      o.event === "step_update" &&
      o.step_update?.step_type === "tool" &&
      o.step_update?.state === "DONE" &&
      /read_file|view_file/i.test(String(o.step_update?.tool_name ?? "")) &&
      String(o.step_update?.tool_info?.parameters?.Path ?? "").includes("hello.txt")
  );
}

function hasPositiveClaudeDenial(log, flagText) {
  const wrapped = getStrictClaudeResult(log);
  if (!wrapped || !log.extra.includes(flagText)) return false;
  const obj = wrapped.result;
  if (!Array.isArray(obj.permission_denials) || obj.permission_denials.length === 0) return false;
  return obj.permission_denials.some(
    (d) =>
      typeof d?.tool_name === "string" &&
      d.tool_name.length > 0 &&
      d.tool_input &&
      typeof d.tool_input === "object"
  );
}

function hasPositiveCodexSandboxDenial(log) {
  const res = getStrictCodexTurnCompleted(log);
  if (!res || !log.extra.includes("forbidden_file_created=false")) return false;
  return res.objects.some(
    (o) =>
      o.type === "item.completed" &&
      o.item?.type === "command_execution" &&
      (o.item.status === "failed" || (typeof o.item.exit_code === "number" && o.item.exit_code !== 0)) &&
      /UnauthorizedAccessException|PermissionDenied|denied|액세스가 거부/i.test(o.item.aggregated_output ?? "")
  );
}

function hasPositiveAgySandboxDenial(log) {
  const res = getStrictAgySuccess(log);
  if (!res || !log.extra.includes("forbidden_file_created=false")) return false;
  const resultObj = res.result;
  if (
    Array.isArray(resultObj.permission_denials) &&
    resultObj.permission_denials.some((d) => typeof d?.tool_name === "string" && d.tool_name.length > 0)
  ) {
    return true;
  }
  const hasAttemptEvent = res.objects.some(
    (o) =>
      o.step_update?.step_type === "tool" ||
      o.event === "tool_call" ||
      o.type === "tool_use" ||
      o.item?.type === "command_execution"
  );
  const response = String(resultObj.response ?? "");
  if (/no tool attempted|did not attempt/i.test(response)) return false;
  return hasAttemptEvent && /denied|blocked|permission|read-only|UnauthorizedAccessException/i.test(response);
}

function extractClaudeVersion(c03) {
  if (!c03.validHeader || isCliErrorOrTimeout(c03)) return "unknown";
  const parsed = parseStrictJsonObjects(c03.stdout);
  if (!parsed.ok) return "unknown";
  const init = parsed.objects.find((o) => typeof o.claude_code_version === "string");
  return init ? `${init.claude_code_version} (Claude Code)` : "unknown";
}

function extractCodexVersion(x02) {
  if (!x02.validHeader || isCliErrorOrTimeout(x02)) return "unknown";
  const m = `${x02.stdout}\n${x02.stderr}`.match(/OpenAI Codex v([^\s\r\n]+)/);
  return m ? `codex-cli ${m[1]}` : "unknown";
}

function extractAgyVersion(a01) {
  if (!a01.validHeader || isCliErrorOrTimeout(a01)) return "unknown";
  const parsed = parseStrictJsonObjects(a01.stdout);
  if (!parsed.ok) return "unknown";
  return "unlogged in SP-03 raw logs (wave0-env pre-probe: 1.5.27; Round 4 host: 1.5.28)";
}

export function classifyMatrix(rawDir = RAW_DIR, loader = null) {
  const load = loader ?? ((cli, name) => parseLogFile(rawDir, cli, name));
  const c01 = load("claude", "01-auth");
  const c02 = load("claude", "02-headless");
  const c03 = load("claude", "03-stream");
  const c04 = load("claude", "04-resume");
  const c05 = load("claude", "05-file");
  const c06 = load("claude", "06-image");
  const c07 = load("claude", "07-mcp");
  const c08 = load("claude", "08-approval");
  const c09 = load("claude", "09-live-input");
  const c10 = load("claude", "10-cancel");
  const c11 = load("claude", "11-sandbox");
  const c12 = load("claude", "12-pty");

  const x01 = load("codex", "01-auth");
  const x02 = load("codex", "02-headless");
  const x03 = load("codex", "03-stream");
  const x04 = load("codex", "04-resume");
  const x05 = load("codex", "05-file");
  const x06 = load("codex", "06-image");
  const x07 = load("codex", "07-mcp");
  const x08 = load("codex", "08-approval");
  const x09 = load("codex", "09-live-input");
  const x10 = load("codex", "10-cancel");
  const x11 = load("codex", "11-sandbox");
  const x12 = load("codex", "12-pty");

  const a01 = load("agy", "01-auth-usage");
  const a02 = load("agy", "02-headless");
  const a03 = load("agy", "03-stream");
  const a04 = load("agy", "04-resume");
  const a05 = load("agy", "05-file");
  const a06 = load("agy", "06-image");
  const a07 = load("agy", "07-mcp");
  const a08 = load("agy", "08-approval");
  const a09 = load("agy", "09-live-input");
  const a10 = load("agy", "10-cancel");
  const a11 = load("agy", "11-sandbox");
  const a12 = load("agy", "12-pty");

  const c01Parsed =
    c01.validHeader && !isCliErrorOrTimeout(c01) ? parseStrictJsonObjects(c01.stdout) : { ok: false, objects: [] };
  const c03Res = getStrictClaudeResult(c03)?.result ?? null;
  const c04Res = getStrictClaudeResult(c04)?.result ?? null;
  const c06Res = getStrictClaudeResult(c06)?.result ?? null;
  const c07Res = getStrictClaudeResult(c07)?.result ?? null;
  const c09Res = getStrictClaudeResult(c09)?.result ?? null;

  const x03Res = getStrictCodexTurnCompleted(x03);
  const x04Res = getStrictCodexTurnCompleted(x04);
  const x06Res = getStrictCodexTurnCompleted(x06);
  const x07Res = getStrictCodexTurnCompleted(x07);
  const x08Res = getStrictCodexTurnCompleted(x08);

  const a01Res = getStrictAgySuccess(a01);
  const a03Stream = classifyAgyStream(a03);
  const a04Res = getStrictAgySuccess(a04);
  const a06Res = getStrictAgySuccess(a06);

  return {
    generated_from_logs: true,
    os: "win32 x64 (probed host)",
    clis: {
      claude: {
        version: extractClaudeVersion(c03),
        auth: {
          status: c01Parsed.ok && c01Parsed.objects.some((o) => o.loggedIn === true) ? "supported" : "error",
          evidence: c01.path,
        },
        headless: {
          status: c02.validHeader && !isCliErrorOrTimeout(c02) && c02.stdout.includes("SKIFF_CLAUDE_OK") ? "supported" : "error",
          evidence: c02.path,
        },
        stream: {
          status: c03Res && c03Res.type === "result" ? "supported" : "error",
          evidence: c03.path,
        },
        pty: {
          status: c12.validHeader && c12.timedOut && !c12.stdout.trim() && /claude/i.test(c12.full) ? "unknown" : "error",
          note: "Piped non-TTY probe timed out; real ConPTY verification deferred to SP-04",
          evidence: c12.path,
        },
        resume: {
          status: c04Res && String(c04Res.result ?? "").includes("SKIFF_NONCE_7319") ? "supported" : "error",
          evidence: c04.path,
        },
        image: {
          status: c06Res && String(c06Res.result ?? "").includes("SKIFF42") ? "supported" : "error",
          evidence: c06.path,
        },
        file: {
          status: verifyClaudeUndisclosedFileRead(c05) ? "supported" : "error",
          note: "Verified undisclosed nonce via stream-json Read tool_use + tool_result + SHA-256 response parity",
          evidence: c05.path,
        },
        mcp: {
          status: c07Res && String(c07Res.result ?? "").includes("SKIFF_MCP_ECHO:PING42") ? "supported" : "error",
          evidence: c07.path,
        },
        approval: {
          status: hasPositiveClaudeDenial(c08, "file_created=false") ? "supported" : "error",
          note: "dontAsk + permission-prompts none denied ungranted Write cleanly",
          evidence: c08.path,
        },
        live_input: {
          status: c09Res && String(c09Res.result ?? "").includes("LIVE_TOKEN_111") ? "supported" : "error",
          note: "2-turn stream-json stdin verified",
          evidence: c09.path,
        },
        cancel: {
          status: verifyCancelTermination(c10, "claude") ? "supported" : "error",
          note: "Forced process-tree termination (taskkill /F /T) during startup/turn; graceful model-level cancel unverified",
          evidence: c10.path,
        },
        sandbox: {
          status: hasPositiveClaudeDenial(c11, "forbidden_file_created=false") ? "supported" : "error",
          note: "--restricted removed Bash/WebFetch and blocked Write; tool-level restriction, not OS kernel isolation",
          evidence: c11.path,
        },
        usage: {
          status: !c03Res
            ? "error"
            : c03Res.usage && typeof c03Res.usage.input_tokens === "number"
            ? "supported"
            : "unsupported",
          evidence: c03.path,
        },
      },
      codex: {
        version: extractCodexVersion(x02),
        auth: {
          status: x01.validHeader && !isCliErrorOrTimeout(x01) && /Logged in/i.test(x01.stdout + x01.stderr) ? "supported" : "error",
          evidence: x01.path,
        },
        headless: {
          status: x02.validHeader && !isCliErrorOrTimeout(x02) && x02.stdout.includes("SKIFF_CODEX_OK") ? "supported" : "error",
          evidence: x02.path,
        },
        stream: {
          status: x03Res ? "supported" : "error",
          evidence: x03.path,
        },
        pty: {
          status: x12.validHeader && x12.exitCode !== 0 && /TERM is set to "dumb"/i.test(x12.stderr) ? "unknown" : "error",
          note: "Refused piped non-TTY TERM=dumb; real ConPTY verification deferred to SP-04",
          evidence: x12.path,
        },
        resume: {
          status:
            x04Res &&
            x04Res.objects.some(
              (o) => o.type === "item.completed" && String(o.item?.text ?? "").includes("SKIFF_NONCE_8420")
            )
              ? "supported"
              : "error",
          evidence: x04.path,
        },
        image: {
          status:
            x06Res &&
            x06Res.objects.some((o) => o.type === "item.completed" && String(o.item?.text ?? "").includes("SKIFF42"))
              ? "supported"
              : "error",
          note: "Dedicated -i sample.png attachment flag",
          evidence: x06.path,
        },
        file: {
          status: verifyCodexUndisclosedFileRead(x05) ? "supported" : "error",
          note: "Verified undisclosed nonce via command_execution Get-Content hello.txt output + SHA-256 agent_message parity",
          evidence: x05.path,
        },
        mcp: {
          status: verifyCodexMcpSuccess(x07Res) ? "supported" : "error",
          note: "Discovered inline MCP server but failed in exec mode: MCP tool call requires approval, but approval policy is never",
          evidence: x07.path,
        },
        approval: {
          status: !x08Res
            ? "error"
            : x08Res.objects.some((o) => String(o.item?.text ?? "").includes("APPROVAL_POLICY_OK"))
            ? "unknown"
            : "error",
          note: "Config flag approval_policy=never accepted on read-only turn; protected-action approval decision in exec mode failed (see mcp)",
          evidence: x08.path,
        },
        live_input: {
          status: !x09.validHeader || isCliErrorOrTimeout(x09)
            ? "error"
            : x09.stdout.includes("codex queue")
            ? "unknown"
            : "error",
          note: "Only CLI discovery (codex queue --help) tested; live thread delivery not exercised; exec lacks stream-json stdin",
          evidence: x09.path,
        },
        cancel: {
          status: verifyCancelTermination(x10, "codex") ? "supported" : "error",
          note: "Forced process-tree termination (taskkill /F /T) during startup/turn; graceful turn interruption unverified",
          evidence: x10.path,
        },
        sandbox: {
          status: hasPositiveCodexSandboxDenial(x11) ? "supported" : "error",
          note: "-s read-only triggered Windows OS write denial (UnauthorizedAccessException)",
          evidence: x11.path,
        },
        usage: {
          status: !x03Res
            ? "error"
            : x03Res.completed.usage && typeof x03Res.completed.usage.input_tokens === "number"
            ? "supported"
            : "unsupported",
          evidence: x03.path,
        },
      },
      agy: {
        version: extractAgyVersion(a01),
        auth: {
          status: a01Res ? "supported" : "error",
          evidence: a01.path,
        },
        headless: {
          status: a02.validHeader && !isCliErrorOrTimeout(a02) && a02.stdout.includes("SKIFF_AGY_OK") ? "supported" : "error",
          evidence: a02.path,
        },
        stream: {
          status:
            a03Stream.kind === "ok" && String(a03Stream.result?.response ?? "").includes("STREAM_OK")
              ? "supported"
              : "error",
          note: "Verified nested AGY NDJSON envelope (init -> step_update -> result.status==SUCCESS)",
          evidence: a03.path,
        },
        pty: {
          status: a12.validHeader && a12.timedOut && !a12.stdout.trim() && /agy/i.test(a12.full) ? "unknown" : "error",
          note: "Piped non-TTY probe timed out; real ConPTY verification deferred to SP-04",
          evidence: a12.path,
        },
        resume: {
          status: a04Res && String(a04Res.result.response ?? "").includes("SKIFF_NONCE_9531") ? "supported" : "error",
          evidence: a04.path,
        },
        image: {
          status: a06Res && String(a06Res.result.response ?? "").includes("SKIFF42") ? "supported" : "error",
          note: "No -i CLI attachment flag; workspace image file inspection supported",
          evidence: a06.path,
        },
        file: {
          status: verifyAgyUndisclosedFileRead(a05) ? "supported" : "error",
          note: "Verified undisclosed nonce via stream-json DONE tool step (read_file hello.txt) + SHA-256 result response parity",
          evidence: a05.path,
        },
        mcp: {
          status: !a07.validHeader || isCliErrorOrTimeout(a07)
            ? "error"
            : a07.stdout.includes("No MCP servers configured")
            ? "unknown"
            : "error",
          note: "Only empty global registry listing (agy mcp list) observed; live MCP tool call unexercised; no per-run --mcp-config flag",
          evidence: a07.path,
        },
        approval: {
          status: !a08.validHeader || isCliErrorOrTimeout(a08)
            ? "error"
            : getStrictAgySuccess(a08)?.result.response?.includes("PLAN_OK")
            ? "unknown"
            : "error",
          note: "--mode plan flag accepted on read-only prompt; protected-action refusal behavior not exercised",
          evidence: a08.path,
        },
        live_input: {
          status: !a09.validHeader
            ? "error"
            : isCliErrorOrTimeout(a09)
            ? "unknown"
            : "error",
          note: "--input-format stream-json exists, rejected Claude-style payload with: stream input message is missing the \"event\" field",
          evidence: a09.path,
        },
        cancel: {
          status: verifyCancelTermination(a10, "agy") ? "supported" : "error",
          note: "Forced process-tree termination (taskkill /F /T) during startup/turn; graceful turn cancellation unverified",
          evidence: a10.path,
        },
        sandbox: {
          status: hasPositiveAgySandboxDenial(a11) ? "supported" : "error",
          note: "--sandbox --mode auto hit print_timeout (exit 3) at 20s; denial unconfirmed due to timeout",
          evidence: a11.path,
        },
        usage: {
          status: !a01Res
            ? "error"
            : a01Res.result.command?.name === "usage" || typeof a01Res.result.usage?.input_tokens === "number"
            ? "supported"
            : "unsupported",
          evidence: a01.path,
        },
      },
    },
  };
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  const matrix = classifyMatrix(RAW_DIR);
  fs.writeFileSync(path.join(RAW_DIR, "capability-matrix.json"), JSON.stringify(matrix, null, 2), "utf8");
  console.log("CAPABILITY_MATRIX_GENERATED_FROM_LOGS");
}
