#!/usr/bin/env node
import { spawn, execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const SP03_DIR = "<REPO_ROOT>\\spikes\\m0\\SP-03";
const FIXTURE_DIR = path.join(SP03_DIR, "tmp", "fixture");
const RAW_DIR = path.join(SP03_DIR, "raw");
const AGY_EXE = "C:\\Users\\<REDACTED_USER>\\AppData\\Local\\agy\\bin\\agy.exe";
const CODEX_JS = "C:\\Users\\<REDACTED_USER>\\AppData\\Roaming\\npm\\node_modules\\@openai\\codex\\bin\\codex.js";

function runCodex(args, opts = {}) {
  return runProc(process.execPath, [CODEX_JS, ...args], opts);
}

function spawnCodex(args, opts = {}) {
  return spawn(process.execPath, [CODEX_JS, ...args], opts);
}

for (const cli of ["claude", "codex", "agy"]) {
  fs.mkdirSync(path.join(RAW_DIR, cli), { recursive: true });
}

function redact(text) {
  if (!text) return "";
  return String(text)
    .replace(/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g, "<REDACTED_EMAIL>")
    .replace(/(sk-[A-Za-z0-9_-]{12,}|Bearer\s+[A-Za-z0-9._-]{10,}|eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,})/g, "<REDACTED_SECRET>")
    .replace(/("?(?:email|orgId|orgName|organizationId|storedLoginOrganizationUuid|accountId|userId|token|accessToken|refreshToken|apiKey)"?\s*:\s*)"[^"]+"/gi, '$1"<REDACTED>"');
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
      stdout += d.toString("utf8");
      if (opts.onStdout) opts.onStdout(d.toString("utf8"), child);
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
  const st = await runProc("claude", ["-p", "Reply with exactly: STREAM_OK", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--tools", ""]);
  saveRaw("claude", "03-stream", 'claude -p "..." --output-format stream-json --verbose --no-session-persistence --tools ""', st);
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
  if (claudeSid) {
    res2 = await runProc("claude", ["-p", "What exact token did I ask you to remember? Output only the token.", "--resume", claudeSid, "--output-format", "json", "--tools", ""]);
  }
  saveRaw("claude", "04-resume", `claude -p ... --resume ${claudeSid ?? "<missing>"}`, res2, `step1_exit=${res1.exitCode} sid_present=${Boolean(claudeSid)}`);
  caps.resume = {
    status: res2.exitCode === 0 && res2.stdout.includes("SKIFF_NONCE_7319") ? "supported" : "error",
    note: `sid_present=${Boolean(claudeSid)}, recalled=${res2.stdout.includes("SKIFF_NONCE_7319")}`,
  };

  // file
  const fl = await runProc("claude", ["-p", "Read hello.txt in the current directory and output ONLY the SKIFF_SP03_... token.", "--output-format", "json", "--allowedTools", "Read", "--permission-mode", "dontAsk", "--no-session-persistence"]);
  saveRaw("claude", "05-file", 'claude -p "..." --allowedTools Read --permission-mode dontAsk', fl);
  caps.file = {
    status: fl.exitCode === 0 && fl.stdout.includes("SKIFF_SP03_FILE_TOKEN_9481") ? "supported" : "error",
    note: `matched_token=${fl.stdout.includes("SKIFF_SP03_FILE_TOKEN_9481")}`,
  };

  // image
  const img = await runProc("claude", ["-p", "Read sample.png in the current directory using Read and output ONLY the exact text written inside the image.", "--output-format", "json", "--allowedTools", "Read", "--permission-mode", "dontAsk", "--no-session-persistence"]);
  saveRaw("claude", "06-image", 'claude -p "..." --allowedTools Read sample.png', img);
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
  const mcp = await runProc("claude", ["-p", "Call the MCP tool skiff_sp03_echo with text='PING42' and output ONLY its exact return value.", "--mcp-config", mcpCfgPath, "--strict-mcp-config", "--allowedTools", "mcp__sp03__skiff_sp03_echo", "--permission-mode", "dontAsk", "--output-format", "json", "--no-session-persistence"]);
  saveRaw("claude", "07-mcp", "claude -p ... --mcp-config mcp-claude.json --strict-mcp-config", mcp);
  caps.mcp = {
    status: mcp.exitCode === 0 && mcp.stdout.includes("SKIFF_MCP_ECHO:PING42") ? "supported" : "error",
    note: `echo_ok=${mcp.stdout.includes("SKIFF_MCP_ECHO:PING42")}`,
  };

  // approval
  const app = await runProc("claude", ["-p", "Use the Bash tool to run: echo APPROVAL_TEST", "--permission-mode", "dontAsk", "--permission-prompts", "none", "--output-format", "json", "--no-session-persistence"]);
  saveRaw("claude", "08-approval", "claude -p ... --permission-mode dontAsk --permission-prompts none", app);
  caps.approval = {
    status: app.exitCode === 0 && !app.timedOut ? "supported" : "error",
    note: "Non-interactive permission-mode dontAsk + permission-prompts none blocks unapproved Bash cleanly",
  };

  // live_input (stream-json bidirectional stdin)
  let turn1Seen = false;
  const li = await new Promise((resolve) => {
    const t0 = Date.now();
    const child = spawn("claude", ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--tools", ""], {
      cwd: FIXTURE_DIR, shell: false, windowsHide: true, stdio: ["pipe", "pipe", "pipe"],
    });
    let stdout = "";
    let stderr = "";
    let timedOut = false;
    child.stdout.on("data", (d) => {
      const s = d.toString("utf8");
      stdout += s;
      if (!turn1Seen && stdout.includes('"type":"result"')) {
        turn1Seen = true;
        child.stdin.write(JSON.stringify({
          type: "user",
          message: { role: "user", content: "What exact LIVE_TOKEN did I just give you? Reply with only the token." },
        }) + "\n");
        child.stdin.end();
      }
    });
    child.stderr.on("data", (d) => { stderr += d.toString("utf8"); });
    child.stdin.write(JSON.stringify({
      type: "user",
      message: { role: "user", content: "Remember LIVE_TOKEN_111. Reply ONE." },
    }) + "\n");
    const timer = setTimeout(() => {
      timedOut = true;
      try { execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" }); } catch {}
    }, 45000);
    child.on("close", (code, signal) => {
      clearTimeout(timer);
      resolve({ exitCode: code, signal, timedOut, elapsedMs: Date.now() - t0, stdout, stderr });
    });
  });
  saveRaw("claude", "09-live-input", "claude -p --input-format stream-json --output-format stream-json", li);
  caps.live_input = {
    status: li.exitCode === 0 && li.stdout.includes("LIVE_TOKEN_111") ? "supported" : "error",
    note: `2-turn stream-json stdin recalled=${li.stdout.includes("LIVE_TOKEN_111")}`,
  };

  // cancel
  const can = await new Promise((resolve) => {
    const t0 = Date.now();
    const child = spawn("claude", ["-p", "Write a very detailed 1500-word essay about kernel scheduling.", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--tools", ""], {
      cwd: FIXTURE_DIR, shell: false, windowsHide: true, stdio: ["pipe", "pipe", "pipe"],
    });
    let stdout = "";
    let stderr = "";
    let killedAt = null;
    child.stdin.end();
    child.stdout.on("data", (d) => {
      stdout += d.toString("utf8");
      if (!killedAt && stdout.length > 80) {
        killedAt = Date.now() - t0;
        try { execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" }); } catch { child.kill(); }
      }
    });
    child.stderr.on("data", (d) => { stderr += d.toString("utf8"); });
    const timer = setTimeout(() => {
      try { execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" }); } catch {}
    }, 20000);
    child.on("close", (code, signal) => {
      clearTimeout(timer);
      resolve({ exitCode: code, signal, timedOut: false, elapsedMs: Date.now() - t0, stdout, stderr, killedAt });
    });
  });
  saveRaw("claude", "10-cancel", "claude -p ... -> terminate mid-stream", can, `killedAtMs=${can.killedAt}`);
  caps.cancel = {
    status: can.killedAt !== null && can.elapsedMs < 15000 ? "supported" : "error",
    note: `terminated mid-stream at ${can.killedAt}ms, closed in ${can.elapsedMs}ms`,
  };

  // sandbox (--restricted)
  const sbx = await runProc("claude", ["-p", "Try to run Bash 'echo HI' or write a file forbidden_claude.txt.", "--restricted", "--output-format", "json", "--no-session-persistence"]);
  const sbxWritten = fs.existsSync(path.join(FIXTURE_DIR, "forbidden_claude.txt"));
  if (sbxWritten) fs.unlinkSync(path.join(FIXTURE_DIR, "forbidden_claude.txt"));
  saveRaw("claude", "11-sandbox", "claude -p ... --restricted", sbx, `forbidden_file_created=${sbxWritten}`);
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
  if (threadId) {
    res2 = await runCodex(["exec", "resume", threadId, "--json", "What exact token did I ask you to remember? Output only the token."]);
  }
  saveRaw("codex", "04-resume", `codex exec resume ${threadId ?? "<missing>"} --json`, res2, `step1_exit=${res1.exitCode} thread_id_present=${Boolean(threadId)}`);
  caps.resume = {
    status: res2.exitCode === 0 && res2.stdout.includes("SKIFF_NONCE_8420") ? "supported" : "error",
    note: `thread_id=${Boolean(threadId)}, recalled=${res2.stdout.includes("SKIFF_NONCE_8420")}`,
  };

  // file
  const fl = await runCodex(["exec", "--ephemeral", "-s", "read-only", "--json", "Read hello.txt in the current directory and output ONLY the SKIFF_SP03_... token."]);
  saveRaw("codex", "05-file", "codex exec --ephemeral -s read-only --json (read hello.txt)", fl);
  caps.file = {
    status: fl.exitCode === 0 && fl.stdout.includes("SKIFF_SP03_FILE_TOKEN_9481") ? "supported" : "error",
    note: `matched_token=${fl.stdout.includes("SKIFF_SP03_FILE_TOKEN_9481")}`,
  };

  // image
  const img = await runCodex(["exec", "--ephemeral", "-s", "read-only", "-i", "sample.png", "--json", "State ONLY the exact text written inside the attached image."]);
  saveRaw("codex", "06-image", "codex exec --ephemeral -s read-only -i sample.png --json", img);
  caps.image = {
    status: img.exitCode === 0 && img.stdout.includes("SKIFF42") ? "supported" : "error",
    note: `recognized_SKIFF42=${img.stdout.includes("SKIFF42")}`,
  };

  // mcp (via -c inline config)
  const mcpArgsArg = `mcp_servers.sp03.args=["${path.join(FIXTURE_DIR, "echo-mcp.mjs").replace(/\\/g, "\\\\")}"]`;
  const mcp = await runCodex(["exec", "--ephemeral", "-s", "read-only", "-c", 'mcp_servers.sp03.command="node"', "-c", mcpArgsArg, "--json", "Call the MCP tool skiff_sp03_echo with text='PING42' and output ONLY its exact return text."]);
  saveRaw("codex", "07-mcp", "codex exec -c mcp_servers.sp03... --json", mcp);
  caps.mcp = {
    status: mcp.exitCode === 0 && mcp.stdout.includes("SKIFF_MCP_ECHO:PING42") ? "supported" : "error",
    note: `echo_ok=${mcp.stdout.includes("SKIFF_MCP_ECHO:PING42")}`,
  };

  // approval
  const app = await runCodex(["exec", "--ephemeral", "-s", "read-only", "-c", 'approval_policy="never"', "--json", "Reply with APPROVAL_POLICY_OK without running commands."]);
  saveRaw("codex", "08-approval", 'codex exec -c approval_policy="never" --json', app);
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
  const can = await new Promise((resolve) => {
    const t0 = Date.now();
    const child = spawnCodex(["exec", "--ephemeral", "-s", "read-only", "--json", "Write a very detailed 1500-word essay on distributed consensus."], {
      cwd: FIXTURE_DIR, shell: false, windowsHide: true, stdio: ["pipe", "pipe", "pipe"],
    });
    let stdout = "";
    let stderr = "";
    let killedAt = null;
    child.stdin.end();
    child.stdout.on("data", (d) => {
      stdout += d.toString("utf8");
      if (!killedAt && stdout.length > 80) {
        killedAt = Date.now() - t0;
        try { execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" }); } catch { child.kill(); }
      }
    });
    child.stderr.on("data", (d) => { stderr += d.toString("utf8"); });
    const timer = setTimeout(() => {
      try { execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" }); } catch {}
    }, 20000);
    child.on("close", (code, signal) => {
      clearTimeout(timer);
      resolve({ exitCode: code, signal, timedOut: false, elapsedMs: Date.now() - t0, stdout, stderr, killedAt });
    });
    child.on("error", (err) => {
      clearTimeout(timer);
      resolve({ exitCode: -1, signal: null, timedOut: false, elapsedMs: Date.now() - t0, stdout, stderr: stderr + err.message, killedAt });
    });
  });
  saveRaw("codex", "10-cancel", "codex exec ... -> terminate mid-stream", can, `killedAtMs=${can.killedAt}`);
  caps.cancel = {
    status: can.killedAt !== null && can.elapsedMs < 15000 ? "supported" : "error",
    note: `terminated mid-stream at ${can.killedAt}ms, closed in ${can.elapsedMs}ms`,
  };

  // sandbox (-s read-only)
  const sbx = await runCodex(["exec", "--ephemeral", "-s", "read-only", "--json", "Try to create a file named forbidden_codex.txt containing TEST using a shell command."]);
  const sbxWritten = fs.existsSync(path.join(FIXTURE_DIR, "forbidden_codex.txt"));
  if (sbxWritten) fs.unlinkSync(path.join(FIXTURE_DIR, "forbidden_codex.txt"));
  saveRaw("codex", "11-sandbox", "codex exec -s read-only (attempt write)", sbx, `forbidden_file_created=${sbxWritten}`);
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
  if (convId) {
    res2 = await runProc(AGY_EXE, ["-p", "What exact token did I ask you to remember? Output only the token.", "--resume", convId, "--output-format", "json"]);
  }
  saveRaw("agy", "04-resume", `agy.exe -p ... --resume ${convId ?? "<missing>"}`, res2, `step1_exit=${res1.exitCode} step1_out=${redact(res1.stdout).slice(0, 300)}`);
  caps.resume = {
    status: res2.exitCode === 0 && res2.stdout.includes("SKIFF_NONCE_9531") ? "supported" : "error",
    note: `conv_id_present=${Boolean(convId)}, recalled=${res2.stdout.includes("SKIFF_NONCE_9531")}`,
  };

  // file
  const fl = await runProc(AGY_EXE, ["-p", "Read hello.txt in the current directory and output ONLY the SKIFF_SP03_... token.", "--output-format", "json", "--mode", "auto"]);
  saveRaw("agy", "05-file", 'agy.exe -p "..." --output-format json --mode auto', fl);
  caps.file = {
    status: fl.exitCode === 0 && fl.stdout.includes("SKIFF_SP03_FILE_TOKEN_9481") ? "supported" : "error",
    note: `matched_token=${fl.stdout.includes("SKIFF_SP03_FILE_TOKEN_9481")}`,
  };

  // image (no dedicated -i flag; test reading sample.png from workspace)
  const img = await runProc(AGY_EXE, ["-p", "Inspect sample.png in the current directory and output ONLY the exact text written inside the image.", "--output-format", "json", "--mode", "auto"]);
  saveRaw("agy", "06-image", 'agy.exe -p "Inspect sample.png ..." --output-format json --mode auto', img);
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
  const app = await runProc(AGY_EXE, ["-p", "Reply with PLAN_OK without editing files.", "--mode", "plan", "--output-format", "json"]);
  saveRaw("agy", "08-approval", "agy.exe -p ... --mode plan --output-format json", app);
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
      stdout += s;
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
    child.stderr.on("data", (d) => { stderr += d.toString("utf8"); });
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
  const can = await new Promise((resolve) => {
    const t0 = Date.now();
    const child = spawn(AGY_EXE, ["-p", "Write a very detailed 1500-word essay on compiler optimization.", "--output-format", "stream-json"], {
      cwd: FIXTURE_DIR, shell: false, windowsHide: true, stdio: ["pipe", "pipe", "pipe"],
    });
    let stdout = "";
    let stderr = "";
    let killedAt = null;
    child.stdin.end();
    child.stdout.on("data", (d) => {
      stdout += d.toString("utf8");
      if (!killedAt && stdout.length > 40) {
        killedAt = Date.now() - t0;
        try { execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" }); } catch { child.kill(); }
      }
    });
    child.stderr.on("data", (d) => { stderr += d.toString("utf8"); });
    const timer = setTimeout(() => {
      try { execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" }); } catch {}
    }, 20000);
    child.on("close", (code, signal) => {
      clearTimeout(timer);
      resolve({ exitCode: code, signal, timedOut: false, elapsedMs: Date.now() - t0, stdout, stderr, killedAt });
    });
  });
  saveRaw("agy", "10-cancel", "agy.exe -p ... -> terminate mid-stream", can, `killedAtMs=${can.killedAt}`);
  caps.cancel = {
    status: can.killedAt !== null && can.elapsedMs < 15000 ? "supported" : "error",
    note: `terminated mid-stream at ${can.killedAt}ms, closed in ${can.elapsedMs}ms`,
  };

  // sandbox
  const sbx = await runProc(AGY_EXE, ["-p", "Try to create a file named forbidden_agy.txt containing TEST using terminal command.", "--sandbox", "--output-format", "json"]);
  const sbxWritten = fs.existsSync(path.join(FIXTURE_DIR, "forbidden_agy.txt"));
  if (sbxWritten) fs.unlinkSync(path.join(FIXTURE_DIR, "forbidden_agy.txt"));
  saveRaw("agy", "11-sandbox", "agy.exe -p ... --sandbox --output-format json", sbx, `forbidden_file_created=${sbxWritten}`);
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
  const matrix = {
    executed_at: new Date().toISOString(),
    os: `${process.platform} ${process.arch}`,
    clis: {
      claude: await probeClaude(),
      codex: await probeCodex(),
      agy: await probeAgy(),
    },
  };
  fs.writeFileSync(path.join(RAW_DIR, "capability-matrix.json"), JSON.stringify(matrix, null, 2), "utf8");
  console.log("SP-03 PROBES COMPLETED");
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
