// ESLint for the UI (DD-11): typescript-eslint's strict, type-checked rules
// plus React hooks. `any` is an error, and `dangerouslySetInnerHTML` is
// banned outright: the UI renders only text (PROMPT-4 §8).
import js from "@eslint/js";
import { defineConfig } from "eslint/config";
import reactHooks from "eslint-plugin-react-hooks";
import globals from "globals";
import tseslint from "typescript-eslint";

export default defineConfig(
  {
    ignores: [
      "dist/",
      "node_modules/",
      "playwright-report/",
      "test-results/",
      "src-tauri/",
      // Generated from Rust (T-3); checked for drift instead of linted.
      "src/bindings.ts",
    ],
  },
  js.configs.recommended,
  tseslint.configs.strictTypeChecked,
  tseslint.configs.stylisticTypeChecked,
  reactHooks.configs.flat["recommended-latest"],
  {
    languageOptions: {
      globals: globals.browser,
      parserOptions: {
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
      },
    },
    rules: {
      "@typescript-eslint/no-explicit-any": "error",
      "@typescript-eslint/switch-exhaustiveness-check": "error",
      // The dialog plugin replaces these with calls the UI has no permission
      // for, and its `confirm()` returns a promise, which is always true (A-6).
      "no-alert": "error",
      "no-restricted-syntax": [
        "error",
        {
          selector: "JSXAttribute[name.name='dangerouslySetInnerHTML']",
          message: "Render text, never HTML.",
        },
      ],
    },
  },
  {
    // Tauri rejects a command with a plain value (an IpcError object, or a
    // string from its own argument checks), so the IPC mocks throw exactly
    // that, never an Error.
    files: ["src/**/*.test.{ts,tsx}", "src/test/**", "e2e/**"],
    rules: {
      "@typescript-eslint/only-throw-error": "off",
      "@typescript-eslint/prefer-promise-reject-errors": "off",
    },
  },
  {
    files: ["eslint.config.js"],
    extends: [tseslint.configs.disableTypeChecked],
  },
);
