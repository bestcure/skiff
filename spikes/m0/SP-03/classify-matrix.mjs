#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { isCliErrorOrTimeout, parseLogFile, parseStrictJsonObjects, RAW_DIR } from "./lib-probes.mjs";

const FILE_TOKEN = "SKIFF_SP03_FILE_TOKEN_9481";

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
  return resultObj;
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
  const res = [...parsed.objects].reverse().find((o) => o.status === "SUCCESS");
  return res ? { objects: parsed.objects, result: res } : null;
}

function hasPositiveClaudeDenial(log, flagText) {
  const obj = getStrictClaudeResult(log);
  if (!obj || !log.extra.includes(flagText)) return false;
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
    (o) => o.event === "tool_call" || o.type === "tool_use" || o.item?.type === "command_execution"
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
  return "unlogged in SP-03 raw logs (see wave0-env/raw/agy-cli-check.log)";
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

  const c01Parsed = c01.validHeader && !isCliErrorOrTimeout(c01) ? parseStrictJsonObjects(c01.stdout) : { ok: false, objects: [] };
  const c03Res = getStrictClaudeResult(c03);
  const c04Res = getStrictClaudeResult(c04);
  const c05Res = getStrictClaudeResult(c05);
  const c06Res = getStrictClaudeResult(c06);
  const c07Res = getStrictClaudeResult(c07);
  const c09Res = getStrictClaudeResult(c09);

  const x03Res = getStrictCodexTurnCompleted(x03);
  const x04Res = getStrictCodexTurnCompleted(x04);
  const x05Res = getStrictCodexTurnCompleted(x05);
  const x06Res = getStrictCodexTurnCompleted(x06);
  const x07Res = getStrictCodexTurnCompleted(x07);
  const x08Res = getStrictCodexTurnCompleted(x08);

  const a01Res = getStrictAgySuccess(a01);
  const a03Res = getStrictAgySuccess(a03);
  const a04Res = getStrictAgySuccess(a04);
  const a05Res = getStrictAgySuccess(a05);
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
          status:
            c05Res &&
            !c05.command.includes(FILE_TOKEN) &&
            Number(c05Res.num_turns ?? 0) >= 2 &&
            String(c05Res.result ?? "").includes(FILE_TOKEN)
              ? "supported"
              : "error",
          note: "Read hello.txt without token disclosed in prompt (`num_turns >= 2`); tool-output payload not separately echoed in `--output-format json` result",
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
          status: c10.validHeader && !c10.timedOut && /killedAtMs=\d+/.test(c10.extra) ? "supported" : "error",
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
          status:
            x05Res &&
            !x05.command.includes(FILE_TOKEN) &&
            x05Res.objects.some(
              (o) =>
                o.type === "item.completed" &&
                o.item?.type === "command_execution" &&
                o.item?.exit_code === 0 &&
                String(o.item?.aggregated_output ?? "").includes(FILE_TOKEN)
            )
              ? "supported"
              : "error",
          note: "Verified command_execution stdout read SKIFF_SP03_FILE_TOKEN_9481 directly from hello.txt",
          evidence: x05.path,
        },
        mcp: {
          status:
            x07Res &&
            x07Res.objects.some((o) => JSON.stringify(o).includes("SKIFF_MCP_ECHO:PING42"))
              ? "supported"
              : "error",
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
          status: x10.validHeader && !x10.timedOut && /killedAtMs=\d+/.test(x10.extra) ? "supported" : "error",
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
          status: a03Res && String(a03Res.result.response ?? "").includes("STREAM_OK") ? "supported" : "error",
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
          status:
            a05Res &&
            !a05.command.includes(FILE_TOKEN) &&
            String(a05Res.result.response ?? "").includes(FILE_TOKEN)
              ? "supported"
              : "error",
          note: "Returned hello.txt token cleanly without token disclosed in prompt (`--output-format json` result omits tool-call transcript)",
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
          status: a10.validHeader && !a10.timedOut && /killedAtMs=\d+/.test(a10.extra) ? "supported" : "error",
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
