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
  type ExerciseDto,
  type IpcError,
  type NewExerciseDto,
  type NewSessionDto,
  type NewSetDto,
  type SessionCursorDto,
  type SessionDto,
  type SessionPageDto,
  type SessionVerdictsDto,
  type StartupStatusDto,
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
  finishSession: (commandId: string, session: string): Promise<Outcome<null>> =>
    settle(() => commands.finishSession(commandId, session)),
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
