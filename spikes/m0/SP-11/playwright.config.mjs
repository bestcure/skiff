import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./tests",
  timeout: 30000,
  reporter: [
    ["list"],
    ["json", { outputFile: "./raw/playwright-report.json" }],
  ],
  use: {
    channel: "msedge",
    headless: true,
  },
});
