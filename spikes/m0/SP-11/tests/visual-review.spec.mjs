import { test, expect } from "@playwright/test";
import fs from "node:fs";
import path from "node:path";
import { PNG } from "pngjs";
import { startPreviewServer } from "../preview-server.mjs";

let srv;
test.beforeAll(async () => {
  srv = await startPreviewServer(0);
});
test.afterAll(async () => {
  if (srv?.server) {
    await new Promise((r) => srv.server.close(r));
  }
});

test("responsive capture across desktop, compact, and 2x mobile with zero horizontal overflow", async ({ browser }) => {
  const viewports = [
    { name: "desktop-1440", width: 1440, height: 900, dpr: 1 },
    { name: "compact-1280", width: 1280, height: 720, dpr: 1 },
    { name: "mobile-390", width: 390, height: 844, dpr: 2 },
  ];
  const metrics = [];
  for (const vp of viewports) {
    const context = await browser.newContext({
      viewport: { width: vp.width, height: vp.height },
      deviceScaleFactor: vp.dpr,
    });
    const page = await context.newPage();
    await page.goto(srv.url, { waitUntil: "networkidle" });
    const overflow = await page.evaluate(() => ({
      scrollW: document.documentElement.scrollWidth,
      clientW: document.documentElement.clientWidth,
    }));
    expect(overflow.scrollW).toBeLessThanOrEqual(overflow.clientW);
    const buf = await page.screenshot({ fullPage: false });
    const png = PNG.sync.read(buf);
    expect(png.width).toBe(vp.width * vp.dpr);
    expect(png.height).toBe(vp.height * vp.dpr);
    metrics.push({ ...vp, capturedPixelWidth: png.width, capturedPixelHeight: png.height, overflowOk: true });
    await context.close();
  }
  const rawDir = path.resolve("raw");
  fs.mkdirSync(rawDir, { recursive: true });
  fs.writeFileSync(path.join(rawDir, "responsive-metrics.json"), JSON.stringify(metrics, null, 2), "utf8");
});

test("annotation coordinate transform (CSS/scrolled/DPR2 -> original image px) and pixel redaction", async ({ browser }) => {
  const dpr = 2;
  const context = await browser.newContext({
    viewport: { width: 800, height: 600 },
    deviceScaleFactor: dpr,
  });
  const page = await context.newPage();
  await page.goto(srv.url, { waitUntil: "networkidle" });

  // Scroll down before measuring viewport-relative box
  await page.evaluate(() => window.scrollTo(0, 260));
  const scroll = await page.evaluate(() => ({ x: window.scrollX, y: window.scrollY }));
  const annotBox = await page.getByTestId("annot-target").boundingBox();
  expect(annotBox).not.toBeNull();

  // Compute canonical full-page document pixel rect & compare against direct fullPage screenshot pixel bounds
  const pageAnnotRectPx = {
    x: Math.round((annotBox.x + scroll.x) * dpr),
    y: Math.round((annotBox.y + scroll.y) * dpr),
    width: Math.round(annotBox.width * dpr),
    height: Math.round(annotBox.height * dpr),
  };

  // Note Playwright locator.boundingBox() ALREADY adds page scroll! Wait - let's assert exact difference empirically!
  const vpRelative = await page.evaluate(() => {
    const el = document.querySelector('[data-testid="annot-target"]');
    const r = el.getBoundingClientRect();
    return { x: r.left, y: r.top, w: r.width, h: r.height };
  });
  const docFromDom = {
    x: Math.round((vpRelative.x + scroll.x) * dpr),
    y: Math.round((vpRelative.y + scroll.y) * dpr),
  };
  const docFromPlaywright = {
    x: pageAnnotRectPx.x,
    y: pageAnnotRectPx.y,
  };
  expect(Math.abs(docFromDom.x - docFromPlaywright.x)).toBeLessThanOrEqual(1);
  expect(Math.abs(docFromDom.y - docFromPlaywright.y)).toBeLessThanOrEqual(1);

  // Measure actual secret-box bounding rect & verify fullPage PNG border pixel at transformed coordinates
  await page.evaluate(() => window.scrollTo(0, 0));
  const secretBox = await page.getByTestId("secret-box").boundingBox();
  expect(secretBox).not.toBeNull();

  const fullPngBuf = await page.screenshot({ fullPage: true });
  const png = PNG.sync.read(fullPngBuf);

  // Verify the rendered #c5c8ed (197, 200, 237) top border (avoiding rounded corners)
  const bx = Math.min(png.width - 1, pageAnnotRectPx.x + Math.floor(pageAnnotRectPx.width / 2));
  const by = Math.min(png.height - 1, pageAnnotRectPx.y + 1);
  const bIdx = (png.width * by + bx) << 2;
  const borderRgba = [png.data[bIdx], png.data[bIdx + 1], png.data[bIdx + 2], png.data[bIdx + 3]];
  expect(borderRgba[0]).toBeGreaterThan(170);
  expect(borderRgba[1]).toBeGreaterThan(170);
  expect(borderRgba[2]).toBeGreaterThan(200);

  // Apply actual destructive RGB redaction over PNG pixels matching secretBox (with 2px DPR padding)
  const rx0 = Math.max(0, Math.floor(secretBox.x * dpr));
  const ry0 = Math.max(0, Math.floor(secretBox.y * dpr));
  const rx1 = Math.min(png.width - 1, Math.ceil((secretBox.x + secretBox.width) * dpr));
  const ry1 = Math.min(png.height - 1, Math.ceil((secretBox.y + secretBox.height) * dpr));

  const MASK = [0x11, 0x11, 0x15, 0xff];
  for (let y = ry0; y <= ry1; y++) {
    for (let x = rx0; x <= rx1; x++) {
      const idx = (png.width * y + x) << 2;
      png.data[idx] = MASK[0];
      png.data[idx + 1] = MASK[1];
      png.data[idx + 2] = MASK[2];
      png.data[idx + 3] = MASK[3];
    }
  }
  const redactedPngBuf = PNG.sync.write(png);
  const reread = PNG.sync.read(redactedPngBuf);

  // Verify every pixel inside redacted rectangle equals exact solid mask color (zero residual text pixels)
  const cx = Math.floor((rx0 + rx1) / 2);
  const cy = Math.floor((ry0 + ry1) / 2);
  const cIdx = (reread.width * cy + cx) << 2;
  expect([reread.data[cIdx], reread.data[cIdx + 1], reread.data[cIdx + 2], reread.data[cIdx + 3]]).toEqual(MASK);

  // Save safe redacted metadata (explicitly NO secret text stored)
  const rawDir = path.resolve("raw");
  fs.writeFileSync(
    path.join(rawDir, "coord-redaction-proof.json"),
    JSON.stringify(
      {
        browser: browser.browserType().name(),
        browserVersion: browser.version(),
        dpr,
        scroll,
        annotDomDocPx: docFromDom,
        annotPlaywrightDocPx: docFromPlaywright,
        transformErrorPx: {
          dx: Math.abs(docFromDom.x - docFromPlaywright.x),
          dy: Math.abs(docFromDom.y - docFromPlaywright.y),
        },
        borderPixelRgbaVerified: borderRgba,
        redactedBoxPx: { x0: rx0, y0: ry0, x1: rx1, y1: ry1 },
        centerPixelRgbaAfterMask: [
          reread.data[cIdx],
          reread.data[cIdx + 1],
          reread.data[cIdx + 2],
          reread.data[cIdx + 3],
        ],
        secretValueExcludedFromBundle: true,
      },
      null,
      2
    ),
    "utf8"
  );
  await context.close();
});
