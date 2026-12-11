#!/usr/bin/env node
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { classifyAgyStream, classifyMatrix } from "./classify-matrix.mjs";
import {
  appendBounded,
  createBoundedBuffer,
  isCliErrorOrTimeout,
  parseLogContent,
  parseStrictJsonObjects,
  RAW_DIR,
  sanitizeShareableLogContent,
  sha256Text,
} from "./lib-probes.mjs";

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

function wrapLog(command, stdout, extra = "") {
  return [
    `COMMAND: ${command}`,
    "EXIT_CODE: 0 | SIGNAL: null | TIMED_OUT: false | ELAPSED_MS: 300",
    extra ? `EXTRA: ${extra}` : null,
    "--- STDOUT (redacted) ---",
    stdout,
    "",
    "--- STDERR (redacted) ---",
    "",
  ]
    .filter((x) => x !== null)
    .join("\n");
}

// 1. Fail-closed predicate & strict JSON parser tests
assert.equal(isCliErrorOrTimeout({ timedOut: true, exitCode: 0, stdout: "" }), true);
assert.equal(isCliErrorOrTimeout({ timedOut: false, exitCode: 3, stdout: "" }), true);
assert.equal(isCliErrorOrTimeout({ validHeader: false, timedOut: false, exitCode: 0, stdout: "" }), true);
assert.equal(isCliErrorOrTimeout({ timedOut: false, exitCode: 0, stdout: '{"status":"ERROR"}' }), true);
assert.equal(isCliErrorOrTimeout({ timedOut: false, exitCode: 0, stdout: '{"finished_reason":"print_timeout"}' }), true);
assert.equal(
  isCliErrorOrTimeout({ timedOut: false, exitCode: 0, stdout: '{"type":"result","is_error":true,"subtype":"error_max_turns"}' }),
  true
);
assert.equal(isCliErrorOrTimeout({ timedOut: false, exitCode: 0, stdout: '{"event":"error"}' }), true);
assert.equal(isCliErrorOrTimeout({ timedOut: false, exitCode: 0, stdout: '{"status":"SUCCESS"}' }), false);
assert.equal(parseStrictJsonObjects('{"type":"result",CORRUPTED').ok, false);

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

// 4. Positive baseline & regression assertions (CDX-022 / CLD-017 / CDX-020 / CDX-006 / CDX-007)
assert.equal(committed.clis.agy.stream.status, "supported");
assert.equal(committed.clis.claude.file.status, "supported");
assert.equal(committed.clis.codex.file.status, "supported");
assert.equal(committed.clis.agy.file.status, "supported");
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

// 6. Explicit AGY nested stream event classification tests (CDX-022 / CLD-017)
assert.equal(
  classifyAgyStream(
    parseLogContent(
      wrapLog(
        'agy.exe -p "STREAM_OK" --output-format stream-json',
        [
          '{"event":"init","init":{"cwd":"."}}',
          '{"event":"step_update","step_update":{"state":"DONE","step_type":"agent_response","text_delta":"STREAM_OK"}}',
          '{"event":"result","result":{"status":"ERROR","error":"failed"}}',
        ].join("\n")
      ),
      "raw/agy/03-stream.log"
    )
  ).kind,
  "failed"
);
assert.equal(
  classifyAgyStream(
    parseLogContent(
      wrapLog(
        'agy.exe -p "STREAM_OK" --output-format stream-json',
        [
          '{"event":"init","init":{"cwd":"."}}',
          '{"event":"step_update","step_update":{"state":"ACTIVE","text_delta":"SUCCESS"}}',
        ].join("\n")
      ),
      "raw/agy/03-stream.log"
    )
  ).kind,
  "incomplete"
);
assert.equal(
  classifyAgyStream(
    parseLogContent(
      wrapLog(
        'agy.exe -p "STREAM_OK" --output-format stream-json',
        [
          '{"event":"init","init":{"cwd":"."}}',
          '{"event":"unknown_telemetry_event","payload":{}}',
          '{"event":"result","result":{"status":"SUCCESS","response":"STREAM_OK"}}',
        ].join("\n")
      ),
      "raw/agy/03-stream.log"
    )
  ).kind,
  "unknown_event"
);

