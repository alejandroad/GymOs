/**
 * Showing and reading entered values: loads, efforts, sets and dates.
 *
 * Only values the user entered are formatted here, exactly, from their
 * integers. Derived numbers (e1RM, volume) arrive already formatted from
 * Rust, and the UI never recomputes them (DD-13, PROMPT-4 §6.4).
 */
import type {
  EffortDto,
  LoadDto,
  SetMetricsDto,
  SetTypeDto,
  TimestampDto,
  TrackingModeDto,
  WeightUnitDto,
} from "./bindings";

/** Hundredths as a decimal with trailing zeros dropped: 10250 is "102.5". */
export function hundredths(value: number): string {
  const whole = Math.trunc(value / 100);
  const fraction = value % 100;
  if (fraction === 0) {
    return String(whole);
  }
  const digits = String(fraction).padStart(2, "0");
  return `${String(whole)}.${digits.endsWith("0") ? digits.slice(0, 1) : digits}`;
}

/**
 * A chart point from Rust, which sends every plotted value as an exact
 * integer in hundredths of its display unit (`plotKg`, `plotKm`, …). This is
 * the one place it becomes a number to draw; never format it for reading,
 * use the text Rust sent alongside it.
 */
export function plotValue(hundredthsOfUnit: number): number {
  return hundredthsOfUnit / 100;
}

/** Millimetres as metres, exactly, trailing zeros dropped: 40500 is "40.5". */
function metres(millimetres: number): string {
  const whole = Math.trunc(millimetres / 1000);
  const fraction = String(millimetres % 1000).padStart(3, "0").replace(/0+$/, "");
  return fraction === "" ? String(whole) : `${String(whole)}.${fraction}`;
}

/** "102.5 kg". */
export function formatLoad(load: LoadDto): string {
  return `${hundredths(load.hundredths)} ${load.unit}`;
}

/**
 * Reads a number typed by the user as hundredths, exactly: "102.5" is
 * 10250. Up to two decimals, with a dot or a comma. `null` if it isn't a
 * number of that form; the range is checked by Rust.
 */
export function parseHundredths(text: string): number | null {
  const match = /^(\d{1,7})(?:[.,](\d{1,2}))?$/.exec(text.trim());
  if (match === null) {
    return null;
  }
  return Number(match[1]) * 100 + Number((match[2] ?? "").padEnd(2, "0"));
}

/** Reads a load typed by the user: "102.5" in kg is 10250 hundredths. */
export function parseLoad(text: string, unit: WeightUnitDto): LoadDto | null {
  const value = parseHundredths(text);
  return value === null ? null : { hundredths: value, unit };
}

/** Seconds as a clock reads them: 1530 is "25:30", 6300 is "1:45:00". */
export function formatDuration(seconds: number): string {
  const pad = (n: number) => String(n).padStart(2, "0");
  const minutes = Math.trunc(seconds / 60);
  const rest = pad(seconds % 60);
  return minutes < 60
    ? `${String(minutes)}:${rest}`
    : `${String(Math.trunc(minutes / 60))}:${pad(minutes % 60)}:${rest}`;
}

/**
 * Reads a time typed by the user, in seconds: "25:30", "1:45:00", or whole
 * minutes such as "30". `null` if it isn't one.
 */
export function parseDuration(text: string): number | null {
  const minutes = parseCount(text);
  if (minutes !== null) {
    return minutes * 60;
  }
  const match = /^(?:(\d{1,3}):([0-5]\d)|(\d{1,4})):([0-5]\d)$/.exec(text.trim());
  if (match === null) {
    return null;
  }
  return Number(match[1] ?? 0) * 3600 + Number(match[2] ?? match[3]) * 60 + Number(match[4]);
}

/** A whole number typed by the user, or `null`. The range is checked by Rust. */
export function parseCount(text: string): number | null {
  return /^\d{1,7}$/.test(text.trim()) ? Number(text.trim()) : null;
}

/** "RPE 8.5" or "RIR 2". */
export function formatEffort(effort: EffortDto): string {
  switch (effort.scale) {
    case "rpe":
      return `RPE ${hundredths(effort.halfPoints * 50)}`;
    case "rir":
      return `RIR ${String(effort.reps)}`;
  }
}

/** "1 set", "3 sets". */
export function counted(count: number, one: string): string {
  return `${String(count)} ${one}${count === 1 ? "" : "s"}`;
}

