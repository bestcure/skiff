import { expect, test } from "@playwright/test";
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

async function startTestHost() {
  const hostBin = process.env.SP06_TEST_HOST_BIN || "sp06_test_host";
  const publicDir = path.resolve("./public");
  const child = spawn(hostBin, ["--static-dir", publicDir, "--enable-remote"], {
    stdio: ["ignore", "pipe", "pipe"],
  });

  const info = await new Promise((resolve, reject) => {
    let buf = "";
    const timer = setTimeout(() => reject(new Error("Timed out waiting for READY_JSON")), 10_000);
    child.stdout.on("data", (chunk) => {
      buf += chunk.toString("utf8");
      const m = buf.match(/READY_JSON=(\{.*\})/);
      if (m) {
        clearTimeout(timer);
        resolve(JSON.parse(m[1]));
      }
    });
    child.stderr.on("data", (chunk) => {
      buf += chunk.toString("utf8");
    });
    child.once("exit", (code) => {
      clearTimeout(timer);
      reject(new Error(`Host exited prematurely with code ${code}: ${buf}`));
    });
  });

  return { child, info };
}

test("SP-07 remote-first mobile PWA flow on 390x844 emulation", async ({ page, context }) => {
  const { child, info } = await startTestHost();
  try {
    await page.goto(info.url, { waitUntil: "networkidle" });

    // 1. Secure Context, PWA Manifest & Service Worker & Normative Palette (#17171c / #c5c8ed)
    const pwaState = await page.evaluate(async () => {
      const reg = await navigator.serviceWorker.ready;
      const manifestResp = await fetch("/manifest.webmanifest");
      const manifest = await manifestResp.json();
      return {
        isSecureContext: window.isSecureContext,
        swActive: Boolean(reg && reg.active),
        manifestOk: manifestResp.ok && manifest.display === "standalone" && manifest.theme_color === "#c5c8ed",
        noHorizontalOverflow: document.documentElement.scrollWidth <= document.documentElement.clientWidth,
        bgColor: getComputedStyle(document.body).backgroundColor,
      };
    });
    expect(pwaState.isSecureContext).toBe(true);
    expect(pwaState.swActive).toBe(true);
    expect(pwaState.manifestOk).toBe(true);
    expect(pwaState.noHorizontalOverflow).toBe(true);
    expect(pwaState.bgColor).toBe("rgb(23, 23, 28)"); // #17171c normative Lavender Dark canvas

    // 2. Mobile pairing authentication (invalid code denied)
    await page.fill("#pairing-code-input", "PAIR-INVALID");
    await page.click("#pair-btn");
    await expect(page.locator("#auth-error")).toContainText("Pairing denied");

    await page.fill("#pairing-code-input", info.bot_pairing_code);
    await page.click("#pair-btn");
    await expect(page.locator("#conn-status")).toHaveText("Connected");

    // 3. Attachment upload + live message + user right / agent left layout invariant
    const tmpUpload = path.resolve("./raw/sample-upload.txt");
    fs.mkdirSync(path.dirname(tmpUpload), { recursive: true });
    fs.writeFileSync(tmpUpload, "skiff-mobile-attachment-bytes\n", "utf8");
    await page.setInputFiles("#file-input", tmpUpload);
    await expect(page.locator("#attached-label")).toContainText("sample-upload.txt");

    await page.fill("#msg-input", "Inspect mobile attachment");
    await page.click("#send-btn");

    const userBubble = page.locator(".msg-user").first();
    const agentBody = page.locator(".msg-agent").first();
    await expect(userBubble).toContainText("Inspect mobile attachment");
    await expect(agentBody).toContainText("Host processed: Inspect mobile attachment");

    const alignment = await page.evaluate(() => {
      const u = document.querySelector(".msg-user").getBoundingClientRect();
      const a = document.querySelector(".msg-agent").getBoundingClientRect();
      return { userLeft: u.left, agentLeft: a.left, viewportW: window.innerWidth };
    });
    expect(alignment.userLeft).toBeGreaterThan(alignment.agentLeft);

    // 4. Overview tab: Approval (non-optimistic server confirmation) + Tasks + Fixture Host Selector
    await page.click('button[data-tab="overview"]');
    await expect(page.locator("#task-list")).toContainText("Analyze repository status");
    const approveBtn = page.locator('button[data-approve-id="apr-initial-1"]');
    await approveBtn.click();
    await expect(page.locator(".apr-status").first()).toHaveText("approved");

    await page.selectOption("#host-select", "backup");
    await expect(page.locator("#offline-banner")).toContainText("Demo fixture host unavailable");
    await page.selectOption("#host-select", "primary");

    // 5. Real network interruption (CDX-W3-005): abort /api/commands BEFORE click -> draft preserved, then restored -> flushed once with dedup
    await page.click('button[data-tab="bots"]');
    await page.route("**/api/commands", (route) => route.abort("failed"));
    await page.fill("#msg-input", "Draft submitted during real transport loss");
    await page.click("#send-btn");

    await expect(page.locator("#conn-status")).toHaveText("Offline");
    await expect(page.locator("#draft-count")).toHaveText("1");

    // Restore network and test CDX-W3R2-001 overlapping flush + concurrent new draft preservation:
    // Draft A's POSTs are delayed 300ms; while A is in-flight, submit Draft B while its transport stays blocked.
    await page.unroute("**/api/commands");
    await page.route("**/api/commands", async (route) => {
      const body = route.request().postDataJSON();
      const text = body?.payload?.text || "";
      if (text.includes("Draft B")) {
        await route.abort("failed");
        return;
      }
      if (text.includes("real transport loss")) {
        await new Promise((r) => setTimeout(r, 300));
      }
      await route.continue();
    });

    await page.evaluate(() => window.dispatchEvent(new Event("online")));
    await page.waitForTimeout(100);
    await page.fill("#msg-input", "Draft B submitted concurrently while A in-flight");
    await page.click("#send-btn");

    // Wait for A (+ its dedup retry) to finish, then verify localStorage STILL retains unacknowledged Draft B
    await page.waitForTimeout(800);
    const rawQueueAfterFlushA = await page.evaluate(() => JSON.parse(localStorage.getItem("skiff_sp07_offline_draft_queue") || "[]"));
    expect(rawQueueAfterFlushA.length).toBe(1);
    expect(rawQueueAfterFlushA[0].payload.text).toBe("Draft B submitted concurrently while A in-flight");

    // Now restore network completely and trigger second online flush for Draft B
    await page.unroute("**/api/commands");
    await page.evaluate(() => window.dispatchEvent(new Event("online")));
    await expect(page.locator("#draft-count")).toHaveText("0");
    const rawQueueFinal = await page.evaluate(() => JSON.parse(localStorage.getItem("skiff_sp07_offline_draft_queue") || "[]"));
    expect(rawQueueFinal.length).toBe(0);
    await expect(page.locator(".msg-user")).toHaveCount(3);

    const diagCheck = await page.evaluate(() => ({
      dedup: window.__skiffMobileState.dedupReplayObserved,
      noOverflow: document.documentElement.scrollWidth <= document.documentElement.clientWidth,
    }));
    expect(diagCheck.dedup).toBe(true);
    expect(diagCheck.noOverflow).toBe(true);

    // 6. Simulated mobile foreground resume sync
    await page.click("#sim-bg-btn");
    await page.click('button[data-tab="settings"]');
    await expect(page.locator("#diag-json")).toContainText('"swRegistered": true');
    await expect(page.locator("#diag-json")).toContainText('"localCliExecution": "NOT_SUPPORTED_ON_MOBILE"');
  } finally {
    fs.rmSync(path.resolve("./raw/sample-upload.txt"), { force: true });
    child.kill("SIGTERM");
  }
});
