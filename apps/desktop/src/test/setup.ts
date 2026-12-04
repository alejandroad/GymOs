/**
 * Component-test setup: jest-dom matchers, and a clean DOM and IPC mock
 * after every test.
 */
import "@testing-library/jest-dom/vitest";

import { cleanup } from "@testing-library/react";
import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach } from "vitest";

afterEach(() => {
  cleanup();
  clearMocks();
});
