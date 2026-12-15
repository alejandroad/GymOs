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
  await page.getByRole("button", { name: "Add Bench Press" }).click();
  const form = page.getByRole("form", { name: "Log a set of Bench Press" });
  await form.getByLabel("Unit").selectOption("kg");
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

test("fixes a wrong set, deletes another and finishes", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Exercises" }).click();
  await page.getByLabel("Name").fill("Squat");
  await page.getByRole("button", { name: "Create exercise" }).click();
  await page.getByRole("button", { name: "Log a session" }).click();
  await page.getByRole("button", { name: "Start session" }).click();
  await page.getByRole("button", { name: "Add Squat" }).click();

  const sets = page.getByRole("list", { name: "Sets of Squat" });
  const form = page.getByRole("form", { name: "Log a set of Squat" });
  await expect(form.getByLabel("Load")).toBeFocused();
  await form.getByLabel("Load").fill("2250");
  await form.getByLabel("Reps").fill("5");
  await page.keyboard.press("Enter");
  await expect(sets).toContainText("2250 lb × 5");

  /* Fixed from the keyboard; the next set then starts from the right load. */
  await page.getByRole("button", { name: "Edit set 1 of Squat" }).press("Enter");
  const edit = page.getByRole("form", { name: "Edit set 1 of Squat" });
  await edit.getByLabel("Load").fill("225");
  await page.keyboard.press("Enter");
  await expect(sets.getByText("225 lb × 5", { exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "Edit set 1 of Squat" })).toBeFocused();
  await expect(form.getByLabel("Load")).toHaveValue("225");

  await form.getByLabel("Reps").fill("50");
  await page.keyboard.press("Enter");
  await expect(sets.getByRole("listitem")).toHaveCount(2);
  await page.getByRole("button", { name: "Delete set 2 of Squat" }).click();
  const question = page.getByRole("alertdialog", { name: "Delete set 2 of Squat, 225 lb × 50?" });
  await expect(question.getByRole("button", { name: "Cancel" })).toBeFocused();
  await question.getByRole("button", { name: "Delete" }).click();
  await expect(sets.getByRole("listitem")).toHaveCount(1);
  await expect(page.getByRole("heading", { name: "Squat" })).toBeFocused();

  await page.getByRole("button", { name: "Finish session" }).click();
  await expect(page.getByRole("heading", { name: "Did you progress?" })).toBeFocused();
});

test("logs a run from its distance and time alone", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Runs" }).click();
  const form = page.getByRole("form", { name: "Log a run" });
  await form.getByLabel("Distance", { exact: true }).fill("3.11");
  await form.getByLabel("Time", { exact: true }).fill("25:00");
  await page.keyboard.press("Enter");
  const run = page.getByRole("list", { name: "Runs" }).getByRole("listitem");
  await expect(run).toContainText("3.11 mi");
  await expect(run).toContainText("25:00");
  await expect(run).toContainText("8:03 /mi");
  await page.getByLabel("Show in").selectOption("km");
  await expect(run).toContainText("5:00 /km");
});

test("keeps keyboard focus in the question when a delete fails", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Start session" }).click();
  await page.getByLabel("Name").fill("Squat");
  await page.getByRole("button", { name: "Create and add" }).click();
  await page.evaluate(() => {
    const tauri = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string) => Promise<unknown> } })
      .__TAURI_INTERNALS__;
    tauri.invoke = () =>
      new Promise((_resolve, reject) => {
        setTimeout(() => {
          reject({ code: "STORAGE_FAILED", message: "raw", field: null });
        }, 100);
      });
  });
  await page.getByRole("button", { name: "Remove Squat" }).click();
  const question = page.getByRole("alertdialog");
  await question.getByRole("button", { name: "Delete" }).press("Enter");
  await expect(question.getByRole("button", { name: "Try again" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(question).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Remove Squat" })).toBeFocused();
});

test("saves a copy and finds it all here when opening it again", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Runs" }).click();
  const form = page.getByRole("form", { name: "Log a run" });
  await form.getByLabel("Time", { exact: true }).fill("25:00");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("list", { name: "Runs" }).getByRole("listitem")).toHaveCount(1);

  await page.getByRole("button", { name: "Data" }).click();
  const open = page.getByRole("button", { name: "Open a file…" });
  await open.press("Enter");
  await expect(open).toBeFocused();

  await page.getByRole("button", { name: "Save a copy of everything" }).press("Enter");
  const saved = page.getByRole("status");
  await expect(saved).toHaveText(
    "Saved 0 exercises, 0 sessions and 1 run or other activity to GymOs 2026-11-23.json.",
  );
  await expect(saved).toBeFocused();

  await open.press("Enter");
  const preview = page.getByRole("group", { name: /^GymOs 2026-11-23\.json, saved / });
  await expect(preview).toContainText("1 already here");
  await expect(preview).toContainText("There is nothing new to import.");
  await expect(preview.getByRole("button", { name: "Import" })).toHaveCount(0);
  await preview.getByRole("button", { name: "Close" }).press("Enter");
  await expect(open).toBeFocused();
});
