import http from "node:http";

const HTML = `<!doctype html>
<html lang="en">
<head>
<meta charset="UTF-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<title>Skiff SP-11 Visual Review Fixture</title>
<style>
  :root {
    --bg: #17171c; --surface: #202027; --container: #292a33;
    --selected: #393b4b; --primary: #c5c8ed; --text: #e3e2eb; --muted: #a5a8b5;
  }
  * { box-sizing: border-box; }
  html, body { margin: 0; padding: 0; background: var(--bg); color: var(--text); font-family: Inter, system-ui, sans-serif; overflow-x: hidden; }
  .shell { display: flex; min-height: 1200px; }
  .rail { width: 48px; flex: 0 0 48px; background: var(--surface); border-right: 1px solid #30313d; display: flex; flex-direction: column; align-items: center; padding-top: 12px; gap: 10px; }
  .rail-dot { width: 24px; height: 24px; border-radius: 8px; background: var(--selected); }
  .main { flex: 1; min-width: 0; padding: 16px; display: flex; flex-direction: column; gap: 16px; }
  .card { background: var(--container); border-radius: 12px; padding: 14px; border: 1px solid #353746; max-width: 100%; }
  .user-bubble { align-self: flex-end; max-width: 78%; background: var(--selected); border-radius: 12px; padding: 12px 14px; }
  .agent-body { align-self: flex-start; max-width: 100%; padding: 8px 0; }
  .secret-field { display: inline-block; padding: 6px 10px; background: #2d1b22; color: #f6b6c2; font-family: monospace; border-radius: 6px; }
  .target-box { width: 220px; max-width: 100%; height: 90px; background: #393b4b; border: 2px solid var(--primary); border-radius: 10px; display: flex; align-items: center; justify-content: center; margin-top: 420px; }
  @media (max-width: 767px) { .rail { width: 40px; flex-basis: 40px; } }
</style>
</head>
<body>
  <div class="shell">
    <nav class="rail" aria-label="Primary Rail">
      <div class="rail-dot"></div><div class="rail-dot"></div><div class="rail-dot"></div>
      <div class="rail-dot"></div><div class="rail-dot"></div><div class="rail-dot"></div>
    </nav>
    <main class="main">
      <div class="card user-bubble" data-testid="user-msg">Visual Review Target: Check Lavender Dark alignment &amp; redaction</div>
      <div class="card agent-body" data-testid="agent-msg">
        Credential mask test:
        <span class="secret-field" data-testid="secret-box" data-redact="true">SYNTH_SECRET_TOKEN_9911</span>
      </div>
      <div class="target-box" data-testid="annot-target">Annotate Here</div>
    </main>
  </div>
</body>
</html>`;

export function startPreviewServer(port = 0) {
  return new Promise((resolve) => {
    const server = http.createServer((_req, res) => {
      res.writeHead(200, { "Content-Type": "text/html; charset=utf-8" });
      res.end(HTML);
    });
    server.listen(port, "127.0.0.1", () => {
      const addr = server.address();
      resolve({ server, url: `http://127.0.0.1:${addr.port}/` });
    });
  });
}

if (process.argv[1] && process.argv[1].endsWith("preview-server.mjs") && process.argv.includes("--serve")) {
  startPreviewServer(4179).then(({ url }) => console.log("PREVIEW_SERVER_LISTENING", url));
}