/** One set's measurements: "100 kg × 8", "60 s plank", … */
export function formatMetrics(metrics: SetMetricsDto): string {
  switch (metrics.mode) {
    case "weightReps":
      return `${formatLoad(metrics.load)} × ${String(metrics.reps)}`;
    case "bodyweightReps":
    case "repsOnly":
      return `${String(metrics.reps)} reps`;
    case "weightedBodyweight":
      return `+${formatLoad(metrics.added)} × ${String(metrics.reps)}`;
    case "assistedBodyweight":
      return `−${formatLoad(metrics.assistance)} × ${String(metrics.reps)}`;
    case "duration":
      return metrics.load === null
        ? `${String(metrics.seconds)} s`
        : `${String(metrics.seconds)} s with ${formatLoad(metrics.load)}`;
    case "distanceLoad":
      return `${metres(metrics.millimetres)} m with ${formatLoad(metrics.load)}`;
    case "timeReps":
      return `${String(metrics.reps)} reps in ${String(metrics.seconds)} s`;
  }
}

const SET_TYPES: Record<SetTypeDto, string> = {
  warmup: "Warm-up",
  working: "Working",
  drop: "Drop",
  failure: "Failure",
  topSet: "Top set",
  backoff: "Back-off",
};

/** "Top set". */
export function setTypeLabel(setType: SetTypeDto): string {
  return SET_TYPES[setType];
}

const MODES: Record<TrackingModeDto, string> = {
  weightReps: "Weight × reps",
  bodyweightReps: "Bodyweight reps",
  weightedBodyweight: "Weighted bodyweight",
  assistedBodyweight: "Assisted bodyweight",
  duration: "Timed hold",
  distanceLoad: "Loaded carry",
  repsOnly: "Reps only",
  timeReps: "Reps in a time window",
};

/** "Weight × reps". */
export function modeLabel(mode: TrackingModeDto): string {
  return MODES[mode];
}

const DATE = new Intl.DateTimeFormat(undefined, {
  timeZone: "UTC",
  weekday: "short",
  day: "numeric",
  month: "short",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
});

const DAY = new Intl.DateTimeFormat(undefined, {
  timeZone: "UTC",
  weekday: "short",
  day: "numeric",
  month: "short",
  year: "numeric",
});

/** Which day something happened, on the user's clock then: see `formatWhen`. */
export function formatDay(at: TimestampDto): string {
  return DAY.format(new Date(at.utcMs + at.offsetMin * 60_000));
}

/**
 * When something happened, on the clock the user had then (DD-04): the
 * UTC instant shifted by its recorded offset, shown as UTC, so Monday's
 * session stays Monday wherever the computer is now.
 */
export function formatWhen(at: TimestampDto): string {
  return DATE.format(new Date(at.utcMs + at.offsetMin * 60_000));
}

/** A moment as a `datetime-local` value, on the clock the user had then. */
export function toLocalTime(at: TimestampDto): string {
  return new Date(at.utcMs + at.offsetMin * 60_000).toISOString().slice(0, 16);
}

/** Minutes east of UTC on this computer's clock at a given moment. */
function offsetHere(at: Date): number {
  return -at.getTimezoneOffset();
}

/**
 * Reads a `datetime-local` value on this computer's clock, with the offset
 * of that date, so it is right across a daylight-saving change. If it
 * corrects a moment recorded in another time zone, it stays in that zone.
 * `null` if it isn't a date and time.
 */
export function parseLocalTime(text: string, corrects: TimestampDto | null): TimestampDto | null {
  const wall = Date.parse(`${text}Z`);
  if (Number.isNaN(wall)) {
    return null;
  }
  /* Without a "Z", a date and time is read on this computer's clock. */
  let offset = offsetHere(new Date(text));
  if (corrects !== null) {
    const elsewhere = corrects.offsetMin !== offsetHere(new Date(corrects.utcMs));
    /* When clocks go back, an hour happens twice: stay in the same one. */
    const alsoHere = offsetHere(new Date(wall - corrects.offsetMin * 60_000)) === corrects.offsetMin;
    if (elsewhere || alsoHere) {
      offset = corrects.offsetMin;
    }
  }
  return { utcMs: wall - offset * 60_000, offsetMin: offset };
}
