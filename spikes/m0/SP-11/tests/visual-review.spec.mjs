import { test, expect } from "@playwright/test";
import crypto from "node:crypto";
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

test("region clip capture at DPR=2 produces exact physical pixel crop", async ({ browser }) => {
  const dpr = 2;
  const context = await browser.newContext({
    viewport: { width: 800, height: 600 },
    deviceScaleFactor: dpr,
  });
  const page = await context.newPage();
  await page.goto(srv.url, { waitUntil: "networkidle" });

  const target = page.getByTestId("annot-target");
  await target.scrollIntoViewIfNeeded();
  const box = await target.boundingBox();
  expect(box).not.toBeNull();
  const clip = {
    x: Math.floor(box.x),
    y: Math.floor(box.y),
    width: Math.round(box.width),
    height: Math.round(box.height),
  };
  const clipBuf = await page.screenshot({ clip });
  const clipPng = PNG.sync.read(clipBuf);
  expect(clipPng.width).toBe(clip.width * dpr);
  expect(clipPng.height).toBe(clip.height * dpr);

  const rawDir = path.resolve("raw");
  fs.mkdirSync(rawDir, { recursive: true });
  fs.writeFileSync(
    path.join(rawDir, "region-capture-proof.json"),
    JSON.stringify(
      {
        dpr,
        requestedCssClip: clip,
        capturedPixelWidth: clipPng.width,
        capturedPixelHeight: clipPng.height,
        sha256: crypto.createHash("sha256").update(clipBuf).digest("hex"),
      },
      null,
      2
    ),
    "utf8"
  );
  await context.close();
});

test("annotation coordinate transform, full-box pixel redaction, and safe feedback bundle export", async ({ browser }) => {
  const dpr = 2;
  const context = await browser.newContext({
    viewport: { width: 800, height: 600 },
    deviceScaleFactor: dpr,
  });
  const page = await context.newPage();
  await page.goto(srv.url, { waitUntil: "networkidle" });

  // Scroll down before measuring viewport-relative DOM box vs Playwright boundingBox
  await page.evaluate(() => window.scrollTo(0, 260));
  const scroll = await page.evaluate(() => ({ x: window.scrollX, y: window.scrollY }));
  const annotBox = await page.getByTestId("annot-target").boundingBox();
  expect(annotBox).not.toBeNull();

  // Compute canonical full-page document pixel rect & compare against direct DOM + scroll + DPR
  const pageAnnotRectPx = {
    x: Math.round((annotBox.x + scroll.x) * dpr),
    y: Math.round((annotBox.y + scroll.y) * dpr),
    width: Math.round(annotBox.width * dpr),
    height: Math.round(annotBox.height * dpr),
  };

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

  await page.evaluate(() => window.scrollTo(0, 0));
  const secretBox = await page.getByTestId("secret-box").boundingBox();
  expect(secretBox).not.toBeNull();
  const secretTextCheck = await page.getByTestId("secret-box").innerText();
  expect(secretTextCheck).toContain("SYNTH_SECRET_TOKEN_9911");

  const fullPngBuf = await page.screenshot({ fullPage: true });
  const originalSha256 = crypto.createHash("sha256").update(fullPngBuf).digest("hex");
  const originalBase64 = fullPngBuf.toString("base64");
  const png = PNG.sync.read(fullPngBuf);

  // Verify the rendered #c5c8ed (197, 200, 237) top border at transformed coordinates
  const bx = Math.min(png.width - 1, pageAnnotRectPx.x + Math.floor(pageAnnotRectPx.width / 2));
  const by = Math.min(png.height - 1, pageAnnotRectPx.y + 1);
  const bIdx = (png.width * by + bx) << 2;
  const borderRgba = [png.data[bIdx], png.data[bIdx + 1], png.data[bIdx + 2], png.data[bIdx + 3]];
  expect(borderRgba[0]).toBeGreaterThan(170);
  expect(borderRgba[1]).toBeGreaterThan(170);
  expect(borderRgba[2]).toBeGreaterThan(200);

  // Burn destructive RGB redaction over PNG pixels matching secretBox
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
  const redactedArtifactSha256 = crypto.createHash("sha256").update(redactedPngBuf).digest("hex");
  expect(redactedArtifactSha256).not.toBe(originalSha256);

  // Serialize outbound VisualFeedbackBundle (separate annotation records + redacted PNG ONLY, NO original)
  const feedbackBundle = {
    bundleVersion: 1,
    artifactId: "vr-redacted-001",
    originalArtifactExcluded: true,
    originalSha256,
    redactedArtifactSha256,
    redactedPngBase64: redactedPngBuf.toString("base64"),
    annotations: [
      {
        id: "ann-001",
        targetTestId: "annot-target",
        coordinateSpace: "full_page_image_px",
        rectPx: pageAnnotRectPx,
        comment: "Verify card padding & Lavender Dark border alignment",
      },
    ],
    feedbackItem: {
      id: "fb-001",
      artifactId: "vr-redacted-001",
      annotationId: "ann-001",
      status: "open",
    },
  };
  const bundleStr = JSON.stringify(feedbackBundle, null, 2);

  // Assert exported bundle excludes synthetic secret token and excludes original unredacted PNG
  expect(bundleStr).not.toContain("SYNTH_SECRET_TOKEN_9911");
  expect(bundleStr).not.toContain(originalBase64.slice(0, 128));

  // Re-decode serialized redactedPngBase64 from bundle and verify EVERY pixel in [rx0..rx1]x[ry0..ry1]
  const decodedRedactedPng = PNG.sync.read(Buffer.from(feedbackBundle.redactedPngBase64, "base64"));
  let totalMaskedPixels = 0;
  let nonMaskedPixels = 0;
  for (let y = ry0; y <= ry1; y++) {
    for (let x = rx0; x <= rx1; x++) {
      const idx = (decodedRedactedPng.width * y + x) << 2;
      totalMaskedPixels += 1;
      if (
        decodedRedactedPng.data[idx] !== MASK[0] ||
        decodedRedactedPng.data[idx + 1] !== MASK[1] ||
        decodedRedactedPng.data[idx + 2] !== MASK[2] ||
        decodedRedactedPng.data[idx + 3] !== MASK[3]
      ) {
        nonMaskedPixels += 1;
      }
    }
  }
  expect(totalMaskedPixels).toBeGreaterThan(0);
  expect(nonMaskedPixels).toBe(0);

  const rawDir = path.resolve("raw");
  fs.writeFileSync(path.join(rawDir, "visual-feedback-bundle.json"), bundleStr, "utf8");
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
        totalMaskedPixels,
        nonMaskedPixels,
        originalSha256,
        redactedArtifactSha256,
        bundleSecretLeaked: false,
        bundleOriginalExcluded: true,
      },
      null,
      2
    ),
    "utf8"
  );
  await context.close();
});
