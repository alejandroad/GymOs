/**
 * A weight × reps set as typed into a form, and its conversion to and from
 * the values Rust stores. Ranges are checked by Rust; only the form of a
 * number is checked here.
 */
import type {
  BaselineDto,
  EffortDto,
  LoadDto,
  LoggedSetDto,
  NextTargetDto,
  NewSetDto,
  SetTypeDto,
  WeightUnitDto,
} from "../bindings";
import { hundredths, parseCount, parseLoad } from "../format";

export type EffortScale = "none" | "rpe" | "rir";

/** The fields as typed. */
export interface SetDraft {
  readonly load: string;
  readonly unit: WeightUnitDto;
  readonly reps: string;
  readonly setType: SetTypeDto;
  readonly scale: EffortScale;
  readonly effort: string;
  readonly note: string;
}

/** A blank set: pounds unless something says otherwise (product D10). */
export const EMPTY_SET: SetDraft = {
  load: "",
  unit: "lb",
  reps: "",
  setType: "working",
  scale: "none",
  effort: "",
  note: "",
};

/** "8.5" as RPE half-points (17), exactly; `null` unless whole or .5. */
function parseRpe(text: string): number | null {
  const match = /^(\d{1,2})(?:[.,](0|5))?$/.exec(text.trim());
  if (match === null) {
    return null;
  }
  return Number(match[1]) * 2 + (match[2] === "5" ? 1 : 0);
}

/** No value is no rating, so RPE can stay selected for sets nobody rated. */
function parseEffort(scale: EffortScale, text: string): EffortDto | null | "invalid" {
  if (text.trim() === "") {
    return null;
  }
  switch (scale) {
    case "none":
      return null;
    case "rpe": {
      const halfPoints = parseRpe(text);
      return halfPoints === null ? "invalid" : { scale: "rpe", halfPoints };
    }
    case "rir": {
      const reps = parseCount(text);
      return reps === null ? "invalid" : { scale: "rir", reps };
    }
  }
}

/** The set's complete values, or a sentence saying what to fix. */
export function toSet(draft: SetDraft): NewSetDto | string {
  const load = parseLoad(draft.load, draft.unit);
  if (load === null) {
    return "Enter the load as a number, such as 102.5.";
  }
  const reps = parseCount(draft.reps);
  if (reps === null) {
    return "Enter the reps as a whole number.";
  }
  const effort = parseEffort(draft.scale, draft.effort);
  if (effort === "invalid") {
    return draft.scale === "rpe" ? "Enter RPE in half steps, such as 8 or 8.5." : "Enter RIR as a whole number.";
  }
  return {
    setType: draft.setType,
    metrics: { mode: "weightReps", load, reps },
    effort,
    note: draft.note.trim() === "" ? null : draft.note,
  };
}

function effortText(effort: EffortDto): string {
  return effort.scale === "rpe" ? hundredths(effort.halfPoints * 50) : String(effort.reps);
}

/** A logged set as form fields, or `null` for a mode without a form yet. */
export function toDraft(set: LoggedSetDto): SetDraft | null {
  if (set.metrics.mode !== "weightReps") {
    return null;
  }
  return {
    load: hundredths(set.metrics.load.hundredths),
    unit: set.metrics.load.unit,
    reps: String(set.metrics.reps),
    setType: set.setType,
    scale: set.effort?.scale ?? "none",
    effort: set.effort === null ? "" : effortText(set.effort),
    note: set.note ?? "",
  };
}

/** The load a new set starts with (W-6), and which set in this entry it came from. */
export interface StartingLoad {
  readonly load: string;
  readonly unit: WeightUnitDto;
  /** Changes when the entry's last set does; `null` while the entry is empty. */
  readonly previous: string | null;
}

function loadOf(set: LoggedSetDto | undefined): LoadDto | null {
  return set?.metrics.mode === "weightReps" ? set.metrics.load : null;
}

/**
 * The next target's load (W-6), else that of the previous set in this entry,
 * else of last time's first set that isn't a warm-up, else empty in pounds
 * (C-6). Never the reps: a set must not be logged with reps nobody did.
 */
export function startingLoad(
  sets: readonly LoggedSetDto[],
  lastTime: BaselineDto | null,
  next: NextTargetDto | null,
): StartingLoad {
  const last = sets.at(-1);
  const previous = loadOf(last);
  const start = next?.load ?? previous ?? loadOf(lastTime?.entry.sets.find((set) => set.setType !== "warmup"));
  return {
    load: start === null ? EMPTY_SET.load : hundredths(start.hundredths),
    unit: start?.unit ?? EMPTY_SET.unit,
    previous:
      last === undefined || previous === null ? null : `${last.id} ${String(previous.hundredths)} ${previous.unit}`,
  };
}
