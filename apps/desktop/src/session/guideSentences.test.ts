/** The words of a target and of a set's feedback (PROMPT-7 §5.2, §5.3). */
import { describe, expect, it } from "vitest";

import type { LoadDto, SetReasonDto, SetResultDto, TargetDto, TargetSetDto } from "../bindings";
import { feedbackLabel, targetReason } from "./guideSentences";

const kg = (value: number): LoadDto => ({ hundredths: Math.round(value * 100), unit: "kg" });

function hold(last: [number, number][], completesRange: boolean, maxReps = 8): TargetDto {
  return {
    kind: "hold",
    minReps: 6,
    maxReps,
    completesRange,
    version: 1,
    sets: last.map(([load, reps], index): TargetSetDto => {
      const moreReps = reps < maxReps;
      return {
        setNumber: index + 1,
        setType: "working",
        load: kg(load),
        reps: moreReps ? reps + 1 : reps,
        lastLoad: kg(load),
        lastReps: reps,
        moreReps,
        added: null,
      };
    }),
  };
}

function step(added: LoadDto[]): TargetDto {
  const [base] = hold([[100, 8]], true).sets;
  return {
    ...hold([], true),
    kind: "step",
    sets: base === undefined ? [] : added.map((load) => ({ ...base, reps: 6, moreReps: false, added: load })),
  };
}

describe("why a target is what it is", () => {
  it("names the sets that need a rep", () => {
    expect(targetReason(hold([[100, 8], [100, 8], [100, 7]], true), 3)).toBe(
      "Last time: 8, 8, 7 at 100 kg. One more rep on set 3 completes 6–\u20608.",
    );
    expect(targetReason(hold([[100, 7], [100, 6], [100, 5]], false), 3)).toBe(
      "Last time: 7, 6, 5 at 100 kg. One more rep on sets 1, 2 and 3, on the way to 8.",
    );
    /* Two loads: the numbers stand next to theirs in "Last time". */
    expect(targetReason(hold([[90, 8], [100, 6]], false), 2)).toBe("One more rep on set 2, on the way to 8.");
  });

  it("counts working sets when last time had others", () => {
    expect(targetReason(hold([[100, 7]], true), 2)).toBe(
      "Last time: 7 at 100 kg. One more rep on working set 1 completes 6–\u20608.",
    );
  });

  it("says what a step adds, once per unit", () => {
    expect(targetReason(step([kg(2.5), kg(2.5)]), 2)).toBe("All sets reached 8. Add 2.5 kg and aim for 6.");
    expect(targetReason(step([kg(2.25)]), 1)).toBe("Last time's set reached 8. Add 2.25 kg and aim for 6.");
    expect(targetReason(step([kg(2.25), { hundredths: 500, unit: "lb" }]), 2)).toContain("Add 2.25 kg or 5 lb and");
  });
});

describe("how a set compares", () => {
  const text = (value: string, unit: "kg" | "lb" = "kg") => ({ value, unit });
  const rpe = (value: string) => ({ scale: "rpe", value }) as const;
  it.each<[SetResultDto, SetReasonDto, string]>([
    ["beat", { kind: "reps", before: 8, after: 9, change: 1 }, "Beat: +1 rep"],
    ["below", { kind: "reps", before: 8, after: 6, change: 2 }, "Below: 2 reps fewer"],
    ["beat", { kind: "load", before: text("100"), after: text("102.5"), change: text("2.5") }, "Beat: +2.5 kg, same reps"],
    ["below", { kind: "load", before: text("100"), after: text("95"), change: text("5") }, "Below: 5 kg less, same reps"],
    ["beat", { kind: "load", before: text("100"), after: text("230", "lb"), change: null }, "Beat: 230 lb, last time 100 kg"],
    ["matched", { kind: "same" }, "Matched"],
    ["beat", { kind: "effort", before: rpe("9"), after: rpe("8") }, "Beat: felt easier (RPE 9 → RPE 8)"],
    ["below", { kind: "effort", before: rpe("8"), after: rpe("9") }, "Below: felt harder (RPE 8 → RPE 9)"],
    ["matched", { kind: "effort", before: rpe("8"), after: rpe("8") }, "Matched"],
    ["beat", { kind: "loadStep", before: text("100"), after: text("102.5") }, "Beat: new top load (100 kg → 102.5 kg)"],
    ["below", { kind: "e1rm", before: "126.67", after: "120.00", unit: "kg" }, "Below: estimated 1RM 126.67 → 120.00 kg"],
    ["matched", { kind: "e1rm", before: "114.00", after: "114.00", unit: "kg" }, "Matched: same estimated 1RM"],
    ["beat", { kind: "stepTarget", load: text("92.5"), reps: 6 }, "Beat: reached the target of 92.5 kg × 6"],
    ["incomparable", { kind: "aboveRepCap" }, "Can't compare: no estimated 1RM over 12 reps, counting reps in reserve"],
    ["beat", { kind: "e1rm", before: "126.67", after: "126.67", unit: "kg" }, "Beat: estimated 1RM very slightly higher (126.67 kg)"],
  ])("%s by %o", (result, reason, sentence) => {
    expect(feedbackLabel({ set: "s", result, reason })).toBe(sentence);
    expect(sentence).not.toContain("!");
  });
});
