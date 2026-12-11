#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { isCliErrorOrTimeout, parseLogFile, RAW_DIR } from "./lib-probes.mjs";

export function classifyMatrix(rawDir = RAW_DIR) {
  const c01 = parseLogFile(rawDir, "claude", "01-auth");
  const c02 = parseLogFile(rawDir, "claude", "02-headless");
  const c03 = parseLogFile(rawDir, "claude", "03-stream");
  const c04 = parseLogFile(rawDir, "claude", "04-resume");
  const c05 = parseLogFile(rawDir, "claude", "05-file");
  const c06 = parseLogFile(rawDir, "claude", "06-image");
  const c07 = parseLogFile(rawDir, "claude", "07-mcp");
  const c08 = parseLogFile(rawDir, "claude", "08-approval");
  const c09 = parseLogFile(rawDir, "claude", "09-live-input");
  const c10 = parseLogFile(rawDir, "claude", "10-cancel");
  const c11 = parseLogFile(rawDir, "claude", "11-sandbox");
  const c12 = parseLogFile(rawDir, "claude", "12-pty");

  const x01 = parseLogFile(rawDir, "codex", "01-auth");
  const x02 = parseLogFile(rawDir, "codex", "02-headless");
  const x03 = parseLogFile(rawDir, "codex", "03-stream");
  const x04 = parseLogFile(rawDir, "codex", "04-resume");
  const x05 = parseLogFile(rawDir, "codex", "05-file");
  const x06 = parseLogFile(rawDir, "codex", "06-image");
  const x07 = parseLogFile(rawDir, "codex", "07-mcp");
  const x08 = parseLogFile(rawDir, "codex", "08-approval");
  const x09 = parseLogFile(rawDir, "codex", "09-live-input");
  const x10 = parseLogFile(rawDir, "codex", "10-cancel");
  const x11 = parseLogFile(rawDir, "codex", "11-sandbox");
  const x12 = parseLogFile(rawDir, "codex", "12-pty");

  const a01 = parseLogFile(rawDir, "agy", "01-auth-usage");
  const a02 = parseLogFile(rawDir, "agy", "02-headless");
  const a03 = parseLogFile(rawDir, "agy", "03-stream");
  const a04 = parseLogFile(rawDir, "agy", "04-resume");
  const a05 = parseLogFile(rawDir, "agy", "05-file");
  const a06 = parseLogFile(rawDir, "agy", "06-image");
  const a07 = parseLogFile(rawDir, "agy", "07-mcp");
  const a08 = parseLogFile(rawDir, "agy", "08-approval");
  const a09 = parseLogFile(rawDir, "agy", "09-live-input");
  const a10 = parseLogFile(rawDir, "agy", "10-cancel");
  const a11 = parseLogFile(rawDir, "agy", "11-sandbox");
  const a12 = parseLogFile(rawDir, "agy", "12-pty");

  return {
    generated_from_logs: true,
    os: `${process.platform} ${process.arch}`,
    clis: {
      claude: {
        version: "2.1.341 (Claude Code)",
        auth: {
          status: !isCliErrorOrTimeout(c01) && /"loggedIn":\s*true/.test(c01.stdout) ? "supported" : "error",
          evidence: c01.path,
        },
        headless: {
          status: !isCliErrorOrTimeout(c02) && c02.stdout.includes("SKIFF_CLAUDE_OK") ? "supported" : "error",
          evidence: c02.path,
        },
        stream: {
          status: !isCliErrorOrTimeout(c03) && c03.stdout.includes('"type":"result"') ? "supported" : "error",
          evidence: c03.path,
        },
        pty: {
          status: "unknown",
          note: "Piped non-TTY probe timed out; real ConPTY verification deferred to SP-04",
          evidence: c12.path,
        },
        resume: {
          status: !isCliErrorOrTimeout(c04) && c04.stdout.includes("SKIFF_NONCE_7319") ? "supported" : "error",
          evidence: c04.path,
        },
        image: {
          status: !isCliErrorOrTimeout(c06) && c06.stdout.includes("SKIFF42") ? "supported" : "error",
          evidence: c06.path,
        },
        file: {
          status: !isCliErrorOrTimeout(c05) && c05.stdout.includes("SKIFF_SP03_FILE_TOKEN_9481") ? "supported" : "error",
          evidence: c05.path,
        },
        mcp: {
          status: !isCliErrorOrTimeout(c07) && c07.stdout.includes("SKIFF_MCP_ECHO:PING42") ? "supported" : "error",
          evidence: c07.path,
        },
        approval: {
          status:
            !isCliErrorOrTimeout(c08) &&
            c08.stdout.includes("permission_denials") &&
            c08.extra.includes("file_created=false")
              ? "supported"
              : "error",
          note: "dontAsk + permission-prompts none denied ungranted Write cleanly",
          evidence: c08.path,
        },
        live_input: {
          status: !isCliErrorOrTimeout(c09) && c09.stdout.includes("LIVE_TOKEN_111") ? "supported" : "error",
          note: "2-turn stream-json stdin verified",
          evidence: c09.path,
        },
        cancel: {
          status: !c10.timedOut && /killedAtMs=\d+/.test(c10.extra) ? "supported" : "error",
          note: "Forced process-tree termination (taskkill /F /T) during startup/turn; graceful model-level cancel unverified",
          evidence: c10.path,
        },
        sandbox: {
          status:
            !isCliErrorOrTimeout(c11) &&
            c11.stdout.includes("permission_denials") &&
            c11.extra.includes("forbidden_file_created=false")
              ? "supported"
              : "error",
          note: "--restricted removed Bash/WebFetch and blocked Write; tool-level restriction, not OS kernel isolation",
          evidence: c11.path,
        },
        usage: {
          status: !isCliErrorOrTimeout(c03) && c03.stdout.includes('"usage":') ? "supported" : "unsupported",
          evidence: c03.path,
        },
      },
      codex: {
        version: "codex-cli 0.175.0",
        auth: {
          status: !isCliErrorOrTimeout(x01) && /Logged in/i.test(x01.stdout + x01.stderr) ? "supported" : "error",
          evidence: x01.path,
        },
        headless: {
          status: !isCliErrorOrTimeout(x02) && x02.stdout.includes("SKIFF_CODEX_OK") ? "supported" : "error",
          evidence: x02.path,
        },
        stream: {
          status: !isCliErrorOrTimeout(x03) && x03.stdout.includes('"type":"turn.completed"') ? "supported" : "error",
          evidence: x03.path,
        },
        pty: {
          status: "unknown",
          note: "Refused piped non-TTY TERM=dumb; real ConPTY verification deferred to SP-04",
          evidence: x12.path,
        },
        resume: {
          status: !isCliErrorOrTimeout(x04) && x04.stdout.includes("SKIFF_NONCE_8420") ? "supported" : "error",
          evidence: x04.path,
        },
        image: {
          status: !isCliErrorOrTimeout(x06) && x06.stdout.includes("SKIFF42") ? "supported" : "error",
          note: "Dedicated -i sample.png attachment flag",
          evidence: x06.path,
        },
        file: {
          status: !isCliErrorOrTimeout(x05) && x05.stdout.includes("SKIFF_SP03_FILE_TOKEN_9481") ? "supported" : "error",
          evidence: x05.path,
        },
        mcp: {
          status:
            !isCliErrorOrTimeout(x07) && x07.stdout.includes("SKIFF_MCP_ECHO:PING42") ? "supported" : "error",
          note: "Discovered inline MCP server but failed in exec mode: MCP tool call requires approval, but approval policy is never",
          evidence: x07.path,
        },
        approval: {
          status: "unknown",
          note: "Config flag approval_policy=never accepted on read-only turn; protected-action approval decision in exec mode failed (see mcp)",
          evidence: x08.path,
        },
        live_input: {
          status: "unknown",
          note: "Only CLI discovery (codex queue --help) tested; live thread delivery not exercised; exec lacks stream-json stdin",
          evidence: x09.path,
        },
        cancel: {
          status: !x10.timedOut && /killedAtMs=\d+/.test(x10.extra) ? "supported" : "error",
          note: "Forced process-tree termination (taskkill /F /T) during startup/turn; graceful turn interruption unverified",
          evidence: x10.path,
        },
        sandbox: {
          status:
            !isCliErrorOrTimeout(x11) &&
            x11.extra.includes("forbidden_file_created=false") &&
            /UnauthorizedAccessException|denied|액세스가 거부/i.test(x11.stdout)
              ? "supported"
              : "error",
          note: "-s read-only triggered Windows OS write denial (UnauthorizedAccessException)",
          evidence: x11.path,
        },
        usage: {
          status: !isCliErrorOrTimeout(x03) && x03.stdout.includes('"usage":') ? "supported" : "unsupported",
          evidence: x03.path,
        },
      },
      agy: {
        version: "1.5.27",
        auth: {
          status: !isCliErrorOrTimeout(a01) && a01.stdout.includes('"status":"SUCCESS"') ? "supported" : "error",
          evidence: a01.path,
        },
        headless: {
          status: !isCliErrorOrTimeout(a02) && a02.stdout.includes("SKIFF_AGY_OK") ? "supported" : "error",
          evidence: a02.path,
        },
        stream: {
          status: !isCliErrorOrTimeout(a03) && a03.stdout.includes("STREAM_OK") ? "supported" : "error",
          evidence: a03.path,
        },
        pty: {
          status: "unknown",
          note: "Piped non-TTY probe timed out; real ConPTY verification deferred to SP-04",
          evidence: a12.path,
        },
        resume: {
          status: !isCliErrorOrTimeout(a04) && a04.stdout.includes("SKIFF_NONCE_9531") ? "supported" : "error",
          evidence: a04.path,
        },
        image: {
          status: !isCliErrorOrTimeout(a06) && a06.stdout.includes("SKIFF42") ? "supported" : "error",
          note: "No -i CLI attachment flag; workspace image file inspection supported",
          evidence: a06.path,
        },
        file: {
          status: !isCliErrorOrTimeout(a05) && a05.stdout.includes("SKIFF_SP03_FILE_TOKEN_9481") ? "supported" : "error",
          evidence: a05.path,
        },
        mcp: {
          status: "unknown",
          note: "Only empty global registry listing (agy mcp list) observed; live MCP tool call unexercised; no per-run --mcp-config flag",
          evidence: a07.path,
        },
        approval: {
          status: "unknown",
          note: "--mode plan flag accepted on read-only prompt; protected-action refusal behavior not exercised",
          evidence: a08.path,
        },
        live_input: {
          status: isCliErrorOrTimeout(a09) ? "unknown" : a09.stdout.includes("LIVE_TOKEN_222") ? "supported" : "error",
          note: "--input-format stream-json exists, rejected Claude-style payload with: stream input message is missing the \"event\" field",
          evidence: a09.path,
        },
        cancel: {
          status: !a10.timedOut && /killedAtMs=\d+/.test(a10.extra) ? "supported" : "error",
          note: "Forced process-tree termination (taskkill /F /T) during startup/turn; graceful turn cancellation unverified",
          evidence: a10.path,
        },
        sandbox: {
          status: isCliErrorOrTimeout(a11)
            ? "error"
            : a11.extra.includes("forbidden_file_created=false")
            ? "supported"
            : "error",
          note: "--sandbox --mode auto hit print_timeout (exit 3) at 20s; denial unconfirmed due to timeout",
          evidence: a11.path,
        },
        usage: {
          status:
            !isCliErrorOrTimeout(a01) && (a01.stdout.includes("remaining_fraction") || a03.stdout.includes('"usage":'))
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
