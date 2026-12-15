/** What a new set starts with (W-6, C-6), and that a set survives the edit form. */
import { describe, expect, it } from "vitest";

import type { BaselineDto, LoggedSetDto, NewSetDto } from "../bindings";
import { startingLoad, toDraft, toSet } from "./setDraft";

function logged(id: string, hundredths: number, changes: Partial<LoggedSetDto> = {}): LoggedSetDto {
  return {
    id,
    setType: "working",
    metrics: { mode: "weightReps", load: { hundredths, unit: "kg" }, reps: 8 },
    effort: null,
    note: null,
    ...changes,
  };
}

function lastTime(sets: LoggedSetDto[]): BaselineDto {
  return {
    session: "s",
    startedAt: { utcMs: 0, offsetMin: 0 },
    rule: { kind: "sameExercise" },
    entry: { id: "e", exercise: "x", mode: "weightReps", note: null, sets },
  };
}

describe("startingLoad", () => {
  it("is empty in pounds the first time", () => {
    expect(startingLoad([], null, null)).toEqual({ load: "", unit: "lb", previous: null });
  });

  it("is the next target's load, whatever came before", () => {
    const next = { load: { hundredths: 10_225, unit: "kg" }, reps: 6 } as const;
    const start = startingLoad([logged("a", 9_000)], lastTime([logged("old", 10_000)]), next);
    expect(start).toMatchObject({ load: "102.25", unit: "kg" });
    expect(start.previous).toContain("a");
  });

  it("is last time's first set that wasn't a warm-up", () => {
    const sets = [logged("w", 6_000, { setType: "warmup" }), logged("a", 10_250), logged("b", 9_000)];
    expect(startingLoad([], lastTime(sets), null)).toEqual({ load: "102.5", unit: "kg", previous: null });
  });

  it("is the previous set in this entry once there is one", () => {
    const start = startingLoad([logged("a", 10_000), logged("b", 11_000)], lastTime([logged("old", 9_000)]), null);
    expect(start).toMatchObject({ load: "110", unit: "kg" });
    expect(start.previous).toContain("b");
  });
});

describe("the edit form's fields", () => {
  it.each<Partial<NewSetDto>>([
    {},
    { effort: { scale: "rpe", halfPoints: 17 }, setType: "topSet" },
    { effort: { scale: "rir", reps: 0 }, note: "felt strong\nslept well" },
    { metrics: { mode: "weightReps", load: { hundredths: 22_505, unit: "lb" }, reps: 1 } },
  ])("give back exactly what was logged: %o", (changes) => {
    const set = logged("a", 10_000, changes);
    const draft = toDraft(set);
    expect(draft).not.toBeNull();
    const values = draft === null ? null : toSet(draft);
    expect({ id: set.id, ...(values as NewSetDto) }).toEqual(set);
  });

  it("don't exist for a mode without a form", () => {
    expect(toDraft(logged("a", 1, { metrics: { mode: "repsOnly", reps: 5 } }))).toBeNull();
  });
});
