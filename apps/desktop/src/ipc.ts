/**
 * The typed IPC client: the only module that calls the generated bindings.
 *
 * - Every call settles to an `Outcome`, never a throw. A rejection that
 *   isn't an `IpcError` (Tauri refusing a malformed call, or an exception
 *   in the web view) becomes `INTERNAL`, so the UI always has a code.
 * - Every write belongs to an `Action`, which fixes its command ID when
 *   the user acts. A retry sends the same ID, so the engine applies the
 *   write at most once and returns the first outcome again (DD-15, S-7).
 */
import {
  commands,
  type EntryGuideDto,
  type ExerciseChangesDto,
  type ExerciseDto,
  type ExportedDto,
  type ImportPreviewDto,
  type IpcError,
  type NewExerciseDto,
  type NewSessionDto,
  type NewSetDto,
  type RunCursorDto,
  type RunPageDto,
  type RunValuesDto,
  type SessionChangesDto,
  type SessionCursorDto,
  type SessionDto,
  type SessionPageDto,
  type SessionSummaryDto,
  type SessionVerdictsDto,
  type StartupStatusDto,
  type TimestampDto,
} from "./bindings";
import { isErrorCode } from "./errors";

/** A settled IPC call. */
export type Outcome<T> = { ok: true; value: T } | { ok: false; error: IpcError };

type Result<T> = { status: "ok"; data: T } | { status: "error"; error: IpcError };

/** Whether `value` really is an error Rust sent, not just typed as one. */
function isIpcError(value: unknown): value is IpcError {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const { code, message, field } = value as Record<string, unknown>;
  return (
    isErrorCode(code) &&
    typeof message === "string" &&
    (field === null || typeof field === "string")
  );
}

/** Anything a call rejected with, as an error the UI can show. */
export function asIpcError(value: unknown): IpcError {
  return isIpcError(value) ? value : { code: "INTERNAL", message: "", field: null };
}

async function settle<T>(call: () => Promise<Result<T>>): Promise<Outcome<T>> {
  try {
    const result = await call();
    return result.status === "ok"
      ? { ok: true, value: result.data }
      : { ok: false, error: asIpcError(result.error) };
  } catch (thrown: unknown) {
    return { ok: false, error: asIpcError(thrown) };
  }
}

/** Reads: safe to repeat, so they take no command ID. */
export const reads = {
  startupStatus: (): Promise<Outcome<StartupStatusDto>> => settle(() => commands.startupStatus()),
  listExercises: (): Promise<Outcome<ExerciseDto[]>> => settle(() => commands.listExercises()),
  getSession: (session: string): Promise<Outcome<SessionDto>> =>
    settle(() => commands.getSession(session)),
  listSessions: (cursor: SessionCursorDto | null, limit: number): Promise<Outcome<SessionPageDto>> =>
    settle(() => commands.listSessions(cursor, limit)),
  sessionVerdicts: (session: string): Promise<Outcome<SessionVerdictsDto>> =>
    settle(() => commands.sessionVerdicts(session)),
  entryGuide: (session: string, entry: string): Promise<Outcome<EntryGuideDto>> =>
    settle(() => commands.entryGuide(session, entry)),
  listRuns: (cursor: RunCursorDto | null, limit: number): Promise<Outcome<RunPageDto>> =>
    settle(() => commands.listRuns(cursor, limit)),
  /** Every session in progress, which may be older than a finished one. */
  unfinishedSessions: (): Promise<Outcome<SessionSummaryDto[]>> => settle(() => commands.unfinishedSessions()),
};

/**
 * Opens a dialog for a file. `null` if the user cancels it. Nothing in the
 * database changes, so these take no command ID.
 */
export const files = {
  exportArchive: (): Promise<Outcome<ExportedDto | null>> => settle(() => commands.exportArchive()),
  previewImport: (): Promise<Outcome<ImportPreviewDto | null>> => settle(() => commands.previewImport()),
};

/** Writes: each takes the command ID of the action it belongs to. */
export const writes = {
  createExercise: (commandId: string, exercise: NewExerciseDto): Promise<Outcome<string>> =>
    settle(() => commands.createExercise(commandId, exercise)),
  startSession: (commandId: string, session: NewSessionDto): Promise<Outcome<string>> =>
    settle(() => commands.startSession(commandId, session)),
  addExercise: (commandId: string, session: string, exercise: string): Promise<Outcome<string>> =>
    settle(() => commands.addExercise(commandId, session, exercise)),
  logSet: (
    commandId: string,
    session: string,
    entry: string,
    set: NewSetDto,
  ): Promise<Outcome<string>> => settle(() => commands.logSet(commandId, session, entry, set)),
  setDeload: (commandId: string, session: string, deload: boolean): Promise<Outcome<null>> =>
    settle(() => commands.setDeload(commandId, session, deload)),
  /** Without `endedAt`, it ends now. Exercises without sets are removed. */
  finishSession: (commandId: string, session: string, endedAt: TimestampDto | null): Promise<Outcome<null>> =>
    settle(() => commands.finishSession(commandId, session, endedAt)),
  editSession: (commandId: string, session: string, changes: SessionChangesDto): Promise<Outcome<null>> =>
    settle(() => commands.editSession(commandId, session, changes)),
  editSet: (
    commandId: string,
    session: string,
    entry: string,
    set: string,
    values: NewSetDto,
  ): Promise<Outcome<null>> => settle(() => commands.editSet(commandId, session, entry, set, values)),
  deleteSet: (commandId: string, session: string, entry: string, set: string): Promise<Outcome<null>> =>
    settle(() => commands.deleteSet(commandId, session, entry, set)),
  removeExercise: (commandId: string, session: string, entry: string): Promise<Outcome<null>> =>
    settle(() => commands.removeExercise(commandId, session, entry)),
  deleteSession: (commandId: string, session: string): Promise<Outcome<null>> =>
    settle(() => commands.deleteSession(commandId, session)),
  updateExercise: (commandId: string, exercise: string, changes: ExerciseChangesDto): Promise<Outcome<null>> =>
    settle(() => commands.updateExercise(commandId, exercise, changes)),
  /** Without `startedAt`, the run just ended. */
  logRun: (commandId: string, startedAt: TimestampDto | null, run: RunValuesDto): Promise<Outcome<string>> =>
    settle(() => commands.logRun(commandId, startedAt, run)),
  editRun: (
    commandId: string,
    run: string,
    startedAt: TimestampDto,
    values: RunValuesDto,
  ): Promise<Outcome<null>> => settle(() => commands.editRun(commandId, run, startedAt, values)),
  deleteRun: (commandId: string, run: string): Promise<Outcome<null>> =>
    settle(() => commands.deleteRun(commandId, run)),
  /** `preview` is the number of the one the user confirmed. */
  importArchive: (commandId: string, preview: number): Promise<Outcome<null>> =>
    settle(() => commands.importArchive(commandId, preview)),
};

/**
 * One user action: a write with its command ID, fixed when the action is
 * created. `run` may be called again to retry; it always sends that ID.
 */
export interface Action<T> {
  readonly commandId: string;
  run(): Promise<Outcome<T>>;
}

/** A new action for `send`, with a fresh command ID. */
export function action<T>(send: (commandId: string) => Promise<Outcome<T>>): Action<T> {
  const commandId = crypto.randomUUID();
  return { commandId, run: () => send(commandId) };
}
