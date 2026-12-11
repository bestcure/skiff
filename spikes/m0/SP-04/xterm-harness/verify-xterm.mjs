import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const distDir = path.join(here, "dist");
const requireFromSp11 = createRequire(path.resolve(here, "../../SP-11/package.json"));
const { chromium } = requireFromSp11("@playwright/test");

const mime = { ".html": "text/html", ".js": "application/javascript", ".css": "text/css" };
const server = http.createServer((req, res) => {
  const rel = req.url === "/" ? "/index.html" : req.url;
  const full = path.join(distDir, rel);
  if (!fs.existsSync(full)) { res.writeHead(404); res.end(); return; }
  res.writeHead(200, { "Content-Type": mime[path.extname(full)] || "application/octet-stream" });
  fs.createReadStream(full).pipe(res);
});

await new Promise((r) => server.listen(0, "127.0.0.1", r));
const port = server.address().port;

const browser = await chromium.launch({ channel: "msedge", headless: true });
const page = await browser.newPage({ viewport: { width: 1024, height: 640 } });
await page.goto(`http://127.0.0.1:${port}/`, { waitUntil: "networkidle" });

const initial = await page.evaluate(() => window.__SP04_XTERM__.getMetrics());
const resized = await page.evaluate(() => window.__SP04_XTERM__.resizeBox(960, 480));
const line0 = await page.evaluate(() => window.__SP04_XTERM__.readLineText(0));
const line1 = await page.evaluate(() => window.__SP04_XTERM__.readLineText(1));

await browser.close();
server.close();

if (!line0.includes("Skiff SP-04 Lavender Terminal") || !line1.includes("가나다라마바사")) {
  throw new Error(`xterm lines mismatch: line0=${line0}, line1=${line1}`);
}
if (resized.cols <= initial.cols && resized.rows <= initial.rows) {
  throw new Error(`xterm resize did not expand grid: ${JSON.stringify({ initial, resized })}`);
}

const out = { initial, resized, line0, line1, verified: true };
fs.writeFileSync(path.resolve(here, "../raw/xterm-harness.json"), JSON.stringify(out, null, 2), "utf8");
console.log("SP-04 XTERM HARNESS VERIFIED:", JSON.stringify(out));
