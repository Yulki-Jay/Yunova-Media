import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./tests",
  testMatch: "browser.smoke.ts",
  timeout: 120_000,
  fullyParallel: false,
  reporter: "list",
  outputDir: "/tmp/yunova-playwright-results",
  use: { headless: true },
});
