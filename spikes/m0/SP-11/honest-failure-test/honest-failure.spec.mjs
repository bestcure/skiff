import { test, expect } from "@playwright/test";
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

test("deliberate failure check reports honest non-zero failure instead of fabricated pass", async ({ page }) => {
  await page.goto(srv.url, { waitUntil: "networkidle" });
  const text = await page.getByTestId("user-msg").textContent();
  expect(text).toContain("NONEXISTENT_PASS_FABRICATION_TOKEN");
});
