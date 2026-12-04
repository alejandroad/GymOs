/**
 * A run as typed into a form, and its conversion to and from the values
 * Rust stores. Ranges are checked by Rust; only the form of a value is
 * checked here.
 */
import type {
  DistanceInputDto,
  DistanceUnitDto,
  EnvironmentDto,
  RunDto,
  RunValuesDto,
  TimestampDto,
} from "../bindings";
import { formatDuration, parseCount, parseDuration, parseLocalTime, parseHundredths, toLocalTime } from "../format";

/** The fields as typed. */
export interface RunDraft {
  readonly distance: string;
  readonly unit: DistanceUnitDto;
  readonly time: string;
  /** A `datetime-local` value; empty means the run just ended. */
  readonly started: string;
  readonly effort: string;
  readonly environment: EnvironmentDto | "";
  readonly title: string;
  readonly moving: string;
  readonly averageHeartRate: string;
  readonly maxHeartRate: string;
  readonly elevation: string;
  readonly energy: string;
  readonly note: string;
}

export function emptyRun(unit: DistanceUnitDto): RunDraft {
  return {
    distance: "",
    unit,
    time: "",
    started: "",
    effort: "",
    environment: "",
    title: "",
    moving: "",
    averageHeartRate: "",
    maxHeartRate: "",
    elevation: "",
    energy: "",
    note: "",
  };
}

/** A logged run as form fields, with its distance in `unit`. */
export function runDraft(run: RunDto, unit: DistanceUnitDto): RunDraft {
  const count = (n: number | null) => (n === null ? "" : String(n));
  return {
    distance: run.distance?.[unit].distance ?? "",
    unit,
    time: formatDuration(run.seconds),
    started: toLocalTime(run.startedAt),
    effort: count(run.effort),
    environment: run.environment ?? "",
    title: run.title ?? "",
    moving: run.movingSeconds === null ? "" : formatDuration(run.movingSeconds),
    averageHeartRate: count(run.averageHeartRate),
    maxHeartRate: count(run.maxHeartRate),
    elevation: count(run.elevationMetres),
    energy: count(run.energyKcal),
    note: run.note ?? "",
  };
}

/** What to send: when it started (`null` for "just ended") and the rest. */
export interface RunToSave {
  readonly startedAt: TimestampDto | null;
  readonly values: RunValuesDto;
}

/** A value that may be left empty: `null` if it is, `"invalid"` if it can't be read. */
function optional<T>(text: string, parse: (text: string) => T | null): T | null | "invalid" {
  return text.trim() === "" ? null : (parse(text) ?? "invalid");
}

/**
 * The run to save, or a sentence saying what to fix. `original` is the run
 * being corrected: a distance or start the user didn't touch is sent back
 * exactly as stored, so showing it in another unit never rounds it.
 */
export function toRun(draft: RunDraft, original: RunDto | null): RunToSave | string {
  const before = original === null ? null : runDraft(original, draft.unit);
  const distanceUntouched = before?.distance === draft.distance;

  const seconds = parseDuration(draft.time);
  if (seconds === null) {
    return "Enter the time as minutes and seconds, such as 25:30, or 1:45:00.";
  }
  const typed = optional(draft.distance, (text) => parseHundredths(text));
  if (typed === "invalid") {
    return "Enter the distance as a number, such as 3.1.";
  }
  let distance: DistanceInputDto | null = null;
  if (typed !== null) {
    distance =
      distanceUntouched && original?.distance
        ? { kind: "stored", millimetres: original.distance.millimetres }
        : { kind: "typed", hundredths: typed, unit: draft.unit };
  }
  const moving = optional(draft.moving, parseDuration);
  if (moving === "invalid") {
    return "Enter the moving time as minutes and seconds, such as 24:50.";
  }
  const effort = optional(draft.effort, parseCount);
  const averageHeartRate = optional(draft.averageHeartRate, parseCount);
  const maxHeartRate = optional(draft.maxHeartRate, parseCount);
  const elevationMetres = optional(draft.elevation, parseCount);
  const energyKcal = optional(draft.energy, parseCount);
  if (
    effort === "invalid" ||
    averageHeartRate === "invalid" ||
    maxHeartRate === "invalid" ||
    elevationMetres === "invalid" ||
    energyKcal === "invalid"
  ) {
    return "Enter heart rates, elevation gain and calories as whole numbers.";
  }
  let startedAt: TimestampDto | null;
  if (original !== null && before?.started === draft.started) {
    startedAt = original.startedAt;
  } else {
    const parsed = optional(draft.started, (text) => parseLocalTime(text, original?.startedAt ?? null));
    if (parsed === "invalid" || (parsed === null && original !== null)) {
      return "Enter when the run started.";
    }
    startedAt = parsed;
  }
  return {
    startedAt,
    values: {
      seconds,
      distance,
      environment: draft.environment === "" ? null : draft.environment,
      effort,
      title: draft.title.trim() === "" ? null : draft.title,
      movingSeconds: moving,
      elevationMetres,
      averageHeartRate,
      maxHeartRate,
      energyKcal,
      note: draft.note.trim() === "" ? null : draft.note,
    },
  };
}
