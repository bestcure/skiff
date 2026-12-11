#!/usr/bin/env node
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

export function sha256Text(text) {
  return crypto.createHash("sha256").update(String(text), "utf8").digest("hex");
}

export const SP03_DIR = path.dirname(fileURLToPath(import.meta.url));
export const FIXTURE_DIR = path.join(SP03_DIR, "tmp", "fixture");
export const RAW_DIR = path.join(SP03_DIR, "raw");
export const MAX_CAPTURE_BYTES = 2 * 1024 * 1024;

export function resolveAgyExe() {
  const localApp = process.env.LOCALAPPDATA || path.join(os.homedir(), "AppData", "Local");
  const candidate = path.join(localApp, "agy", "bin", "agy.exe");
  return fs.existsSync(candidate) ? candidate : "agy";
}

export function resolveCodexJs() {
  const appData = process.env.APPDATA || path.join(os.homedir(), "AppData", "Roaming");
  return path.join(appData, "npm", "node_modules", "@openai", "codex", "bin", "codex.js");
}

export function redact(text) {
  if (!text) return "";
  const user = os.userInfo().username;
  let out = String(text)
    .replace(/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g, "<REDACTED_EMAIL>")
    .replace(
      /(sk-[A-Za-z0-9_-]{12,}|Bearer\s+[A-Za-z0-9._-]{10,}|eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,})/g,
      "<REDACTED_SECRET>"
    )
    .replace(
      /("?(?:email|orgId|orgName|organizationId|storedLoginOrganizationUuid|accountId|userId|token|accessToken|refreshToken|apiKey)"?\s*:\s*)"[^"]+"/gi,
      '$1"<REDACTED>"'
    )
    // Redact Windows profile directories (both unescaped and JSON double-escaped)
    .replace(/([A-Za-z]:\\\\Users\\\\)[^\\"\s/]+/gi, "$1<REDACTED_USER>")
    .replace(/([A-Za-z]:\\Users\\)[^\\"\s/]+/gi, "$1<REDACTED_USER>");

  if (user && user.length >= 2) {
    const escaped = user.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    out = out.replace(new RegExp(escaped, "g"), "<REDACTED_USER>");
  }
  return out;
}

/**
 * CLD-021: Allowlist-based log sanitization for remote-shareable CLI logs.
 * Strips non-essential user environment metadata (personal MCP server lists, skills,
 * slash commands, plugins, agents, memory paths, local pipe/powershell paths) while
 * keeping verification-required telemetry intact.
 */
export function sanitizeShareableLogContent(rawContent) {
  const normalized = redact(String(rawContent ?? "")).replace(/\r\n/g, "\n");
  const lines = normalized.split("\n");
  const outLines = lines.map((line) => {
    const trimmed = line.trim();
    if (trimmed.startsWith("{") && trimmed.endsWith("}")) {
      try {
        const obj = JSON.parse(trimmed);
        if (obj && typeof obj === "object" && !Array.isArray(obj)) {
          if (obj.type === "system" && obj.subtype === "init") {
            return JSON.stringify({
              type: obj.type,
              subtype: obj.subtype,
              claude_code_version: obj.claude_code_version ?? null,
              model: obj.model ?? null,
              permissionMode: obj.permissionMode ?? null,
              apiKeySource: obj.apiKeySource ?? null,
              sandbox_enabled: Boolean(obj.sandbox_enabled),
              cwd: "<FIXTURE_CWD>",
              sanitized_by: "sp03-allowlist-v1",
            });
          }
          if (obj.event === "init" && obj.init && typeof obj.init === "object") {
            return JSON.stringify({
              event: obj.event,
              conversation_id: obj.conversation_id ?? null,
              init: {
                cwd: "<FIXTURE_CWD>",
                permission_mode: obj.init.permission_mode ?? null,
                sanitized_by: "sp03-allowlist-v1",
              },
            });
          }
        }
      } catch {
        // Leave non-JSON or partially streamed lines intact after redact()
      }
    }
    return line.replace(/server_name="([^"]+)"/g, (_m, srv) =>
      srv === "sp03" ? 'server_name="sp03"' : 'server_name="<REDACTED_USER_MCP>"'
    );
  });
  return outLines.join("\n");
}

export function appendBounded(current, chunk, maxBytes = MAX_CAPTURE_BYTES) {
  if (!chunk || chunk.length === 0) return current;
  const marker = maxBytes === MAX_CAPTURE_BYTES ? "\n[TRUNCATED_AT_2MB]\n" : `\n[TRUNCATED_AT_${maxBytes}B]\n`;
  if (current.includes("[TRUNCATED_AT_")) return current;
  const currentBytes = Buffer.byteLength(current, "utf8");
  if (currentBytes >= maxBytes) {
    return current + marker;
  }
  const remaining = maxBytes - currentBytes;
  const buf = Buffer.from(chunk, "utf8");
  if (buf.length <= remaining) {
    return current + chunk;
  }
  return current + buf.subarray(0, remaining).toString("utf8") + marker;
}

export function createBoundedBuffer(maxBytes = MAX_CAPTURE_BYTES) {
  let text = "";
  let truncated = false;
  return {
    append(chunk) {
      if (!chunk || chunk.length === 0) return;
      const next = appendBounded(text, chunk, maxBytes);
      if (next.includes("[TRUNCATED_AT_") && !text.includes("[TRUNCATED_AT_")) {
        truncated = true;
      }
      text = next;
    },
    get text() {
      return text;
    },
    get truncated() {
      return truncated;
    },
  };
}

export function parseLogContent(rawContent, relPath) {
  const content = String(rawContent).replace(/\r\n/g, "\n");
  const cmdMatch = content.match(/^COMMAND:\s*(.*)$/m);
  const command = cmdMatch ? cmdMatch[1] : "";
  const headerMatch = content.match(
    /EXIT_CODE:\s*(-?\d+)\s*\|\s*SIGNAL:\s*(\S+)\s*\|\s*TIMED_OUT:\s*(true|false)\s*\|\s*ELAPSED_MS:\s*(\d+)/
  );
  const exitCode = headerMatch ? Number(headerMatch[1]) : -1;
  const signal = headerMatch ? headerMatch[2] : "unknown";
  const timedOut = headerMatch ? headerMatch[3] === "true" : true;
  const elapsedMs = headerMatch ? Number(headerMatch[4]) : 0;

  const extraMatch = content.match(/^EXTRA:\s*(.*)$/m);
  const extra = extraMatch ? extraMatch[1] : "";

  const outMarker = "--- STDOUT (redacted) ---\n";
  const outSplit = content.split(outMarker);
  const hasStdoutSection = outSplit.length >= 2;
  const afterOut = outSplit[1] ?? "";
  const errSplit = afterOut.split("\n--- STDERR (redacted) ---\n");
  const stdout = errSplit[0] ?? "";
  const stderr = errSplit[1] ?? "";

  return {
    path: relPath,
    command,
    validHeader: Boolean(headerMatch) && hasStdoutSection,
    exitCode,
    signal,
    timedOut,
    elapsedMs,
    extra,
    stdout,
    stderr,
    full: content,
  };
}

export function parseStrictJsonObjects(stdout) {
  const trimmed = String(stdout ?? "").trim();
  if (!trimmed) return { ok: false, objects: [] };
  try {
    const whole = JSON.parse(trimmed);
    if (whole && typeof whole === "object" && !Array.isArray(whole)) {
      return { ok: true, objects: [whole] };
    }
    return { ok: false, objects: [] };
  } catch {}
  const out = [];
  for (const line of trimmed.split("\n")) {
    const t = line.trim();
    if (!t) continue;
    try {
      const obj = JSON.parse(t);
      if (!obj || typeof obj !== "object" || Array.isArray(obj)) {
        return { ok: false, objects: [] };
      }
      out.push(obj);
    } catch {
      return { ok: false, objects: [] };
    }
  }
  return { ok: out.length > 0, objects: out };
}

export function parseLogFile(rawDir, cli, name) {
  const fullPath = path.join(rawDir, cli, `${name}.log`);
  return parseLogContent(fs.readFileSync(fullPath, "utf8"), `raw/${cli}/${name}.log`);
}

export function isCliErrorOrTimeout(log) {
  if (log.validHeader === false) return true;
  if (log.timedOut) return true;
  if (log.exitCode !== 0) return true;
  if (/"status"\s*:\s*"ERROR"/i.test(log.stdout)) return true;
  if (/"finished_reason"\s*:\s*"print_timeout"/i.test(log.stdout)) return true;
  if (/"is_error"\s*:\s*true/i.test(log.stdout)) return true;
  if (/"subtype"\s*:\s*"error_[^"]*"/i.test(log.stdout)) return true;
  if (/"event"\s*:\s*"error"/i.test(log.stdout)) return true;
  return false;
}
