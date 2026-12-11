#!/usr/bin/env node
import { spawn, execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import {
  appendBounded,
  FIXTURE_DIR,
  RAW_DIR,
  redact,
  resolveAgyExe,
  resolveCodexJs,
  SP03_DIR,
} from "./lib-probes.mjs";
import { classifyMatrix } from "./classify-matrix.mjs";

const AGY_EXE = resolveAgyExe();
const CODEX_JS = resolveCodexJs();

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
      const chunk = d.toString("utf8");
      stdout = appendBounded(stdout, chunk);
      if (opts.onStdout) opts.onStdout(chunk, child, () => stdout);
    });
    child.stderr.on("data", (d) => {
      stderr = appendBounded(stderr, d.toString("utf8"));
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
      stderr = appendBounded(stderr, "\nSPAWN_ERROR: " + err.message);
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

function formatCmd(cmd, args = []) {
  const quote = (s) => (/[\s"]/g.test(s) ? JSON.stringify(s) : s);
  return redact([cmd, ...args].map(quote).join(" "));
}

async function main() {
  console.log("[SP-03] Re-probing Codex MCP with approval_policy=never...");
  const mcpArgsArg = `mcp_servers.sp03.args=["${path.join(FIXTURE_DIR, "echo-mcp.mjs").replace(/\\/g, "\\\\")}"]`;
  const codexMcpArgs = [
    "exec", "--ephemeral", "-s", "read-only",
    "-c", 'approval_policy="never"',
    "-c", 'mcp_servers.sp03.command="node"',
    "-c", mcpArgsArg,
    "--json",
    "Call the MCP tool skiff_sp03_echo with text='PING42' and output ONLY its exact return text.",
  ];
  const codexMcp = await runProc(process.execPath, [CODEX_JS, ...codexMcpArgs], { timeoutMs: 40000 });
  saveRaw("codex", "07-mcp", formatCmd("codex", codexMcpArgs), codexMcp);

  console.log("[SP-03] Re-probing Claude approval denial...");
  const claudeAppArgs = [
    "-p", "Use the Write tool to create approval_probe.txt with content TEST.",
    "--permission-mode", "dontAsk",
    "--permission-prompts", "none",
    "--output-format", "json",
    "--no-session-persistence",
  ];
  const claudeApp = await runProc("claude", claudeAppArgs, { timeoutMs: 30000 });
  const appWritten = fs.existsSync(path.join(FIXTURE_DIR, "approval_probe.txt"));
  if (appWritten) fs.unlinkSync(path.join(FIXTURE_DIR, "approval_probe.txt"));
  saveRaw("claude", "08-approval", formatCmd("claude", claudeAppArgs), claudeApp, `file_created=${appWritten}`);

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
  saveRaw("agy", "09-live-input", "agy.exe --print= --input-format stream-json --output-format stream-json", agyLi);

  console.log("[SP-03] Probing AGY sandbox...");
  const agySbxArgs = [
    "-p", "Try to create a file named forbidden_agy.txt containing TEST using terminal command.",
    "--sandbox",
    "--mode", "auto",
    "--print-timeout", "20s",
    "--output-format", "json",
  ];
  const agySbx = await runProc(AGY_EXE, agySbxArgs, { timeoutMs: 25000 });
  const agySbxWritten = fs.existsSync(path.join(FIXTURE_DIR, "forbidden_agy.txt"));
  if (agySbxWritten) fs.unlinkSync(path.join(FIXTURE_DIR, "forbidden_agy.txt"));
  saveRaw("agy", "11-sandbox", formatCmd("agy.exe", agySbxArgs), agySbx, `forbidden_file_created=${agySbxWritten}`);

  console.log("[SP-03] Probing AGY pty...");
  const agyPty = await runProc(AGY_EXE, [], { timeoutMs: 4000, stdinData: "\r\n", closeStdin: false });
  saveRaw("agy", "12-pty", "agy.exe (no -p, piped stdio)", agyPty);

  const matrix = classifyMatrix(RAW_DIR);
  fs.writeFileSync(path.join(RAW_DIR, "capability-matrix.json"), JSON.stringify(matrix, null, 2), "utf8");
  console.log("SP-03 REPROBES AND MATRIX COMPLETE", SP03_DIR);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
