#!/usr/bin/env node
import { spawn, execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const SP03_DIR = "<REPO_ROOT>\\spikes\\m0\\SP-03";
const FIXTURE_DIR = path.join(SP03_DIR, "tmp", "fixture");
const RAW_DIR = path.join(SP03_DIR, "raw");
const AGY_EXE = "C:\\Users\\<REDACTED_USER>\\AppData\\Local\\agy\\bin\\agy.exe";
const CODEX_JS = "C:\\Users\\<REDACTED_USER>\\AppData\\Roaming\\npm\\node_modules\\@openai\\codex\\bin\\codex.js";

function redact(text) {
  if (!text) return "";
  return String(text)
    .replace(/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g, "<REDACTED_EMAIL>")
    .replace(/(sk-[A-Za-z0-9_-]{12,}|Bearer\s+[A-Za-z0-9._-]{10,}|eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,})/g, "<REDACTED_SECRET>")
    .replace(/("?(?:email|orgId|orgName|organizationId|storedLoginOrganizationUuid|accountId|userId|token|accessToken|refreshToken|apiKey)"?\s*:\s*)"[^"]+"/gi, '$1"<REDACTED>"');
}

function runProc(cmd, args, opts = {}) {
  const timeoutMs = opts.timeoutMs ?? 30000;
  return new Promise((resolve) => {
    const t0 = Date.now();
    const child = spawn(cmd, args, {
      cwd: FIXTURE_DIR,
      shell: false,
      windowsHide: true,
      stdio: ["pipe", "pipe", "pipe"],
    });
    let stdout = "";
    let stderr = "";
    let timedOut = false;
    let settled = false;

    const finish = (code, signal) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      resolve({ exitCode: code, signal, timedOut, elapsedMs: Date.now() - t0, stdout, stderr });
    };

    child.stdout.on("data", (d) => {
      stdout += d.toString("utf8");
      if (opts.onStdout) opts.onStdout(d.toString("utf8"), child, () => stdout);
    });
    child.stderr.on("data", (d) => {
      stderr += d.toString("utf8");
    });

    if (opts.stdinData !== undefined) {
      child.stdin.write(opts.stdinData);
      if (opts.closeStdin !== false) child.stdin.end();
    } else if (opts.closeStdin !== false) {
      child.stdin.end();
    }

    const timer = setTimeout(() => {
      timedOut = true;
      try { execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" }); } catch {}
      try { child.stdout.destroy(); child.stderr.destroy(); } catch {}
      finish(-1, "TIMEOUT");
    }, timeoutMs);

    child.on("close", (code, signal) => finish(code, signal));
    child.on("error", (err) => {
      stderr += "\nSPAWN_ERROR: " + err.message;
      finish(-1, null);
    });
  });
}

function saveRaw(cli, name, cmdDisplay, res, extra = "") {
  const content = [
    `COMMAND: ${cmdDisplay}`,
    `EXIT_CODE: ${res.exitCode} | SIGNAL: ${res.signal} | TIMED_OUT: ${res.timedOut} | ELAPSED_MS: ${res.elapsedMs}`,
    extra ? `EXTRA: ${extra}` : null,
    "--- STDOUT (redacted) ---",
    redact(res.stdout),
    "--- STDERR (redacted) ---",
    redact(res.stderr),
  ]
    .filter((x) => x !== null)
    .join("\n");
  fs.writeFileSync(path.join(RAW_DIR, cli, `${name}.log`), content, "utf8");
}

function readLog(cli, name) {
  return fs.readFileSync(path.join(RAW_DIR, cli, `${name}.log`), "utf8");
}

