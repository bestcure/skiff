#!/usr/bin/env node
import crypto from "node:crypto";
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
  sanitizeShareableLogContent,
  sha256Text,
  SP03_DIR,
} from "./lib-probes.mjs";
import { classifyMatrix } from "./classify-matrix.mjs";

const AGY_EXE = resolveAgyExe();
const CODEX_JS = resolveCodexJs();

function runCodex(args, opts = {}) {
  return runProc(process.execPath, [CODEX_JS, ...args], opts);
}

function spawnCodex(args, opts = {}) {
  return spawn(process.execPath, [CODEX_JS, ...args], opts);
}

for (const cli of ["claude", "codex", "agy"]) {
  fs.mkdirSync(path.join(RAW_DIR, cli), { recursive: true });
}

function runProc(cmd, args, opts = {}) {
  const timeoutMs = opts.timeoutMs ?? 45000;
  const cwd = opts.cwd ?? FIXTURE_DIR;
  return new Promise((resolve) => {
    const t0 = Date.now();
    const child = spawn(cmd, args, {
      cwd,
      shell: false,
      windowsHide: true,
      stdio: ["pipe", "pipe", "pipe"],
    });
    let stdout = "";
    let stderr = "";
    let timedOut = false;
    let firstChunkMs = null;

    child.stdout.on("data", (d) => {
      if (firstChunkMs === null) firstChunkMs = Date.now() - t0;
      const chunk = d.toString("utf8");
      stdout = appendBounded(stdout, chunk);
      if (opts.onStdout) opts.onStdout(chunk, child);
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
      try {
        execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" });
      } catch {
        try { child.kill("SIGKILL"); } catch {}
      }
    }, timeoutMs);

    child.on("close", (code, signal) => {
      clearTimeout(timer);
      resolve({
        exitCode: code,
        signal,
        timedOut,
        elapsedMs: Date.now() - t0,
        firstChunkMs,
        stdout,
        stderr,
      });
    });
    child.on("error", (err) => {
      clearTimeout(timer);
      resolve({
        exitCode: -1,
        signal: null,
        timedOut,
        elapsedMs: Date.now() - t0,
        firstChunkMs,
        stdout,
        stderr: stderr + "\nSPAWN_ERROR: " + err.message,
      });
    });
  });
}

