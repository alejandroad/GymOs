/**
 * What the user reads for each error code (DD-07).
 *
 * The UI switches on `code`, never on the message text from Rust, which is
 * a generic sentence for logs. `MESSAGES` must name every `ErrorCode`: a
 * code added in Rust fails `tsc` here until it has a message.
 */
import type { ErrorCode, IpcError } from "./bindings";

const MESSAGES = {
  INVALID_INPUT: "A value wasn't accepted.",
  EXERCISE_NOT_FOUND: "That exercise no longer exists.",
  SESSION_NOT_FOUND: "That session no longer exists.",
  ENTRY_NOT_FOUND: "That exercise isn't part of this session.",
  SET_NOT_FOUND: "That set was already deleted.",
  ENDS_BEFORE_START: "A session can't end before it starts. Check both times.",
  SESSION_NOT_FINISHED: "That session is still in progress, so it has no end to correct.",
  MODE_MISMATCH: "That set doesn't match how this exercise is tracked.",
  DUPLICATE_ENTRY: "That exercise entry is already in this session.",
  ACTIVITY_NOT_FOUND: "That run no longer exists.",
  MOVING_EXCEEDS_ELAPSED: "The moving time can't be longer than the total time.",
  MAX_HEART_RATE_BELOW_AVERAGE: "The maximum heart rate can't be lower than the average.",
  DETAIL_NOT_ALLOWED: "That detail doesn't fit this kind of activity.",
  ARCHIVE_INVALID: "That file isn't a valid GymOs archive, so nothing was imported.",
  ARCHIVE_TOO_NEW: "That file was saved by a newer version of GymOs. Update GymOs to import it.",
  ARCHIVE_TOO_LARGE: "A GymOs archive can't be larger than 64 MB.",
  ARCHIVE_CONFLICT: "Something in that file isn't the same as in GymOs, so nothing was imported. Open the file again to see what.",
  PREVIEW_OUTDATED: "Your data changed after this preview, so nothing was imported. Open the file again.",
  FILE_FAILED: "The file couldn't be read or written. Check that the folder is available, has space and lets you save there, then try again.",
  DATA_INCONSISTENT: "Some saved data doesn't fit together, so this can't be worked out.",
  DATA_CORRUPT: "Some saved data is damaged and can't be read. Restoring a backup may help.",
  STORAGE_FAILED: "Saving or reading your data failed. Try again.",
  SCHEMA_TOO_NEW: "This database was created by a newer version of GymOs.",
  STORE_UNAVAILABLE: "The database couldn't be opened.",
  INTERNAL: "Something went wrong inside GymOs. Try again.",
} as const satisfies Record<ErrorCode, string>;

/** Every error code, in the order Rust declares them. */
export const ERROR_CODES = Object.keys(MESSAGES) as ErrorCode[];

/** Whether `value` is one of the codes Rust sends. */
export function isErrorCode(value: unknown): value is ErrorCode {
  return typeof value === "string" && Object.hasOwn(MESSAGES, value);
}

/**
 * The words for the last part of an `INVALID_INPUT` field path. A `Map`,
 * not an object, so a field such as `toString` can't reach the prototype.
 */
const FIELD_LABELS: ReadonlyMap<string, string> = new Map([
  ["reps", "the reps"],
  ["load", "the load"],
  ["added", "the added load"],
  ["assistance", "the assistance"],
  ["halfPoints", "the RPE"],
  ["seconds", "the time"],
  ["millimetres", "the distance"],
  ["distance", "the distance"],
  ["movingSeconds", "the moving time"],
  ["elevationMetres", "the elevation gain"],
  ["averageHeartRate", "the average heart rate"],
  ["maxHeartRate", "the maximum heart rate"],
  ["energyKcal", "the calories"],
  ["perceivedEffort", "the effort"],
  ["name", "the name"],
  ["title", "the title"],
  ["note", "the note"],
  ["minReps", "the rep range"],
  ["maxReps", "the rep range"],
  ["increment", "the load step"],
  ["utcMs", "the date"],
  ["limit", "the page size"],
]);

/** The value an `INVALID_INPUT` points at, in words: `set.metrics.reps` is "the reps". */
export function fieldLabel(field: string): string {
  if (field.endsWith("effort.reps")) {
    return "the RIR";
  }
  const last = field.split(".").at(-1) ?? field;
  return FIELD_LABELS.get(last) ?? "a value";
}

/** Why Rust refuses a time itself, not just part of it: it hasn't happened yet. */
const FUTURE: ReadonlyMap<string, string> = new Map([
  ["startedAt", "The start can't be in the future."],
  ["endedAt", "The end can't be in the future."],
]);

/** The sentence to show for an error. */
export function errorMessage(error: IpcError): string {
  if (error.code === "INVALID_INPUT" && error.field !== null) {
    const future = FUTURE.get(error.field.split(".").at(-1) ?? "");
    return future ?? `Check ${fieldLabel(error.field)}: that value isn't accepted.`;
  }
  if (error.code === "ARCHIVE_INVALID" && error.field !== null) {
    return `${MESSAGES.ARCHIVE_INVALID} The problem is at ${error.field}.`;
  }
  return MESSAGES[error.code];
}