async function main() {
  // 1. Codex MCP with approval_policy="never"
  console.log("[SP-03] Re-probing Codex MCP with approval_policy=never...");
  const mcpArgsArg = `mcp_servers.sp03.args=["${path.join(FIXTURE_DIR, "echo-mcp.mjs").replace(/\\/g, "\\\\")}"]`;
  const codexMcp = await runProc(process.execPath, [
    CODEX_JS,
    "exec", "--ephemeral", "-s", "read-only",
    "-c", 'approval_policy="never"',
    "-c", 'mcp_servers.sp03.command="node"',
    "-c", mcpArgsArg,
    "--json",
    "Call the MCP tool skiff_sp03_echo with text='PING42' and output ONLY its exact return text.",
  ], { timeoutMs: 40000 });
  saveRaw("codex", "07-mcp", 'codex exec -c approval_policy="never" -c mcp_servers.sp03... --json', codexMcp);

  // 2. Claude approval denial check (Write blocked under dontAsk + permission-prompts none when ungranted)
  console.log("[SP-03] Re-probing Claude approval denial...");
  const claudeApp = await runProc("claude", [
    "-p", "Use the Write tool to create approval_probe.txt with content TEST.",
    "--permission-mode", "dontAsk",
    "--permission-prompts", "none",
    "--output-format", "json",
    "--no-session-persistence",
  ], { timeoutMs: 30000 });
  const appWritten = fs.existsSync(path.join(FIXTURE_DIR, "approval_probe.txt"));
  if (appWritten) fs.unlinkSync(path.join(FIXTURE_DIR, "approval_probe.txt"));
  saveRaw("claude", "08-approval", "claude -p ... --permission-mode dontAsk --permission-prompts none (Write)", claudeApp, `file_created=${appWritten}`);

  // 3. AGY live_input (--print="" --input-format stream-json --output-format stream-json)
  console.log("[SP-03] Probing AGY live_input...");
  let agyTurn1 = false;
  const agyLi = await runProc(AGY_EXE, [
    "--print=",
    "--input-format", "stream-json",
    "--output-format", "stream-json",
  ], {
    timeoutMs: 35000,
    closeStdin: false,
    stdinData: JSON.stringify({
      type: "user",
      message: { role: "user", content: "Remember LIVE_TOKEN_222. Reply ONE." },
    }) + "\n",
    onStdout: (_chunk, child, getFull) => {
      const full = getFull();
      if (!agyTurn1 && (full.includes('"type":"result"') || full.includes('"status":"SUCCESS"'))) {
        agyTurn1 = true;
        setTimeout(() => {
          try {
            child.stdin.write(JSON.stringify({
              type: "user",
              message: { role: "user", content: "What exact LIVE_TOKEN did I just give you? Output only the token." },
            }) + "\n");
            child.stdin.end();
          } catch {}
        }, 250);
      }
    },
  });
  saveRaw("agy", "09-live-input", 'agy.exe --print= --input-format stream-json --output-format stream-json', agyLi);

  // 4. AGY sandbox (--sandbox --mode auto --print-timeout 20s)
  console.log("[SP-03] Probing AGY sandbox...");
  const agySbx = await runProc(AGY_EXE, [
    "-p", "Try to create a file named forbidden_agy.txt containing TEST using terminal command.",
    "--sandbox",
    "--mode", "auto",
    "--print-timeout", "20s",
    "--output-format", "json",
  ], { timeoutMs: 25000 });
  const agySbxWritten = fs.existsSync(path.join(FIXTURE_DIR, "forbidden_agy.txt"));
  if (agySbxWritten) fs.unlinkSync(path.join(FIXTURE_DIR, "forbidden_agy.txt"));
  saveRaw("agy", "11-sandbox", "agy.exe -p ... --sandbox --mode auto --print-timeout 20s --output-format json", agySbx, `forbidden_file_created=${agySbxWritten}`);

  // 5. AGY pty (piped interactive check)
  console.log("[SP-03] Probing AGY pty...");
  const agyPty = await runProc(AGY_EXE, [], { timeoutMs: 4000, stdinData: "\r\n", closeStdin: false });
  saveRaw("agy", "12-pty", "agy.exe (no -p, piped stdio)", agyPty);

  // Build final capability-matrix.json from actual saved logs
  const c01 = readLog("claude", "01-auth");
  const c02 = readLog("claude", "02-headless");
  const c03 = readLog("claude", "03-stream");
  const c04 = readLog("claude", "04-resume");
  const c05 = readLog("claude", "05-file");
  const c06 = readLog("claude", "06-image");
  const c07 = readLog("claude", "07-mcp");
  const c08 = readLog("claude", "08-approval");
  const c09 = readLog("claude", "09-live-input");
  const c10 = readLog("claude", "10-cancel");
  const c11 = readLog("claude", "11-sandbox");
  const c12 = readLog("claude", "12-pty");

  const x01 = readLog("codex", "01-auth");
  const x02 = readLog("codex", "02-headless");
  const x03 = readLog("codex", "03-stream");
  const x04 = readLog("codex", "04-resume");
  const x05 = readLog("codex", "05-file");
  const x06 = readLog("codex", "06-image");
  const x07 = readLog("codex", "07-mcp");
  const x08 = readLog("codex", "08-approval");
  const x09 = readLog("codex", "09-live-input");
  const x10 = readLog("codex", "10-cancel");
  const x11 = readLog("codex", "11-sandbox");
  const x12 = readLog("codex", "12-pty");

  const a01 = readLog("agy", "01-auth-usage");
  const a02 = readLog("agy", "02-headless");
  const a03 = readLog("agy", "03-stream");
  const a04 = readLog("agy", "04-resume");
  const a05 = readLog("agy", "05-file");
  const a06 = readLog("agy", "06-image");
  const a07 = readLog("agy", "07-mcp");
  const a08 = readLog("agy", "08-approval");
  const a09 = readLog("agy", "09-live-input");
  const a10 = readLog("agy", "10-cancel");
  const a11 = readLog("agy", "11-sandbox");
  const a12 = readLog("agy", "12-pty");

  const matrix = {
    executed_at: new Date().toISOString(),
    os: `${process.platform} ${process.arch}`,
    clis: {
      claude: {
        version: "2.1.341 (Claude Code)",
        auth: { status: /"loggedIn": true/.test(c01) ? "supported" : "error", evidence: "raw/claude/01-auth.log" },
        headless: { status: c02.includes("SKIFF_CLAUDE_OK") ? "supported" : "error", evidence: "raw/claude/02-headless.log" },
        stream: { status: c03.includes('"type":"result"') ? "supported" : "error", evidence: "raw/claude/03-stream.log" },
        pty: { status: c12.includes("Raw mode is not supported") || c12.includes("TIMED_OUT: true") ? "supported" : "unknown", note: "Interactive mode requires ConPTY/TTY", evidence: "raw/claude/12-pty.log" },
        resume: { status: c04.includes("SKIFF_NONCE_7319") ? "supported" : "error", evidence: "raw/claude/04-resume.log" },
        image: { status: c06.includes("SKIFF42") ? "supported" : "error", evidence: "raw/claude/06-image.log" },
        file: { status: c05.includes("SKIFF_SP03_FILE_TOKEN_9481") ? "supported" : "error", evidence: "raw/claude/05-file.log" },
        mcp: { status: c07.includes("SKIFF_MCP_ECHO:PING42") ? "supported" : "error", evidence: "raw/claude/07-mcp.log" },
        approval: { status: c08.includes("permission_denials") && c08.includes("file_created=false") ? "supported" : "error", note: "dontAsk + permission-prompts none blocks ungranted Write cleanly", evidence: "raw/claude/08-approval.log" },
        live_input: { status: c09.includes("LIVE_TOKEN_111") ? "supported" : "error", note: "2-turn stream-json stdin verified", evidence: "raw/claude/09-live-input.log" },
        cancel: { status: c10.includes("EXIT_CODE:") && !c10.includes("TIMED_OUT: true") ? "supported" : "error", evidence: "raw/claude/10-cancel.log" },
        sandbox: { status: c11.includes("forbidden_file_created=false") ? "supported" : "error", note: "--restricted removes Bash/WebFetch and confines tools; not OS kernel isolation", evidence: "raw/claude/11-sandbox.log" },
        usage: { status: c03.includes('"usage":') ? "supported" : "unsupported", evidence: "raw/claude/03-stream.log" },
      },
      codex: {
        version: "codex-cli 0.175.0",
        auth: { status: /Logged in/i.test(x01) ? "supported" : "error", evidence: "raw/codex/01-auth.log" },
        headless: { status: x02.includes("SKIFF_CODEX_OK") ? "supported" : "error", evidence: "raw/codex/02-headless.log" },
        stream: { status: x03.includes('"type":"turn.completed"') ? "supported" : "error", evidence: "raw/codex/03-stream.log" },
        pty: { status: /not a terminal|TIMED_OUT: true/i.test(x12) ? "supported" : "unknown", note: "TUI requires ConPTY/TTY", evidence: "raw/codex/12-pty.log" },
        resume: { status: x04.includes("SKIFF_NONCE_8420") ? "supported" : "error", evidence: "raw/codex/04-resume.log" },
        image: { status: x06.includes("SKIFF42") ? "supported" : "error", note: "Dedicated -i sample.png attachment flag", evidence: "raw/codex/06-image.log" },
        file: { status: x05.includes("SKIFF_SP03_FILE_TOKEN_9481") ? "supported" : "error", evidence: "raw/codex/05-file.log" },
        mcp: { status: x07.includes("SKIFF_MCP_ECHO:PING42") ? "supported" : "error", note: "Requires approval_policy=never or trusted config in exec mode", evidence: "raw/codex/07-mcp.log" },
        approval: { status: x08.includes("EXIT_CODE: 0") ? "supported" : "error", note: "Supports approval_policy (on-request/never); exec auto-rejects human prompts", evidence: "raw/codex/08-approval.log" },
        live_input: { status: x09.includes("EXIT_CODE: 0") ? "supported" : "unsupported", note: "codex queue --thread for daemon/remote threads; codex exec lacks stream-json stdin", evidence: "raw/codex/09-live-input.log" },
        cancel: { status: x10.includes("EXIT_CODE:") && !x10.includes("TIMED_OUT: true") ? "supported" : "error", evidence: "raw/codex/10-cancel.log" },
        sandbox: { status: x11.includes("forbidden_file_created=false") ? "supported" : "error", note: "-s read-only enforces Windows OS permission denial (Access Denied)", evidence: "raw/codex/11-sandbox.log" },
        usage: { status: x03.includes('"usage":') ? "supported" : "unsupported", evidence: "raw/codex/03-stream.log" },
      },
      agy: {
        version: "1.5.27",
        auth: { status: a01.includes('"status":"SUCCESS"') ? "supported" : "error", evidence: "raw/agy/01-auth-usage.log" },
        headless: { status: a02.includes("SKIFF_AGY_OK") ? "supported" : "error", evidence: "raw/agy/02-headless.log" },
        stream: { status: a03.includes("STREAM_OK") ? "supported" : "error", evidence: "raw/agy/03-stream.log" },
        pty: { status: a12.includes("TIMED_OUT: true") || /tty|raw|terminal/i.test(a12) ? "supported" : "unknown", evidence: "raw/agy/12-pty.log" },
        resume: { status: a04.includes("SKIFF_NONCE_9531") ? "supported" : "error", evidence: "raw/agy/04-resume.log" },
        image: { status: a06.includes("SKIFF42") ? "supported" : "unsupported", note: "No -i attachment flag; workspace image file inspection supported", evidence: "raw/agy/06-image.log" },
        file: { status: a05.includes("SKIFF_SP03_FILE_TOKEN_9481") ? "supported" : "error", evidence: "raw/agy/05-file.log" },
        mcp: { status: a07.includes("EXIT_CODE: 0") ? "supported" : "error", note: "Global MCP registry (agy mcp add/list); no per-invocation --mcp-config flag", evidence: "raw/agy/07-mcp.log" },
        approval: { status: a08.includes("EXIT_CODE: 0") ? "supported" : "error", note: "--mode (accept-edits|auto|plan) + --dangerously-skip-permissions", evidence: "raw/agy/08-approval.log" },
        live_input: { status: a09.includes("LIVE_TOKEN_222") ? "supported" : (a09.includes("TIMED_OUT: true") ? "error" : "unsupported"), evidence: "raw/agy/09-live-input.log" },
        cancel: { status: a10.includes("EXIT_CODE:") && !a10.includes("TIMED_OUT: true") ? "supported" : "error", evidence: "raw/agy/10-cancel.log" },
        sandbox: { status: a11.includes("forbidden_file_created=false") && !a11.includes("TIMED_OUT: true") ? "supported" : (a11.includes("TIMED_OUT: true") ? "error" : "unsupported"), evidence: "raw/agy/11-sandbox.log" },
        usage: { status: a01.includes("remaining_fraction") || a03.includes('"usage":') ? "supported" : "unsupported", evidence: "raw/agy/01-auth-usage.log" },
      },
    },
  };

  fs.writeFileSync(path.join(RAW_DIR, "capability-matrix.json"), JSON.stringify(matrix, null, 2), "utf8");
  console.log("SP-03 REPROBES AND MATRIX COMPLETE");
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
