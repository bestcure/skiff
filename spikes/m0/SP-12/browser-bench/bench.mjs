import { chromium } from "playwright";
import { execSync, spawn } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";

function round3(n) {
  return Math.round(n * 1000) / 1000;
}

function stats(arr) {
  const s = [...arr].sort((a, b) => a - b);
  const pick = (p) => round3(s[Math.min(s.length - 1, Math.round((s.length - 1) * p))] ?? 0);
  return { samples: s.length, p50_ms: pick(0.5), p95_ms: pick(0.95), p99_ms: pick(0.99), max_ms: round3(s[s.length - 1] ?? 0) };
}

function measureProcessTreeMb(pid) {
  const cmd = `powershell -NoProfile -Command "$all = Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,WorkingSetSize; $pids = [System.Collections.Generic.HashSet[int]]::new(); [void]$pids.Add(${pid}); $changed=$true; while($changed){$changed=$false; foreach($p in $all){if($pids.Contains([int]$p.ParentProcessId) -and -not $pids.Contains([int]$p.ProcessId)){[void]$pids.Add([int]$p.ProcessId);$changed=$true}}}; $sum = ($all | Where-Object { $pids.Contains([int]$_.ProcessId) } | Measure-Object -Property WorkingSetSize -Sum).Sum; $cnt = ($all | Where-Object { $pids.Contains([int]$_.ProcessId) }).Count; Write-Output ('' + $cnt + ',' + [math]::Round($sum / 1MB, 3))"`;
  const out = execSync(cmd, { encoding: "utf8" }).trim();
  const [cnt, mb] = out.split(",");
  return { process_count: Number(cnt), total_working_set_mb: Number(mb) };
}

const VIRTUALIZED_HTML = `<!doctype html><html><body style="margin:0;background:#17171c;color:#eee;font-family:sans-serif">
<div id="sc" style="height:600px;overflow-y:auto;position:relative;border:1px solid #333">
  <div id="spacer" style="height:400000px;position:relative"></div>
  <div id="win" style="position:absolute;top:0;left:0;right:0"></div>
</div>
<div id="preview-slot"></div>
<script>
const ITEMS = Array.from({length: 10000}, (_, i) => ({ id: i, role: i % 2 === 0 ? 'user' : 'agent', text: 'Message #' + i + ' structured payload token chunk' }));
const ROW_H = 40;
const sc = document.getElementById('sc');
const win = document.getElementById('win');
function renderSlice() {
  const start = Math.max(0, Math.floor(sc.scrollTop / ROW_H) - 2);
  const end = Math.min(ITEMS.length, start + 22);
  win.style.transform = 'translateY(' + (start * ROW_H) + 'px)';
  win.innerHTML = ITEMS.slice(start, end).map(m => '<div class="row" style="height:40px;padding:6px 12px;box-sizing:border-box">' + m.role + ': ' + m.text + '</div>').join('');
}
sc.addEventListener('scroll', renderSlice);
renderSlice();
window.__scrollAndWaitPaint = (top) => new Promise((resolve) => {
  const t0 = performance.now();
  sc.scrollTop = top;
  sc.dispatchEvent(new Event('scroll'));
  requestAnimationFrame(() => requestAnimationFrame(() => resolve(performance.now() - t0)));
});
window.__appendDeltaAndWaitPaint = (txt) => new Promise((resolve) => {
  const t0 = performance.now();
  ITEMS.push({ id: ITEMS.length, role: 'agent', text: txt });
  document.getElementById('spacer').style.height = (ITEMS.length * ROW_H) + 'px';
  // Scroll viewport to bottom AND update first visible row text so double-rAF measures a genuine visible DOM update
  sc.scrollTop = Math.max(0, ITEMS.length * ROW_H - 600);
  renderSlice();
  requestAnimationFrame(() => requestAnimationFrame(() => resolve(performance.now() - t0)));
});
window.__mountPreview = () => {
  const slot = document.getElementById('preview-slot');
  slot.innerHTML = '<iframe id="pv" style="width:800px;height:400px" src="/preview.html"></iframe>';
};
window.__suspendPreview = () => {
  document.getElementById('preview-slot').innerHTML = '';
};
</script></body></html>`;

const PREVIEW_HTML = `<!doctype html><html><body><canvas id="c" width="800" height="400"></canvas><div id="grid"></div><script>
const g = document.getElementById('grid');
for (let i = 0; i < 1500; i++) { const d = document.createElement('div'); d.textContent = 'Preview node ' + i; g.appendChild(d); }
const ctx = document.getElementById('c').getContext('2d'); ctx.fillStyle = '#c5c8ed'; ctx.fillRect(0, 0, 800, 400);
</script></body></html>`;

