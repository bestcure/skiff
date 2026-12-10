#!/usr/bin/env node
import readline from "node:readline";

const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });

function send(msg) {
  process.stdout.write(JSON.stringify(msg) + "\n");
}

rl.on("line", (line) => {
  const trimmed = line.trim();
  if (!trimmed) return;
  let req;
  try {
    req = JSON.parse(trimmed);
  } catch {
    return;
  }
  const { id, method, params } = req;

  if (method === "initialize") {
    send({
      jsonrpc: "2.0",
      id,
      result: {
        protocolVersion: params?.protocolVersion ?? "2024-11-05",
        capabilities: { tools: {} },
        serverInfo: { name: "skiff-sp03-echo-mcp", version: "0.1.0" },
      },
    });
  } else if (method === "notifications/initialized") {
    // notification, no response
  } else if (method === "tools/list") {
    send({
      jsonrpc: "2.0",
      id,
      result: {
        tools: [
          {
            name: "skiff_sp03_echo",
            description: "Disposable SP-03 echo tool returning SKIFF_MCP_ECHO:<text>",
            inputSchema: {
              type: "object",
              properties: { text: { type: "string" } },
              required: ["text"],
            },
          },
        ],
      },
    });
  } else if (method === "tools/call") {
    const text = params?.arguments?.text ?? "";
    send({
      jsonrpc: "2.0",
      id,
      result: {
        content: [{ type: "text", text: `SKIFF_MCP_ECHO:${text}` }],
      },
    });
  } else if (id !== undefined) {
    send({
      jsonrpc: "2.0",
      id,
      error: { code: -32601, message: `Method not found: ${method}` },
    });
  }
});
