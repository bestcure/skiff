import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: ".",
  timeout: 15000,
  reporter: [["json", { outputFile: "../raw/honest-failure-report.json" }]],
  use: {
    channel: "msedge",
    headless: true,
  },
});