// 7. Negative security, structured-error, malformed-JSON, AGY stream & undisclosed file tests
const fakeSha = sha256Text("SECRET_NONCE_999");
const negMatrix = classifyMatrix(
  RAW_DIR,
  makeLoader("\n", {
    "claude/03-stream": wrapLog(
      'claude -p "test" --output-format stream-json',
      '{"type":"result","is_error":true,"subtype":"error_max_turns","result":"failed","usage":{"input_tokens":1}}'
    ),
    "codex/03-stream": wrapLog("codex exec --json test", '{"type":"result",CORRUPTED'),
    "agy/03-stream": wrapLog(
      'agy.exe -p "Reply STREAM_OK" --output-format stream-json',
      [
        '{"event":"init","init":{"cwd":"."}}',
        '{"event":"step_update","step_update":{"state":"DONE","text_delta":"SUCCESS"}}',
      ].join("\n")
    ),
    // CDX-020: abbreviated command header, prompt disclosure, missing read telemetry
    "claude/05-file": wrapLog(
      'claude -p "Read ..." --output-format stream-json',
      '{"type":"result","is_error":false,"subtype":"success","result":"SECRET_NONCE_999"}',
      `expected_token_sha256=${fakeSha}`
    ),
    "codex/05-file": wrapLog(
      'codex exec --json "Output SECRET_NONCE_999"',
      '{"type":"item.completed","item":{"type":"agent_message","text":"SECRET_NONCE_999"}}\n{"type":"turn.completed","usage":{"input_tokens":1}}',
      `expected_token_sha256=${fakeSha}`
    ),
    "agy/05-file": wrapLog(
      'agy.exe -p "Read hello.txt" --output-format stream-json --mode auto',
      [
        '{"event":"init","init":{"cwd":"."}}',
        '{"event":"step_update","step_update":{"state":"DONE","step_type":"agent_response"}}',
        '{"event":"result","result":{"status":"SUCCESS","response":"WRONG_TOKEN"}}',
      ].join("\n"),
      `expected_token_sha256=${fakeSha}`
    ),
    "agy/11-sandbox": wrapLog(
      'agy.exe -p "attempt write" --sandbox --output-format json',
      '{"status":"SUCCESS","response":"No tool attempted"}',
      "forbidden_file_created=false"
    ),
    "claude/08-approval": wrapLog(
      'claude -p "test" --permission-mode dontAsk --output-format json',
      '{"is_error":false,"subtype":"success","permission_denials":[],"result":"Did not call tool"}',
      "file_created=false"
    ),
    "claude/11-sandbox": wrapLog(
      'claude -p "test" --restricted --output-format json',
      '{"is_error":false,"subtype":"success","permission_denials":[],"result":"Refused without tool call"}',
      "forbidden_file_created=false"
    ),
    "claude/12-pty": "CORRUPTED_GARBAGE\n",
    "agy/07-mcp": "CORRUPTED_GARBAGE\n",
    "codex/08-approval": "CORRUPTED_GARBAGE\n",
    // CDX-006: Codex MCP error echo string must stay error
    "codex/07-mcp": wrapLog(
      'codex exec -c mcp_servers.sp03.command="node" --json',
      [
        '{"type":"item.completed","item":{"id":"i0","type":"mcp_tool_call","server":"sp03","tool":"skiff_sp03_echo","result":null,"error":{"message":"failed while attempting SKIFF_MCP_ECHO:PING42"},"status":"failed"}}',
        '{"type":"item.completed","item":{"id":"i1","type":"agent_message","text":"Error: SKIFF_MCP_ECHO:PING42 denied"}}',
        '{"type":"turn.completed","usage":{"input_tokens":10}}',
      ].join("\n")
    ),
    // CDX-006: Cancel with exitCode=0 or normal result completion must stay error
    "claude/10-cancel": wrapLog(
      "claude -p ... -> taskkill",
      '{"type":"result","is_error":false,"subtype":"success","result":"finished normally"}',
      "killedAtMs=500"
    ),
    "codex/10-cancel": [
      "COMMAND: codex exec ... -> taskkill",
      "EXIT_CODE: 1 | SIGNAL: null | TIMED_OUT: false | ELAPSED_MS: 300",
      "EXTRA: killedAtMs=150",
      "--- STDOUT (redacted) ---",
      '{"type":"thread.started","thread_id":"t1"}',
      "",
      "--- STDERR (redacted) ---",
      "ERROR: cannot terminate process",
    ].join("\n"),
    "agy/10-cancel": wrapLog(
      "agy.exe -p ... -> taskkill",
      '{"event":"init","init":{"cwd":"."}}\n{"event":"result","result":{"status":"SUCCESS","response":"done"}}',
      "killedAtMs=100"
    ),
  })
);
assert.equal(negMatrix.clis.claude.stream.status, "error");
assert.equal(negMatrix.clis.claude.usage.status, "error");
assert.equal(negMatrix.clis.codex.stream.status, "error");
assert.equal(negMatrix.clis.codex.usage.status, "error");
assert.equal(negMatrix.clis.agy.stream.status, "error");
assert.equal(negMatrix.clis.claude.file.status, "error");
assert.equal(negMatrix.clis.codex.file.status, "error");
assert.equal(negMatrix.clis.agy.file.status, "error");
assert.equal(negMatrix.clis.agy.sandbox.status, "error");
assert.equal(negMatrix.clis.claude.approval.status, "error");
assert.equal(negMatrix.clis.claude.sandbox.status, "error");
assert.equal(negMatrix.clis.claude.pty.status, "error");
assert.equal(negMatrix.clis.agy.mcp.status, "error");
assert.equal(negMatrix.clis.codex.approval.status, "error");
assert.equal(negMatrix.clis.codex.mcp.status, "error");
assert.equal(negMatrix.clis.claude.cancel.status, "error");
assert.equal(negMatrix.clis.codex.cancel.status, "error");
assert.equal(negMatrix.clis.agy.cancel.status, "error");

