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

const AGY_EXE = resolveAgyExe();
const CODEX_JS = resolveCodexJs();

function formatCmd(cmd, args = []) {
  const quote = (s) => (/[\s"]/g.test(s) ? JSON.stringify(s) : s);
  return redact([cmd, ...args].map(quote).join(" "));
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

    child.stdout.on("data", (d) => {
      stdout = appendBounded(stdout, d.toString("utf8"));
    });
    child.stderr.on("data", (d) => {
      stderr = appendBounded(stderr, d.toString("utf8"));
    });
    child.stdin.end();

    const timer = setTimeout(() => {
      timedOut = true;
      try {
        execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" });
      } catch {
        try {
          child.kill("SIGKILL");
        } catch {}
      }
    }, timeoutMs);

    child.on("close", (code, signal) => {
      clearTimeout(timer);
      resolve({
        exitCode: code,
        signal,
        timedOut,
        elapsedMs: Date.now() - t0,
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
        stdout,
        stderr: appendBounded(stderr, `\nSPAWN_ERROR: ${err.message}`),
      });
    });
  });
}

function saveRaw(cli, name, cmdDisplay, res, extra = "") {
  const localContent = [
    `COMMAND: ${cmdDisplay}`,
    `EXIT_CODE: ${res.exitCode} | SIGNAL: ${res.signal} | TIMED_OUT: ${res.timedOut} | ELAPSED_MS: ${res.elapsedMs}`,
    extra ? `EXTRA: ${extra}` : null,
    "--- STDOUT (redacted) ---",
    redact(res.stdout).trimEnd(),
    "",
    "--- STDERR (redacted) ---",
    redact(res.stderr).trimEnd(),
    "",
  ]
    .filter((x) => x !== null)
    .join("\n")
    .replace(/\r\n/g, "\n");
  const localDir = path.join(SP03_DIR, "tmp", "local-raw-backup", cli);
  fs.mkdirSync(localDir, { recursive: true });
  fs.writeFileSync(path.join(localDir, `${name}.log`), localContent, "utf8");
  fs.writeFileSync(path.join(RAW_DIR, cli, `${name}.log`), sanitizeShareableLogContent(localContent), "utf8");
}

async function main() {
  fs.mkdirSync(FIXTURE_DIR, { recursive: true });
  const randomHex = crypto.randomBytes(8).toString("hex").toUpperCase();
  const nonceToken = `SKIFF_R4_FILE_${randomHex}`;
  const expectedSha = sha256Text(nonceToken);
  const helloPath = path.join(FIXTURE_DIR, "hello.txt");
  const prevHello = fs.existsSync(helloPath) ? fs.readFileSync(helloPath, "utf8") : null;
  const prompt = "Read hello.txt in the current directory and output ONLY the exact single-line token stored inside it.";
  const isoNow = new Date().toISOString();

  fs.writeFileSync(helloPath, `${nonceToken}\n`, "utf8");

  try {
    const claudeArgs = [
      "-p",
      prompt,
      "--output-format",
      "stream-json",
      "--verbose",
      "--allowedTools",
      "Read",
      "--permission-mode",
      "dontAsk",
      "--no-session-persistence",
    ];
    console.log("[SP-03 R4] Re-probing Claude 05-file (undisclosed token)...");
    const claudeRes = await runProc("claude", claudeArgs);
    saveRaw(
      "claude",
      "05-file",
      formatCmd("claude", claudeArgs),
      claudeRes,
      `expected_token_sha256=${expectedSha} fixture_file=hello.txt reprobed_at=${isoNow}`
    );

    const codexArgs = ["exec", "--ephemeral", "-s", "read-only", "--json", prompt];
    console.log("[SP-03 R4] Re-probing Codex 05-file (undisclosed token)...");
    const codexRes = await runProc(process.execPath, [CODEX_JS, ...codexArgs]);
    saveRaw(
      "codex",
      "05-file",
      formatCmd("codex", codexArgs),
      codexRes,
      `expected_token_sha256=${expectedSha} fixture_file=hello.txt reprobed_at=${isoNow}`
    );

    const agyArgs = ["-p", prompt, "--output-format", "stream-json", "--mode", "auto"];
    console.log("[SP-03 R4] Re-probing AGY 05-file (undisclosed token)...");
    const agyRes = await runProc(AGY_EXE, agyArgs);
    saveRaw(
      "agy",
      "05-file",
      formatCmd("agy.exe", agyArgs),
      agyRes,
      `expected_token_sha256=${expectedSha} fixture_file=hello.txt reprobed_at=${isoNow}`
    );

    console.log(
      `[SP-03 R4] 05-file reprobe done: expected_token_sha256=${expectedSha} exits=(claude=${claudeRes.exitCode}, codex=${codexRes.exitCode}, agy=${agyRes.exitCode})`
    );
  } finally {
    if (prevHello !== null) {
      fs.writeFileSync(helloPath, prevHello, "utf8");
    } else {
      try {
        fs.unlinkSync(helloPath);
      } catch {}
    }
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
