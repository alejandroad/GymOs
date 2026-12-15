/**
 * The budget of PROMPT-7 §6: a finished workout of 3 exercises × 3 sets is
 * repeated at its target in 11 actions (start, 9 sets, finish), and can be
 * repeated from the keyboard alone.
 */
import { expect, type Page, test } from "@playwright/test";

import { installFakeTauri } from "./fakeTauri";
import { seedWorkout } from "./seed";

const EXERCISES = ["Bench Press", "Overhead Press", "Triceps Pushdown"];

test.beforeEach(async ({ page }) => {
  await page.addInitScript(installFakeTauri);
  await seedWorkout(page, "Push day", 7, [
    { name: "Bench Press", load: 100, reps: [8, 8, 7] },
    { name: "Overhead Press", load: 60, reps: [8, 8, 8] },
    { name: "Triceps Pushdown", load: 30, reps: [7, 7, 6] },
  ]);
  await page.goto("/");
  await page.evaluate(() => {
    (window as unknown as { __gymosWrites: unknown[] }).__gymosWrites.length = 0;
  });
});

/** Every set of the new session hit its target, once. */
async function expectDone(page: Page) {
  await expect(page.getByRole("heading", { name: "Did you progress?" })).toBeFocused();
  for (const [exercise, sets] of [
    ["Bench Press", ["100 kg × 8", "100 kg × 8", "100 kg × 8"]],
    ["Overhead Press", ["62.5 kg × 6", "62.5 kg × 6", "62.5 kg × 6"]],
    ["Triceps Pushdown", ["30 kg × 8", "30 kg × 8", "30 kg × 7"]],
  ] as const) {
    const rows = page.getByRole("list", { name: `Sets of ${exercise}` }).getByRole("listitem");
    await expect(rows).toHaveCount(sets.length);
    await expect(rows).toContainText([...sets]);
  }
  const writes = await page.evaluate(() => (window as unknown as { __gymosWrites: [string, string][] }).__gymosWrites);
  expect(writes.map(([command]) => command)).toEqual([
    "start_session",
    ...Array.from({ length: 9 }, () => "log_set"),
    "finish_session",
  ]);
  expect(new Set(writes.map(([, id]) => id)).size).toBe(11);
}

test("repeats a 3 × 3 workout at its target in 11 clicks", async ({ page }) => {
  let actions = 0;
  const click = async (name: string | RegExp) => {
    actions += 1;
    await page.getByRole("button", { name }).first().click();
  };
  await click(/^Start again: Push day/);
  for (const exercise of EXERCISES) {
    for (const set of ["1", "2", "3"]) {
      await click(new RegExp(`^Log .*, set ${set} of ${exercise}$`));
    }
  }
  await click("Finish session");
  expect(actions).toBe(11);
  await expectDone(page);
});

test("repeats it from the keyboard alone, with one Enter per set", async ({ page }) => {
  const focusedName = () =>
    page.evaluate(() => document.activeElement?.getAttribute("aria-label") ?? document.activeElement?.textContent ?? "");
  /** Tabs to a button, as someone without a mouse would. */
  const tabTo = async (name: RegExp) => {
    for (let i = 0; i < 25 && !name.test(await focusedName()); i += 1) {
      await page.keyboard.press("Tab");
    }
    expect(await focusedName()).toMatch(name);
  };
  await tabTo(/^Start again: Push day/);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { level: 1, name: "Push day" })).toBeFocused();
  await tabTo(/^Log .*, set 1 of Bench Press$/);

  /* From here on, nothing but Enter. */
  for (const exercise of EXERCISES) {
    for (const set of ["1", "2", "3"]) {
      const button = page.getByRole("button", { name: new RegExp(`^Log .*, set ${set} of ${exercise}$`) });
      await expect(button).toBeFocused();
      await expect(button).toHaveAttribute("aria-disabled", "false");
      await page.keyboard.press("Enter");
    }
  }
  await expect(page.getByRole("button", { name: "Finish session" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expectDone(page);
});
