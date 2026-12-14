import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./tests",
  timeout: 45_000,
  reporter: [
    ["list"],
    ["json", { outputFile: "raw/sp07-playwright.json" }],
  ],
  use: {
    ignoreHTTPSErrors: true,
    viewport: { width: 390, height: 844 },
    deviceScaleFactor: 2,
    isMobile: true,
    hasTouch: true,
  },
  projects: [
    {
      name: "mobile-msedge",
      use: {
        channel: "msedge",
        headless: true,
        launchOptions: {
          args: ["--ignore-certificate-errors"],
        },
      },
    },
  ],
});
