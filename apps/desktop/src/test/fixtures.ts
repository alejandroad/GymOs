/**
 * Verdict fixtures shaped exactly as Rust sends them. Golden example A
 * (DD-13): bench 100 kg × 8, 8, 7 then 8, 9, 7 progresses on e1RM
 * (126.67 → 130.00 kg), +1 rep on set 2 (8 → 9) and volume (2300 → 2400).
 * The same numbers are asserted on the Rust side in
 * `apps/desktop/src-tauri/tests/handlers.rs`.
 */
import type { SessionVerdictsDto } from "../bindings";

export const BENCH_ID = "00000000-0000-7000-8000-00000000be01";

export function goldenAVerdicts(session: string): SessionVerdictsDto {
  return {
    session,
    tally: { progressed: 1, matched: 0, regressed: 0, insufficient: 0, deload: 0 },
    entries: [
      {
        entry: "00000000-0000-7000-8000-0000000e0002",
        exercise: BENCH_ID,
        baseline: {
          session: "00000000-0000-7000-8000-000000005e51",
          startedAt: { utcMs: 1_795_354_200_000, offsetMin: -360 },
          rule: { kind: "sameExercise" },
          entry: {
            id: "00000000-0000-7000-8000-0000000e0001",
            exercise: BENCH_ID,
            mode: "weightReps",
            note: null,
            sets: [],
          },
        },
        outcome: {
          kind: "verdict",
          verdict: "progressed",
          progressiveOverload: true,
          algorithmVersion: 1,
          skipped: [],
          signals: [
            { kind: "e1rm", direction: "up", before: "126.67", after: "130.00", unit: "kg" },
            {
              kind: "repsAtLoad",
              direction: "up",
              setNumber: 2,
              load: { value: "100", unit: "kg" },
              before: "8",
              after: "9",
            },
            { kind: "volumeLoad", direction: "up", before: "2300", after: "2400" },
          ],
        },
      },
    ],
  };
}
