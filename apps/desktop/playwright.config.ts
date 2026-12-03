/*
 * Playwright smoke tests against mocked IPC (DD-09 option c, the browser
 * half): the real UI bundle in Chromium, with `window.__TAURI_INTERNALS__`
 * replaced by an in-memory fake before the page loads. The Tauri WebDriver
 * end-to-end test is its own ticket (T-13).
 */
import { defineConfig, devices } from "@playwright/test";

const PORT = 4173;

export default defineConfig({
  testDir: "e2e",
  forbidOnly: process.env["CI"] !== undefined,
  retries: process.env["CI"] === undefined ? 0 : 1,
  reporter: process.env["CI"] === undefined ? "list" : [["list"], ["html", { open: "never" }]],
  use: {
    baseURL: `http://localhost:${String(PORT)}`,
    trace: "retain-on-failure",
  },
  projects: [{ name: "chromium", use: { ...devices["Desktop Chrome"] } }],
  webServer: {
    command: `pnpm exec vite --port ${String(PORT)} --strictPort`,
    url: `http://localhost:${String(PORT)}`,
    reuseExistingServer: process.env["CI"] === undefined,
    timeout: 60_000,
  },
});