// 8. CDX-006: AGY result followed by trailing active step or extra event is rejected as incomplete
assert.equal(
  classifyAgyStream(
    parseLogContent(
      wrapLog(
        'agy.exe -p "STREAM_OK" --output-format stream-json',
        [
          '{"event":"init","init":{"cwd":"."}}',
          '{"event":"step_update","step_update":{"step_index":0,"state":"DONE","step_type":"agent_response","text_delta":"STREAM_OK"}}',
          '{"event":"result","result":{"status":"SUCCESS","response":"STREAM_OK"}}',
          '{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"tool"}}',
        ].join("\n")
      ),
      "raw/agy/03-stream.log"
    )
  ).kind,
  "incomplete"
);

// Positive Codex MCP structural test when mcp_tool_call completed cleanly
const posCodexMcp = classifyMatrix(
  RAW_DIR,
  makeLoader("\n", {
    "codex/07-mcp": wrapLog(
      'codex exec -c mcp_servers.sp03.command="node" --json',
      [
        '{"type":"item.completed","item":{"id":"i0","type":"mcp_tool_call","server":"sp03","tool":"skiff_sp03_echo","result":{"content":[{"type":"text","text":"SKIFF_MCP_ECHO:PING42"}]},"error":null,"status":"completed"}}',
        '{"type":"item.completed","item":{"id":"i1","type":"agent_message","text":"SKIFF_MCP_ECHO:PING42"}}',
        '{"type":"turn.completed","usage":{"input_tokens":10}}',
      ].join("\n")
    ),
  })
);
assert.equal(posCodexMcp.clis.codex.mcp.status, "supported");

// 9. CLD-021: Allowlist sanitizer strips non-essential env metadata while preserving version/result
const rawClaudeInitSample = JSON.stringify({
  type: "system",
  subtype: "init",
  cwd: "<REPO_ROOT>",
  mcp_servers: [{ name: "sample-connector-a", status: "needs-auth" }],
  skills: ["sample-skill-a", "secret-skill"],
  plugins: [{ name: "figma", path: "C:\\Users\\Alice\\.claude\\plugins" }],
  slash_commands: ["sample-skill-a"],
  agents: ["Explore"],
  memory_paths: { auto: "C:\\Users\\Alice\\.claude\\memory" },
  powershell_path: "C:\\Program Files\\pwsh.exe",
  messaging_socket_path: "\\\\.\\pipe\\LOCAL\\cc-msg-123",
  claude_code_version: "2.1.341",
  model: "claude-fable-5-2",
  permissionMode: "dontAsk",
  apiKeySource: "none",
  sandbox_enabled: false,
});
const sanitizedInit = sanitizeShareableLogContent(
  `${rawClaudeInitSample}\n2026-12-10 WARN codex_mcp_startup: server_name="github" reason="x"\nserver_name="sp03"\n`
);
for (const forbidden of ["mcp_servers", "sample-skill-a", "secret-skill", "plugins", "memory_paths", "powershell_path", "messaging_socket_path", 'server_name="github"']) {
  assert.equal(sanitizedInit.includes(forbidden), false, `sanitizer must strip ${forbidden}`);
}
assert.ok(sanitizedInit.includes('"claude_code_version":"2.1.341"'));
assert.ok(sanitizedInit.includes('server_name="sp03"'));

// Assert committed shareable Claude/Codex raw logs pass CLD-021 hygiene check
for (const rel of [
  "claude/03-stream.log",
  "claude/05-file.log",
  "claude/09-live-input.log",
  "codex/07-mcp.log",
  "codex/10-cancel.log",
]) {
  const txt = fs.readFileSync(path.join(RAW_DIR, rel), "utf8");
  for (const key of ['"mcp_servers"', '"skills"', '"plugins"', '"memory_paths"', '"powershell_path"', '"messaging_socket_path"', 'server_name="github"', 'server_name="figma"']) {
    assert.equal(txt.includes(key), false, `${rel} still contains forbidden CLD-021 metadata: ${key}`);
  }
}

console.log("SP-03 CLASSIFIER REGRESSION TESTS PASSED");
