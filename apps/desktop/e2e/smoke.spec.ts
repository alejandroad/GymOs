/**
 * Smoke test: the app shell loads in a real browser against mocked IPC,
 * and a session can be logged end to end, from a new exercise to the
 * verdict panel and back through history.
 */
import { expect, test } from "@playwright/test";

import { installFakeTauri } from "./fakeTauri";

test.beforeEach(async ({ page }) => {
  await page.addInitScript(installFakeTauri);
});

test("logs a session end to end", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto("/");

  await expect(page.getByRole("navigation", { name: "Main" })).toBeVisible();
  await page.getByRole("button", { name: "Exercises" }).click();
  await page.getByLabel("Name").fill("Bench Press");
  await page.getByRole("button", { name: "Create exercise" }).click();
  await expect(page.getByRole("list", { name: "Exercises" })).toContainText("Bench Press");

  await page.getByRole("button", { name: "Log a session" }).click();
  await page.getByRole("button", { name: "Start session" }).click();
  await page.getByRole("button", { name: "Add exercise" }).click();
  const form = page.getByRole("form", { name: "Log a set of Bench Press" });
  for (const reps of ["8", "9", "7"]) {
    await form.getByLabel("Load").fill("100");
    await form.getByLabel("Reps").fill(reps);
    await form.getByRole("button", { name: "Log set" }).click();
    await expect(page.getByRole("list", { name: "Sets of Bench Press" })).toContainText(`100 kg × ${reps}`);
  }
  await page.getByRole("button", { name: "Finish session" }).click();

  const panel = page.getByRole("region", { name: "Did you progress?" });
  await expect(panel).toContainText("Progressed");
  await expect(panel).toContainText("Estimated 1RM up: 126.67 → 130.00 kg");
  await expect(panel).toContainText("More reps at 100 kg on working set 2 (8 → 9)");
  await expect(panel).toContainText("Volume up: 2300 → 2400 kg·reps");

  await page.getByRole("button", { name: "History" }).click();
  await expect(page.getByRole("list", { name: "Past sessions" }).getByRole("listitem")).toHaveCount(1);

  const writes = await page.evaluate(() => (window as unknown as { __gymosWrites: [string, string][] }).__gymosWrites);
  expect(writes.map(([command]) => command)).toEqual([
    "create_exercise",
    "start_session",
    "add_exercise",
    "log_set",
    "log_set",
    "log_set",
    "finish_session",
  ]);
  expect(new Set(writes.map(([, id]) => id)).size).toBe(writes.length);
  expect(errors).toEqual([]);
});