const srv = http.createServer((req, res) => {
  res.writeHead(200, { "Content-Type": "text/html; charset=utf-8" });
  res.end(req.url === "/preview.html" ? PREVIEW_HTML : VIRTUALIZED_HTML);
});
await new Promise((r) => srv.listen(0, "127.0.0.1", r));
const previewPort = srv.address().port;

const edgeCandidates = [
  "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
  "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
];
const edgeExe = edgeCandidates.find((p) => fs.existsSync(p));
if (!edgeExe) throw new Error("msedge.exe not found");
const userDataDir = path.join(process.env.TEMP || ".", "sp12-edge-profile");
fs.rmSync(userDataDir, { recursive: true, force: true });
fs.mkdirSync(userDataDir, { recursive: true });

const edgeProc = spawn(
  edgeExe,
  [
    "--headless=new",
    "--remote-debugging-port=19222",
    `--user-data-dir=${userDataDir}`,
    "--no-first-run",
    "--no-default-browser-check",
  ],
  { stdio: "ignore" }
);
const pid = edgeProc.pid;

let browser = null;
for (let attempt = 0; attempt < 25; attempt++) {
  try {
    browser = await chromium.connectOverCDP("http://127.0.0.1:19222");
    break;
  } catch {
    await new Promise((r) => setTimeout(r, 200));
  }
}
if (!browser) {
  edgeProc.kill();
  throw new Error("Timed out connecting CDP to Edge");
}
try {
  const ctx = browser.contexts()[0] || (await browser.newContext({ viewport: { width: 1280, height: 720 } }));
  const page = ctx.pages()[0] || (await ctx.newPage());
  await page.setViewportSize({ width: 1280, height: 720 });
  await page.goto(`http://127.0.0.1:${previewPort}/`, { waitUntil: "domcontentloaded" });
  await page.waitForTimeout(400);

  const memIdle = measureProcessTreeMb(pid);
  const domCount = await page.locator(".row").count();

  // Measure actual in-page double-rAF paint completion (independent of CDP wire latency)
  const scrollPaintTimes = [];
  for (let i = 1; i <= 15; i++) {
    const paintMs = await page.evaluate((top) => window.__scrollAndWaitPaint(top), i * 18_000);
    scrollPaintTimes.push(paintMs);
  }

  const streamPaintTimes = [];
  for (let i = 0; i < 30; i++) {
    const paintMs = await page.evaluate((k) => window.__appendDeltaAndWaitPaint("stream-token-" + k), i);
    streamPaintTimes.push(paintMs);
  }
  const visibleLastText = await page.locator(".row").last().textContent();
  if (!visibleLastText || !visibleLastText.includes("stream-token-29")) {
    throw new Error(`Expected visible stream row update, got: ${visibleLastText}`);
  }

  await page.evaluate(() => window.__mountPreview());
  await page.waitForTimeout(500);
  const memPreviewActive = measureProcessTreeMb(pid);

  await page.evaluate(() => window.__suspendPreview());
  await page.waitForTimeout(500);
  const memPreviewSuspended = measureProcessTreeMb(pid);

  console.log(JSON.stringify({
    desktop_browser_process_tree_idle_lazy_preview: memIdle,
    virtualized_10k_rendered_dom_rows_capped_window: domCount,
    virtualized_10k_double_raf_paint_latency: stats(scrollPaintTimes),
    stream_delta_double_raf_paint_latency: stats(streamPaintTimes),
    preview_pane_active_memory: memPreviewActive,
    preview_pane_suspended_memory: memPreviewSuspended,
    delta_preview_active_minus_idle_mb: round3(memPreviewActive.total_working_set_mb - memIdle.total_working_set_mb),
    delta_suspended_minus_active_mb: round3(memPreviewSuspended.total_working_set_mb - memPreviewActive.total_working_set_mb),
    measurement_note: "Working set across process tree overlaps shared pages; double-rAF includes 2 display vsync ticks (~16-33ms on 60Hz compositor)",
  }, null, 2));
} finally {
  try { await browser.close(); } catch {}
  try { srv.close(); } catch {}
  try { execSync(`taskkill /F /T /PID ${pid}`, { stdio: "ignore" }); } catch {}
  await new Promise((r) => setTimeout(r, 250));
  try { fs.rmSync(userDataDir, { recursive: true, force: true }); } catch {}
}
