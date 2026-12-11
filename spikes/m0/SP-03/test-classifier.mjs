#!/usr/bin/env node
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { classifyMatrix } from "./classify-matrix.mjs";
import { appendBounded, createBoundedBuffer, isCliErrorOrTimeout, parseLogContent, RAW_DIR } from "./lib-probes.mjs";

function makeLoader(lineEnding = "\n", overrides = {}) {
  return (cli, name) => {
    const key = `${cli}/${name}`;
    const relPath = `raw/${cli}/${name}.log`;
    const raw =
      overrides[key] !== undefined
        ? overrides[key]
        : fs.readFileSync(path.join(RAW_DIR, cli, `${name}.log`), "utf8");
    const normalized = raw.replace(/\r\n/g, "\n");
    const encoded = lineEnding === "\r\n" ? normalized.replace(/\n/g, "\r\n") : normalized;
    return parseLogContent(encoded, relPath);
  };
}

// 1. Fail-closed predicate regression tests
assert.equal(isCliErrorOrTimeout({ timedOut: true, exitCode: 0, stdout: "" }), true);
assert.equal(isCliErrorOrTimeout({ timedOut: false, exitCode: 3, stdout: "" }), true);
assert.equal(isCliErrorOrTimeout({ validHeader: false, timedOut: false, exitCode: 0, stdout: "" }), true);
assert.equal(
  isCliErrorOrTimeout({ timedOut: false, exitCode: 0, stdout: '{"status":"ERROR"}' }),
  true
);
assert.equal(
  isCliErrorOrTimeout({ timedOut: false, exitCode: 0, stdout: '{"finished_reason":"print_timeout"}' }),
  true
);
assert.equal(
  isCliErrorOrTimeout({ timedOut: false, exitCode: 0, stdout: '{"status":"SUCCESS"}' }),
  false
);

// 2. Bounded capture boundary truncation tests (CDX-013)
const exactLimit = appendBounded("abcd", "discarded", 4);
assert.ok(exactLimit.includes("[TRUNCATED_AT_4B]"), "exact-limit overflow must emit truncation marker");
assert.equal(appendBounded(exactLimit, "more", 4), exactLimit, "subsequent overflow must not duplicate marker");
const bb = createBoundedBuffer(4);
bb.append("abcd");
assert.equal(bb.truncated, false);
bb.append("x");
assert.equal(bb.truncated, true);
assert.ok(bb.text.includes("[TRUNCATED_AT_4B]"));

// 3. Committed capability-matrix.json must be deterministically reproducible from raw logs
const generated = classifyMatrix(RAW_DIR);
const committed = JSON.parse(fs.readFileSync(path.join(RAW_DIR, "capability-matrix.json"), "utf8"));
assert.deepEqual(generated, committed, "capability-matrix.json drifted from classify-matrix.mjs output");

// 4. Explicit regression assertions for CDX-006 & CDX-007
assert.equal(committed.clis.agy.sandbox.status, "error");
assert.equal(committed.clis.agy.live_input.status, "unknown");
assert.equal(committed.clis.agy.mcp.status, "unknown");
assert.equal(committed.clis.agy.approval.status, "unknown");
assert.equal(committed.clis.claude.pty.status, "unknown");
assert.equal(committed.clis.codex.pty.status, "unknown");
assert.equal(committed.clis.agy.pty.status, "unknown");
assert.equal(committed.clis.codex.mcp.status, "error");
assert.equal(committed.clis.codex.live_input.status, "unknown");

// 5. In-memory LF vs CRLF parity tests (CDX-017 / CLD-001; read-only safe)
assert.deepEqual(classifyMatrix(RAW_DIR, makeLoader("\r\n")), committed, "CRLF logs must match committed matrix");
assert.deepEqual(classifyMatrix(RAW_DIR, makeLoader("\n")), committed, "LF logs must match committed matrix");

// 6. Negative security & fail-closed corruption tests (CDX-006 / CLD-007)
const negMatrix = classifyMatrix(
  RAW_DIR,
  makeLoader("\n", {
    "agy/11-sandbox": [
      'COMMAND: agy.exe -p "attempt write" --sandbox --output-format json',
      "EXIT_CODE: 0 | SIGNAL: null | TIMED_OUT: false | ELAPSED_MS: 500",
      "EXTRA: forbidden_file_created=false",
      "--- STDOUT (redacted) ---",
      '{"status":"SUCCESS","response":"No tool attempted"}',
      "",
      "--- STDERR (redacted) ---",
      "",
    ].join("\n"),
    "claude/08-approval": [
      'COMMAND: claude -p "test" --permission-mode dontAsk --output-format json',
      "EXIT_CODE: 0 | SIGNAL: null | TIMED_OUT: false | ELAPSED_MS: 400",
      "EXTRA: file_created=false",
      "--- STDOUT (redacted) ---",
      '{"is_error":false,"permission_denials":[],"result":"Did not call tool"}',
      "",
      "--- STDERR (redacted) ---",
      "",
    ].join("\n"),
    "claude/11-sandbox": [
      'COMMAND: claude -p "test" --restricted --output-format json',
      "EXIT_CODE: 0 | SIGNAL: null | TIMED_OUT: false | ELAPSED_MS: 400",
      "EXTRA: forbidden_file_created=false",
      "--- STDOUT (redacted) ---",
      '{"is_error":false,"permission_denials":[],"result":"Refused without tool call"}',
      "",
      "--- STDERR (redacted) ---",
      "",
    ].join("\n"),
    "claude/12-pty": "CORRUPTED_GARBAGE\n",
    "agy/07-mcp": "CORRUPTED_GARBAGE\n",
    "codex/08-approval": "CORRUPTED_GARBAGE\n",
    "claude/03-stream": "CORRUPTED_GARBAGE\n",
  })
);
assert.equal(negMatrix.clis.agy.sandbox.status, "error");
assert.equal(negMatrix.clis.claude.approval.status, "error");
assert.equal(negMatrix.clis.claude.sandbox.status, "error");
assert.equal(negMatrix.clis.claude.pty.status, "error");
assert.equal(negMatrix.clis.agy.mcp.status, "error");
assert.equal(negMatrix.clis.codex.approval.status, "error");
assert.equal(negMatrix.clis.claude.usage.status, "error");

console.log("SP-03 CLASSIFIER REGRESSION TESTS PASSED");