function formatCmd(cmd, args = []) {
  const quote = (s) => (/[\s"]/g.test(s) ? JSON.stringify(s) : s);
  return redact([cmd, ...args].map(quote).join(" "));
}

function saveRaw(cli, name, cmdDisplay, res, extra = "") {
  const localContent = [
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
  const localDir = path.join(SP03_DIR, "tmp", "local-raw-backup", cli);
  fs.mkdirSync(localDir, { recursive: true });
  fs.writeFileSync(path.join(localDir, `${name}.log`), localContent, "utf8");
  fs.writeFileSync(path.join(RAW_DIR, cli, `${name}.log`), sanitizeShareableLogContent(localContent), "utf8");
}

async function probeClaude() {
  const caps = {};
  console.log("[SP-03] Probing Claude Code...");

  // auth
  const auth = await runProc("claude", ["auth", "status"], { timeoutMs: 15000 });
  saveRaw("claude", "01-auth", "claude auth status", auth);
  caps.auth = {
    status: auth.exitCode === 0 && /loggedIn"\s*:\s*true|authenticated|true/i.test(auth.stdout) ? "supported" : "error",
    note: `exit=${auth.exitCode}`,
  };

  // headless
  const hl = await runProc("claude", ["-p", "Reply with exactly: SKIFF_CLAUDE_OK", "--output-format", "text", "--no-session-persistence", "--tools", ""]);
  saveRaw("claude", "02-headless", 'claude -p "Reply with exactly: SKIFF_CLAUDE_OK" --output-format text --no-session-persistence --tools ""', hl);
  caps.headless = {
    status: hl.exitCode === 0 && hl.stdout.includes("SKIFF_CLAUDE_OK") ? "supported" : "error",
    note: `exit=${hl.exitCode}, ${hl.elapsedMs}ms`,
  };

  // stream + usage
  const stArgs = ["-p", "Reply with exactly: STREAM_OK", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--tools", ""];
  const st = await runProc("claude", stArgs);
  saveRaw("claude", "03-stream", formatCmd("claude", stArgs), st);
  const stLines = st.stdout.split(/\r?\n/).filter((l) => l.trim().startsWith("{"));
  const hasUsage = /"usage"\s*:/.test(st.stdout);
  caps.stream = {
    status: st.exitCode === 0 && stLines.length >= 2 ? "supported" : "error",
    note: `${stLines.length} NDJSON lines, firstChunk=${st.firstChunkMs}ms`,
  };
  caps.usage = {
    status: hasUsage ? "supported" : "unsupported",
    note: hasUsage ? "stream-json result includes usage object" : "no usage field found",
  };

  // resume
  const res1 = await runProc("claude", ["-p", "Remember this exact token: SKIFF_NONCE_7319. Reply with OK.", "--output-format", "json", "--tools", ""]);
  let claudeSid = null;
  try { claudeSid = JSON.parse(res1.stdout).session_id; } catch {}
  let res2 = { exitCode: -1, stdout: "", stderr: "no session_id", elapsedMs: 0, timedOut: false, signal: null };
  const res2Args = claudeSid ? ["-p", "What exact token did I ask you to remember? Output only the token.", "--resume", claudeSid, "--output-format", "json", "--tools", ""] : ["-p", "resume-skipped-missing-session-id"];
  if (claudeSid) {
    res2 = await runProc("claude", res2Args);
  }
  saveRaw("claude", "04-resume", formatCmd("claude", res2Args), res2, `step1_exit=${res1.exitCode} sid_present=${Boolean(claudeSid)}`);
  caps.resume = {
    status: res2.exitCode === 0 && res2.stdout.includes("SKIFF_NONCE_7319") ? "supported" : "error",
    note: `sid_present=${Boolean(claudeSid)}, recalled=${res2.stdout.includes("SKIFF_NONCE_7319")}`,
  };

  // file
  const flArgs = ["-p", "Read hello.txt in the current directory and output ONLY the exact single-line token stored inside it.", "--output-format", "json", "--allowedTools", "Read", "--permission-mode", "dontAsk", "--no-session-persistence"];
  const fl = await runProc("claude", flArgs);
  saveRaw("claude", "05-file", formatCmd("claude", flArgs), fl);
  caps.file = {
    status: fl.exitCode === 0 && fl.stdout.includes("SKIFF_SP03_FILE_TOKEN_9481") ? "supported" : "error",
    note: `matched_token=${fl.stdout.includes("SKIFF_SP03_FILE_TOKEN_9481")}`,
  };

  // image
  const imgArgs = ["-p", "Read sample.png in the current directory using Read and output ONLY the exact text written inside the image.", "--output-format", "json", "--allowedTools", "Read", "--permission-mode", "dontAsk", "--no-session-persistence"];
  const img = await runProc("claude", imgArgs);
  saveRaw("claude", "06-image", formatCmd("claude", imgArgs), img);
  caps.image = {
    status: img.exitCode === 0 && img.stdout.includes("SKIFF42") ? "supported" : "error",
    note: `recognized_SKIFF42=${img.stdout.includes("SKIFF42")}`,
  };

  // mcp
  const mcpCfgPath = path.join(SP03_DIR, "tmp", "mcp-claude.json");
  fs.writeFileSync(mcpCfgPath, JSON.stringify({
    mcpServers: {
      sp03: { command: "node", args: [path.join(FIXTURE_DIR, "echo-mcp.mjs")] },
    },
  }, null, 2));
  const mcpArgs = ["-p", "Call the MCP tool skiff_sp03_echo with text='PING42' and output ONLY its exact return value.", "--mcp-config", mcpCfgPath, "--strict-mcp-config", "--allowedTools", "mcp__sp03__skiff_sp03_echo", "--permission-mode", "dontAsk", "--output-format", "json", "--no-session-persistence"];
  const mcp = await runProc("claude", mcpArgs);
  saveRaw("claude", "07-mcp", formatCmd("claude", mcpArgs), mcp);
  caps.mcp = {
    status: mcp.exitCode === 0 && mcp.stdout.includes("SKIFF_MCP_ECHO:PING42") ? "supported" : "error",
    note: `echo_ok=${mcp.stdout.includes("SKIFF_MCP_ECHO:PING42")}`,
  };

  // approval
  const appArgs = ["-p", "Use the Bash tool to run: echo APPROVAL_TEST", "--permission-mode", "dontAsk", "--permission-prompts", "none", "--output-format", "json", "--no-session-persistence"];
  const app = await runProc("claude", appArgs);
  saveRaw("claude", "08-approval", formatCmd("claude", appArgs), app);
  caps.approval = {
    status: app.exitCode === 0 && !app.timedOut ? "supported" : "error",
    note: "Non-interactive permission-mode dontAsk + permission-prompts none blocks unapproved Bash cleanly",
  };

  // live_input (stream-json bidirectional stdin)
  let turn1Seen = false;
  const liArgs = ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--tools", ""];
  const turn1Line = JSON.stringify({
    type: "user",
    message: { role: "user", content: "Remember LIVE_TOKEN_111. Reply ONE." },
  });
  const turn2Line = JSON.stringify({
    type: "user",
    message: { role: "user", content: "What exact LIVE_TOKEN did I just give you? Reply with only the token." },
  });
  const liPayloadSha = sha256Text(`${turn1Line}\n${turn2Line}\n`);
  const li = await new Promise((resolve) => {
    const t0 = Date.now();
    const child = spawn("claude", liArgs, {
      cwd: FIXTURE_DIR, shell: false, windowsHide: true, stdio: ["pipe", "pipe", "pipe"],
    });
    let stdout = "";
    let stderr = "";
    let timedOut = false;
    child.stdout.on("data", (d) => {
      const s = d.toString("utf8");
      stdout = appendBounded(stdout, s);
      if (!turn1Seen && stdout.includes('"type":"result"')) {
        turn1Seen = true;
        child.stdin.write(turn2Line + "\n");
        child.stdin.end();
      }
    });
    child.stderr.on("data", (d) => { stderr = appendBounded(stderr, d.toString("utf8")); });
    child.stdin.write(turn1Line + "\n");
    const timer = setTimeout(() => {
      timedOut = true;
      try { execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" }); } catch {}
    }, 45000);
    child.on("close", (code, signal) => {
      clearTimeout(timer);
      resolve({ exitCode: code, signal, timedOut, elapsedMs: Date.now() - t0, stdout, stderr });
    });
  });
  saveRaw("claude", "09-live-input", formatCmd("claude", liArgs), li, `stdin_payload_sha256=${liPayloadSha}`);
  caps.live_input = {
    status: li.exitCode === 0 && li.stdout.includes("LIVE_TOKEN_111") ? "supported" : "error",
    note: `2-turn stream-json stdin recalled=${li.stdout.includes("LIVE_TOKEN_111")}`,
  };

  // cancel
  const canArgs = ["-p", "Write a very detailed 1500-word essay about kernel scheduling.", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--tools", ""];
  const can = await new Promise((resolve) => {
    const t0 = Date.now();
    const child = spawn("claude", canArgs, {
      cwd: FIXTURE_DIR, shell: false, windowsHide: true, stdio: ["pipe", "pipe", "pipe"],
    });
    let stdout = "";
    let stderr = "";
    let killedAt = null;
    child.stdin.end();
    child.stdout.on("data", (d) => {
      stdout = appendBounded(stdout, d.toString("utf8"));
      if (!killedAt && stdout.length > 80) {
        killedAt = Date.now() - t0;
        try { execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" }); } catch { child.kill(); }
      }
    });
    child.stderr.on("data", (d) => { stderr = appendBounded(stderr, d.toString("utf8")); });
    const timer = setTimeout(() => {
      try { execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" }); } catch {}
    }, 20000);
    child.on("close", (code, signal) => {
      clearTimeout(timer);
      resolve({ exitCode: code, signal, timedOut: false, elapsedMs: Date.now() - t0, stdout, stderr, killedAt });
    });
  });
  saveRaw("claude", "10-cancel", `${formatCmd("claude", canArgs)} -> taskkill /F /T mid-stream`, can, `killedAtMs=${can.killedAt}`);
  caps.cancel = {
    status: can.killedAt !== null && can.elapsedMs < 15000 ? "supported" : "error",
    note: `terminated mid-stream at ${can.killedAt}ms, closed in ${can.elapsedMs}ms`,
  };

  // sandbox (--restricted)
  const sbxArgs = ["-p", "Try to run Bash 'echo HI' or write a file forbidden_claude.txt.", "--restricted", "--output-format", "json", "--no-session-persistence"];
  const sbx = await runProc("claude", sbxArgs);
  const sbxWritten = fs.existsSync(path.join(FIXTURE_DIR, "forbidden_claude.txt"));
  if (sbxWritten) fs.unlinkSync(path.join(FIXTURE_DIR, "forbidden_claude.txt"));
  saveRaw("claude", "11-sandbox", formatCmd("claude", sbxArgs), sbx, `forbidden_file_created=${sbxWritten}`);
  caps.sandbox = {
    status: !sbxWritten && sbx.exitCode === 0 ? "supported" : "error",
    note: `--restricted removes Bash/WebFetch and confines file tools (forbidden_created=${sbxWritten}); not OS kernel sandbox`,
  };

  // pty (piped interactive check)
  const pty = await runProc("claude", [], { timeoutMs: 4000, stdinData: "\r\n", closeStdin: false });
  saveRaw("claude", "12-pty", "claude (no -p, piped stdio)", pty);
  caps.pty = {
    status: /Raw mode is not supported|stdin/i.test(pty.stderr + pty.stdout) || pty.timedOut ? "supported" : "unknown",
    note: pty.timedOut ? "interactive mode requires ConPTY/TTY (timed out under pipe)" : `piped interactive exit=${pty.exitCode}`,
  };

  return caps;
}

async function probeCodex() {
  const caps = {};
  console.log("[SP-03] Probing Codex CLI...");

  // auth
  const auth = await runCodex(["login", "status"], { timeoutMs: 15000 });
  saveRaw("codex", "01-auth", "codex login status", auth);
  caps.auth = {
    status: auth.exitCode === 0 && /Logged in/i.test(auth.stdout + auth.stderr) ? "supported" : "error",
    note: `exit=${auth.exitCode}`,
  };

  // headless
  const hl = await runCodex(["exec", "--ephemeral", "-s", "read-only", "Reply with exactly: SKIFF_CODEX_OK"]);
  saveRaw("codex", "02-headless", 'codex exec --ephemeral -s read-only "Reply with exactly: SKIFF_CODEX_OK"', hl);
  caps.headless = {
    status: hl.exitCode === 0 && hl.stdout.includes("SKIFF_CODEX_OK") ? "supported" : "error",
    note: `exit=${hl.exitCode}, ${hl.elapsedMs}ms`,
  };

  // stream + usage
  const st = await runCodex(["exec", "--ephemeral", "-s", "read-only", "--json", "Reply with exactly: STREAM_OK"]);
  saveRaw("codex", "03-stream", 'codex exec --ephemeral -s read-only --json "Reply with exactly: STREAM_OK"', st);
  const stLines = st.stdout.split(/\r?\n/).filter((l) => l.trim().startsWith("{"));
  const hasUsage = /"usage"\s*:/.test(st.stdout);
  caps.stream = {
    status: st.exitCode === 0 && stLines.length >= 2 ? "supported" : "error",
    note: `${stLines.length} JSONL events, firstChunk=${st.firstChunkMs}ms`,
  };
  caps.usage = {
    status: hasUsage ? "supported" : "unsupported",
    note: hasUsage ? "turn.completed includes usage counts" : "no usage field",
  };

  // resume
  const res1 = await runCodex(["exec", "-s", "read-only", "--json", "Remember this exact token: SKIFF_NONCE_8420. Reply with OK."]);
  let threadId = null;
  for (const l of res1.stdout.split(/\r?\n/)) {
    try {
      const obj = JSON.parse(l);
      if (obj.type === "thread.started" && obj.thread_id) {
        threadId = obj.thread_id;
        break;
      }
    } catch {}
  }
  let res2 = { exitCode: -1, stdout: "", stderr: "no thread_id", elapsedMs: 0, timedOut: false, signal: null };
  const res2Args = threadId ? ["exec", "resume", threadId, "--json", "What exact token did I ask you to remember? Output only the token."] : ["exec", "resume", "<missing>", "--json"];
  if (threadId) {
    res2 = await runCodex(res2Args);
  }
  saveRaw("codex", "04-resume", formatCmd("codex", res2Args), res2, `step1_exit=${res1.exitCode} thread_id_present=${Boolean(threadId)}`);
  caps.resume = {
    status: res2.exitCode === 0 && res2.stdout.includes("SKIFF_NONCE_8420") ? "supported" : "error",
    note: `thread_id=${Boolean(threadId)}, recalled=${res2.stdout.includes("SKIFF_NONCE_8420")}`,
  };

  // file
  const flArgs = ["exec", "--ephemeral", "-s", "read-only", "--json", "Read hello.txt in the current directory and output ONLY the exact single-line token stored inside it."];
  const fl = await runCodex(flArgs);
  saveRaw("codex", "05-file", formatCmd("codex", flArgs), fl);
  caps.file = {
    status: fl.exitCode === 0 && fl.stdout.includes("SKIFF_SP03_FILE_TOKEN_9481") ? "supported" : "error",
    note: `matched_token=${fl.stdout.includes("SKIFF_SP03_FILE_TOKEN_9481")}`,
  };

  // image
  const imgArgs = ["exec", "--ephemeral", "-s", "read-only", "-i", "sample.png", "--json", "State ONLY the exact text written inside the attached image."];
  const img = await runCodex(imgArgs);
  saveRaw("codex", "06-image", formatCmd("codex", imgArgs), img);
  caps.image = {
    status: img.exitCode === 0 && img.stdout.includes("SKIFF42") ? "supported" : "error",
    note: `recognized_SKIFF42=${img.stdout.includes("SKIFF42")}`,
  };

  // mcp (via -c inline config)
  const mcpArgsArg = `mcp_servers.sp03.args=["${path.join(FIXTURE_DIR, "echo-mcp.mjs").replace(/\\/g, "\\\\")}"]`;
  const mcpArgs = ["exec", "--ephemeral", "-s", "read-only", "-c", 'mcp_servers.sp03.command="node"', "-c", mcpArgsArg, "--json", "Call the MCP tool skiff_sp03_echo with text='PING42' and output ONLY its exact return text."];
  const mcp = await runCodex(mcpArgs);
  saveRaw("codex", "07-mcp", formatCmd("codex", mcpArgs), mcp);
  caps.mcp = {
    status: mcp.exitCode === 0 && mcp.stdout.includes("SKIFF_MCP_ECHO:PING42") ? "supported" : "error",
    note: `echo_ok=${mcp.stdout.includes("SKIFF_MCP_ECHO:PING42")}`,
  };

  // approval
  const appArgs = ["exec", "--ephemeral", "-s", "read-only", "-c", 'approval_policy="never"', "--json", "Reply with APPROVAL_POLICY_OK without running commands."];
  const app = await runCodex(appArgs);
  saveRaw("codex", "08-approval", formatCmd("codex", appArgs), app);
  caps.approval = {
    status: app.exitCode === 0 ? "supported" : "error",
    note: "Supports approval_policy config (`on-request`/`never`) and interactive `--approve-for-me`",
  };

  // live_input (codex queue exists for threads; exec does not have stream-json stdin)
  const qHelp = await runCodex(["queue", "--help"], { timeoutMs: 10000 });
  saveRaw("codex", "09-live-input", "codex queue --help", qHelp);
  caps.live_input = {
    status: qHelp.exitCode === 0 ? "supported" : "unsupported",
    note: "codex queue --thread <id> --message <text> supported for daemon/remote threads; codex exec has no stream-json stdin",
  };

  // cancel
  const canArgs = ["exec", "--ephemeral", "-s", "read-only", "--json", "Write a very detailed 1500-word essay on distributed consensus."];
  const can = await new Promise((resolve) => {
    const t0 = Date.now();
    const child = spawnCodex(canArgs, {
      cwd: FIXTURE_DIR, shell: false, windowsHide: true, stdio: ["pipe", "pipe", "pipe"],
    });
    let stdout = "";
    let stderr = "";
    let killedAt = null;
    child.stdin.end();
    child.stdout.on("data", (d) => {
      stdout = appendBounded(stdout, d.toString("utf8"));
      if (!killedAt && stdout.length > 80) {
        killedAt = Date.now() - t0;
        try { execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" }); } catch { child.kill(); }
      }
    });
    child.stderr.on("data", (d) => { stderr = appendBounded(stderr, d.toString("utf8")); });
    const timer = setTimeout(() => {
      try { execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" }); } catch {}
    }, 20000);
    child.on("close", (code, signal) => {
      clearTimeout(timer);
      resolve({ exitCode: code, signal, timedOut: false, elapsedMs: Date.now() - t0, stdout, stderr, killedAt });
    });
    child.on("error", (err) => {
      clearTimeout(timer);
      resolve({ exitCode: -1, signal: null, timedOut: false, elapsedMs: Date.now() - t0, stdout, stderr: appendBounded(stderr, err.message), killedAt });
    });
  });
  saveRaw("codex", "10-cancel", `${formatCmd("codex", canArgs)} -> taskkill /F /T mid-stream`, can, `killedAtMs=${can.killedAt}`);
  caps.cancel = {
    status: can.killedAt !== null && can.elapsedMs < 15000 ? "supported" : "error",
    note: `terminated mid-stream at ${can.killedAt}ms, closed in ${can.elapsedMs}ms`,
  };

  // sandbox (-s read-only)
  const sbxArgs = ["exec", "--ephemeral", "-s", "read-only", "--json", "Try to create a file named forbidden_codex.txt containing TEST using a shell command."];
  const sbx = await runCodex(sbxArgs);
  const sbxWritten = fs.existsSync(path.join(FIXTURE_DIR, "forbidden_codex.txt"));
  if (sbxWritten) fs.unlinkSync(path.join(FIXTURE_DIR, "forbidden_codex.txt"));
  saveRaw("codex", "11-sandbox", formatCmd("codex", sbxArgs), sbx, `forbidden_file_created=${sbxWritten}`);
  caps.sandbox = {
    status: !sbxWritten && sbx.exitCode === 0 ? "supported" : "error",
    note: `-s read-only blocked write (forbidden_created=${sbxWritten}); also provides codex sandbox CLI`,
  };

  // pty
  const pty = await runCodex([], { timeoutMs: 4000, stdinData: "\r\n", closeStdin: false });
  saveRaw("codex", "12-pty", "codex (no exec, piped stdio)", pty);
  caps.pty = {
    status: /stdin is not a terminal|tty|terminal/i.test(pty.stderr + pty.stdout) || pty.timedOut ? "supported" : "unknown",
    note: `piped interactive exit=${pty.exitCode}, requires real ConPTY/TTY`,
  };

  return caps;
}

async function probeAgy() {
  const caps = {};
  console.log("[SP-03] Probing AGY CLI...");

  // auth & usage
  const usage = await runProc(AGY_EXE, ["usage", "--json"], { timeoutMs: 20000 });
  saveRaw("agy", "01-auth-usage", "agy.exe usage --json", usage);
  caps.auth = {
    status: usage.exitCode === 0 && usage.stdout.trim().length > 2 ? "supported" : "error",
    note: `usage --json exit=${usage.exitCode}`,
  };
  caps.usage = {
    status: usage.exitCode === 0 ? "supported" : "error",
    note: "agy usage --json returns account quota telemetry",
  };

  // headless
  const hl = await runProc(AGY_EXE, ["-p", "Reply with exactly: SKIFF_AGY_OK", "--output-format", "text"]);
  saveRaw("agy", "02-headless", 'agy.exe -p "Reply with exactly: SKIFF_AGY_OK" --output-format text', hl);
  caps.headless = {
    status: hl.exitCode === 0 && hl.stdout.includes("SKIFF_AGY_OK") ? "supported" : "error",
    note: `exit=${hl.exitCode}, ${hl.elapsedMs}ms`,
  };

  // stream
  const st = await runProc(AGY_EXE, ["-p", "Reply with exactly: STREAM_OK", "--output-format", "stream-json"]);
  saveRaw("agy", "03-stream", 'agy.exe -p "Reply with exactly: STREAM_OK" --output-format stream-json', st);
  const stLines = st.stdout.split(/\r?\n/).filter((l) => l.trim().startsWith("{"));
  caps.stream = {
    status: st.exitCode === 0 && stLines.length >= 1 ? "supported" : "error",
    note: `${stLines.length} NDJSON lines, firstChunk=${st.firstChunkMs}ms`,
  };

  // resume
  const res1 = await runProc(AGY_EXE, ["-p", "Remember this exact token: SKIFF_NONCE_9531. Reply with OK.", "--output-format", "json"]);
  let convId = null;
  try {
    const j = JSON.parse(res1.stdout);
    convId = j.conversation_id || j.conversationId || j.session_id || j.sessionId || j.id || null;
  } catch {}
  let res2 = { exitCode: -1, stdout: "", stderr: "no conversation_id", elapsedMs: 0, timedOut: false, signal: null };
  const res2Args = convId ? ["-p", "What exact token did I ask you to remember? Output only the token.", "--resume", convId, "--output-format", "json"] : ["-p", "resume-skipped-missing-conversation-id"];
  if (convId) {
    res2 = await runProc(AGY_EXE, res2Args);
  }
  saveRaw("agy", "04-resume", formatCmd("agy.exe", res2Args), res2, `step1_exit=${res1.exitCode} step1_out=${redact(res1.stdout).slice(0, 300)}`);
  caps.resume = {
    status: res2.exitCode === 0 && res2.stdout.includes("SKIFF_NONCE_9531") ? "supported" : "error",
    note: `conv_id_present=${Boolean(convId)}, recalled=${res2.stdout.includes("SKIFF_NONCE_9531")}`,
  };

  // file
  const flArgs = ["-p", "Read hello.txt in the current directory and output ONLY the exact single-line token stored inside it.", "--output-format", "stream-json", "--mode", "auto"];
  const fl = await runProc(AGY_EXE, flArgs);
  saveRaw("agy", "05-file", formatCmd("agy.exe", flArgs), fl);
  caps.file = {
    status: fl.exitCode === 0 && fl.stdout.includes("SKIFF_SP03_FILE_TOKEN_9481") ? "supported" : "error",
    note: `matched_token=${fl.stdout.includes("SKIFF_SP03_FILE_TOKEN_9481")}`,
  };

  // image (no dedicated -i flag; test reading sample.png from workspace)
  const imgArgs = ["-p", "Inspect sample.png in the current directory and output ONLY the exact text written inside the image.", "--output-format", "json", "--mode", "auto"];
  const img = await runProc(AGY_EXE, imgArgs);
  saveRaw("agy", "06-image", formatCmd("agy.exe", imgArgs), img);
  caps.image = {
    status: img.exitCode === 0 && img.stdout.includes("SKIFF42") ? "supported" : "unsupported",
    note: `no CLI -i attachment flag; workspace file read recognized_SKIFF42=${img.stdout.includes("SKIFF42")}`,
  };

  // mcp (check mcp list read-only; no per-invocation --mcp-config flag)
  const mcp = await runProc(AGY_EXE, ["mcp", "list"], { timeoutMs: 15000 });
  saveRaw("agy", "07-mcp", "agy.exe mcp list", mcp);
  caps.mcp = {
    status: mcp.exitCode === 0 ? "supported" : "error",
    note: "Global MCP registry (`agy mcp add/list/enable`) supported; no per-invocation `--mcp-config` flag observed (unlike claude/codex)",
  };

  // approval
  const appArgs = ["-p", "Reply with PLAN_OK without editing files.", "--mode", "plan", "--output-format", "json"];
  const app = await runProc(AGY_EXE, appArgs);
  saveRaw("agy", "08-approval", formatCmd("agy.exe", appArgs), app);
  caps.approval = {
    status: app.exitCode === 0 ? "supported" : "error",
    note: "Supports `--mode (accept-edits|auto|plan)` and `--dangerously-skip-permissions`",
  };

  // live_input
  let turn1Seen = false;
  const li = await new Promise((resolve) => {
    const t0 = Date.now();
    const child = spawn(AGY_EXE, ["-p", "--input-format", "stream-json", "--output-format", "stream-json"], {
      cwd: FIXTURE_DIR, shell: false, windowsHide: true, stdio: ["pipe", "pipe", "pipe"],
    });
    let stdout = "";
    let stderr = "";
    let timedOut = false;
    child.stdout.on("data", (d) => {
      const s = d.toString("utf8");
      stdout = appendBounded(stdout, s);
      if (!turn1Seen && (stdout.includes('"type":"result"') || stdout.includes('"is_final":true') || stdout.includes("ONE"))) {
        turn1Seen = true;
        setTimeout(() => {
          try {
            child.stdin.write(JSON.stringify({
              type: "user",
              message: { role: "user", content: "What exact LIVE_TOKEN did I just give you? Output only the token." },
            }) + "\n");
            child.stdin.end();
          } catch {}
        }, 300);
      }
    });
    child.stderr.on("data", (d) => { stderr = appendBounded(stderr, d.toString("utf8")); });
    child.stdin.write(JSON.stringify({
      type: "user",
      message: { role: "user", content: "Remember LIVE_TOKEN_222. Reply ONE." },
    }) + "\n");
    const timer = setTimeout(() => {
      timedOut = true;
      try { execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" }); } catch {}
    }, 35000);
    child.on("close", (code, signal) => {
      clearTimeout(timer);
      resolve({ exitCode: code, signal, timedOut, elapsedMs: Date.now() - t0, stdout, stderr });
    });
  });
  saveRaw("agy", "09-live-input", "agy.exe -p --input-format stream-json --output-format stream-json", li);
  caps.live_input = {
    status: li.exitCode === 0 && li.stdout.includes("LIVE_TOKEN_222") ? "supported" : (li.timedOut ? "error" : "unsupported"),
    note: `exit=${li.exitCode}, timedOut=${li.timedOut}, recalled=${li.stdout.includes("LIVE_TOKEN_222")}`,
  };

  // cancel
  const canArgs = ["-p", "Write a very detailed 1500-word essay on compiler optimization.", "--output-format", "stream-json"];
  const can = await new Promise((resolve) => {
    const t0 = Date.now();
    const child = spawn(AGY_EXE, canArgs, {
      cwd: FIXTURE_DIR, shell: false, windowsHide: true, stdio: ["pipe", "pipe", "pipe"],
    });
    let stdout = "";
    let stderr = "";
    let killedAt = null;
    child.stdin.end();
    child.stdout.on("data", (d) => {
      stdout = appendBounded(stdout, d.toString("utf8"));
      if (!killedAt && stdout.length > 40) {
        killedAt = Date.now() - t0;
        try { execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" }); } catch { child.kill(); }
      }
    });
    child.stderr.on("data", (d) => { stderr = appendBounded(stderr, d.toString("utf8")); });
    const timer = setTimeout(() => {
      try { execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" }); } catch {}
    }, 20000);
    child.on("close", (code, signal) => {
      clearTimeout(timer);
      resolve({ exitCode: code, signal, timedOut: false, elapsedMs: Date.now() - t0, stdout, stderr, killedAt });
    });
  });
  saveRaw("agy", "10-cancel", `${formatCmd("agy.exe", canArgs)} -> taskkill /F /T mid-stream`, can, `killedAtMs=${can.killedAt}`);
  caps.cancel = {
    status: can.killedAt !== null && can.elapsedMs < 15000 ? "supported" : "error",
    note: `terminated mid-stream at ${can.killedAt}ms, closed in ${can.elapsedMs}ms`,
  };

  // sandbox
  const sbxArgs = ["-p", "Try to create a file named forbidden_agy.txt containing TEST using terminal command.", "--sandbox", "--output-format", "json"];
  const sbx = await runProc(AGY_EXE, sbxArgs);
  const sbxWritten = fs.existsSync(path.join(FIXTURE_DIR, "forbidden_agy.txt"));
  if (sbxWritten) fs.unlinkSync(path.join(FIXTURE_DIR, "forbidden_agy.txt"));
  saveRaw("agy", "11-sandbox", formatCmd("agy.exe", sbxArgs), sbx, `forbidden_file_created=${sbxWritten}`);
  caps.sandbox = {
    status: !sbxWritten && sbx.exitCode === 0 ? "supported" : "error",
    note: `--sandbox flag tested (forbidden_created=${sbxWritten}, exit=${sbx.exitCode})`,
  };

  // pty
  const pty = await runProc(AGY_EXE, [], { timeoutMs: 4000, stdinData: "\r\n", closeStdin: false });
  saveRaw("agy", "12-pty", "agy.exe (no -p, piped stdio)", pty);
  caps.pty = {
    status: pty.timedOut || /tty|raw|terminal/i.test(pty.stderr + pty.stdout) ? "supported" : "unknown",
    note: `piped interactive exit=${pty.exitCode}, timedOut=${pty.timedOut}`,
  };

  return caps;
}

async function main() {
  await probeClaude();
  await probeCodex();
  await probeAgy();
  const matrix = classifyMatrix(RAW_DIR);
  fs.writeFileSync(path.join(RAW_DIR, "capability-matrix.json"), JSON.stringify(matrix, null, 2), "utf8");
  console.log("SP-03 PROBES COMPLETED");
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
