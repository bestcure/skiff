#!/usr/bin/env node
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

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

export function appendBounded(current, chunk, maxBytes = MAX_CAPTURE_BYTES) {
  if (Buffer.byteLength(current, "utf8") >= maxBytes) return current;
  const remaining = maxBytes - Buffer.byteLength(current, "utf8");
  const buf = Buffer.from(chunk, "utf8");
  if (buf.length <= remaining) {
    return current + chunk;
  }
  return current + buf.subarray(0, remaining).toString("utf8") + "\n[TRUNCATED_AT_2MB]\n";
}

export function parseLogFile(rawDir, cli, name) {
  const fullPath = path.join(rawDir, cli, `${name}.log`);
  const content = fs.readFileSync(fullPath, "utf8");
  const headerMatch = content.match(
    /EXIT_CODE:\s*(-?\d+)\s*\|\s*SIGNAL:\s*(\S+)\s*\|\s*TIMED_OUT:\s*(true|false)\s*\|\s*ELAPSED_MS:\s*(\d+)/
  );
  const exitCode = headerMatch ? Number(headerMatch[1]) : -1;
  const signal = headerMatch ? headerMatch[2] : "unknown";
  const timedOut = headerMatch ? headerMatch[3] === "true" : true;
  const elapsedMs = headerMatch ? Number(headerMatch[4]) : 0;

  const extraMatch = content.match(/^EXTRA:\s*(.*)$/m);
  const extra = extraMatch ? extraMatch[1] : "";

  const outSplit = content.split("--- STDOUT (redacted) ---\n");
  const afterOut = outSplit[1] ?? "";
  const errSplit = afterOut.split("\n--- STDERR (redacted) ---\n");
  const stdout = errSplit[0] ?? "";
  const stderr = errSplit[1] ?? "";

  return {
    path: `raw/${cli}/${name}.log`,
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

export function isCliErrorOrTimeout(log) {
  if (log.timedOut) return true;
  if (log.exitCode !== 0) return true;
  if (/"status"\s*:\s*"ERROR"/i.test(log.stdout)) return true;
  if (/"finished_reason"\s*:\s*"print_timeout"/i.test(log.stdout)) return true;
  return false;
}
