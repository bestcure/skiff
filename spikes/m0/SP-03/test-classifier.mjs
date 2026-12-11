#!/usr/bin/env node
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { classifyMatrix } from "./classify-matrix.mjs";
import { isCliErrorOrTimeout, RAW_DIR } from "./lib-probes.mjs";

// 1. Fail-closed predicate regression tests
assert.equal(isCliErrorOrTimeout({ timedOut: true, exitCode: 0, stdout: "" }), true);
assert.equal(isCliErrorOrTimeout({ timedOut: false, exitCode: 3, stdout: "" }), true);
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

// 2. Committed capability-matrix.json must be deterministically reproducible from raw logs
const generated = classifyMatrix(RAW_DIR);
const committed = JSON.parse(fs.readFileSync(path.join(RAW_DIR, "capability-matrix.json"), "utf8"));
assert.deepEqual(generated, committed, "capability-matrix.json drifted from classify-matrix.mjs output");

// 3. Explicit regression assertions for CDX-006 & CDX-007
assert.equal(committed.clis.agy.sandbox.status, "error");
assert.equal(committed.clis.agy.live_input.status, "unknown");
assert.equal(committed.clis.agy.mcp.status, "unknown");
assert.equal(committed.clis.agy.approval.status, "unknown");
assert.equal(committed.clis.claude.pty.status, "unknown");
assert.equal(committed.clis.codex.pty.status, "unknown");
assert.equal(committed.clis.agy.pty.status, "unknown");
assert.equal(committed.clis.codex.mcp.status, "error");
assert.equal(committed.clis.codex.live_input.status, "unknown");

console.log("SP-03 CLASSIFIER REGRESSION TESTS PASSED");
