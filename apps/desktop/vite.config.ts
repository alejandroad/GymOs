/*
 * Vite for the Tauri web view, and Vitest for the component tests.
 *
 * The dev server port is fixed because `tauri.conf.json` points `devUrl`
 * at it. Component tests run in jsdom with IPC mocked (DD-09); the
 * Playwright smoke tests in `e2e/` run separately.
 */
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  /* Keep Rust's compile output visible when run by `tauri dev`. */
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    /* The Rust sources change constantly while Tauri rebuilds. */
    watch: { ignored: ["**/src-tauri/**"] },
  },
  build: {
    outDir: "dist",
    emptyOutDir: true,
    /* No source maps in the shipped app. */
    sourcemap: false,
  },
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.{ts,tsx}"],
    setupFiles: ["src/test/setup.ts"],
    restoreMocks: true,
  },
});
