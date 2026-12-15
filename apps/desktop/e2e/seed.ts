/** Workouts already done, written through the fake commands, not the UI. */
import type { Page } from "@playwright/test";

export interface SeedExercise {
  readonly name: string;
  /** Kilograms, and the reps of each set. */
  readonly load: number;
  readonly reps: readonly number[];
  /** `false` for an exercise without a progression scheme. */
  readonly scheme?: boolean;
}

/** One finished workout, this many days ago. Call it after installing the fake and before `page.goto`. */
export async function seedWorkout(
  page: Page,
  title: string,
  daysAgo: number,
  exercises: readonly SeedExercise[],
): Promise<void> {
  await page.addInitScript(
    async ({ title, daysAgo, exercises }) => {
      const { invoke } = (
        window as unknown as {
          __TAURI_INTERNALS__: { invoke: (cmd: string, args: Record<string, unknown>) => Promise<string> };
        }
      ).__TAURI_INTERNALS__;
      const run = (cmd: string, args: Record<string, unknown>) =>
        invoke(cmd, { commandId: crypto.randomUUID(), ...args });
      const kg = (value: number) => ({ hundredths: value * 100, unit: "kg" });
      const startedAt = {
        utcMs: Date.now() - daysAgo * 86_400_000,
        offsetMin: -new Date().getTimezoneOffset(),
      };
      const session = await run("start_session", { session: { title, startedAt, repeat: null } });
      for (const { name, load, reps, scheme = true } of exercises) {
        const exercise = await run("create_exercise", {
          exercise: {
            name,
            mode: "weightReps",
            scheme: scheme ? { minReps: 6, maxReps: 8, increment: kg(2.5) } : null,
          },
        });
        const entry = await run("add_exercise", { session, exercise });
        for (const count of reps) {
          const metrics = { mode: "weightReps", load: kg(load), reps: count };
          await run("log_set", { session, entry, set: { setType: "working", metrics, effort: null, note: null } });
        }
      }
      const endedAt = { ...startedAt, utcMs: startedAt.utcMs + 3_600_000 };
      await run("finish_session", { session, endedAt });
    },
    { title, daysAgo, exercises },
  );
}
