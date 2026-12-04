/** Each signal kind as a sentence, using only the numbers Rust sent. */
import { describe, expect, it } from "vitest";

import type { SignalDto } from "../bindings";
import { baselineNote, signalSentence, skippedNote, tallySummary, verdictLabel } from "./sentences";

const kg = (value: string) => ({ value, unit: "kg" as const });

describe("signal sentences", () => {
  it.each<[SignalDto, string]>([
    [
      { kind: "e1rm", direction: "down", before: "130.00", after: "126.67", unit: "kg" },
      "Estimated 1RM down: 130.00 → 126.67 kg",
    ],
    [
      { kind: "loadStep", direction: "up", before: kg("100"), after: kg("102.5"), reps: "6" },
      "Load step: 100 kg → 102.5 kg, with 6 reps at the new load",
    ],
    [
      { kind: "loadAtReps", direction: "up", setNumber: 1, reps: "5", before: kg("100"), after: { value: "225", unit: "lb" } },
      "More load for 5 reps on working set 1 (100 kg → 225 lb)",
    ],
    [
      { kind: "repsAtLoad", direction: "down", setNumber: 3, load: kg("100"), before: "7", after: "6" },
      "Fewer reps at 100 kg on working set 3 (7 → 6)",
    ],
    [{ kind: "workingSets", direction: "up", before: "3", after: "4" }, "More working sets (3 → 4)"],
    [{ kind: "volumeLoad", direction: "down", before: "2400", after: "510.29" }, "Volume down: 2400 → 510.29 kg·reps"],
    [
      {
        kind: "effort",
        direction: "up",
        setNumber: 2,
        before: { scale: "rpe", value: "9" },
        after: { scale: "rir", value: "2" },
      },
      "Working set 2 felt easier (RPE 9 → RIR 2)",
    ],
  ])("%#: %j", (signal, sentence) => {
    expect(signalSentence(signal)).toBe(sentence);
  });

  it("explains skipped rules, verdicts, baselines and the tally", () => {
    expect(skippedNote("e1rmAboveRepCap")).toMatch(/above 12 reps/);
    expect(verdictLabel("insufficientData")).toBe("Nothing to compare yet");
    expect(baselineNote(null)).toMatch(/No earlier finished session/);
    expect(
      baselineNote({
        session: "s",
        startedAt: { utcMs: 0, offsetMin: 0 },
        rule: { kind: "sameTemplate", template: "t" },
        entry: { id: "e", exercise: "x", mode: "weightReps", note: null, sets: [] },
      }),
    ).toMatch(/^Compared with the last session from this template, on /);
    expect(tallySummary({ progressed: 4, matched: 1, regressed: 0, insufficient: 1, deload: 0 })).toBe(
      "4 progressed · 1 matched · 1 with nothing to compare",
    );
    expect(tallySummary({ progressed: 0, matched: 0, regressed: 0, insufficient: 0, deload: 0 })).toBe(
      "No exercises with a verdict.",
    );
  });
});
