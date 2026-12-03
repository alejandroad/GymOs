/**
 * A small in-memory stand-in for the Rust commands, installed through the
 * generated `mockCommands` (IPC mocked, DD-09). It keeps sessions and sets
 * so the UI can be driven through a whole flow, records every command ID
 * it receives, and returns a fixed verdict fixture: the engine's rules are
 * tested in Rust, not here.
 */
import {
  type ExerciseDto,
  type IpcError,
  type MockCommandHandlers,
  type SessionDto,
  type SessionVerdictsDto,
  type StartupStatusDto,
  mockCommands,
} from "../bindings";
import { BENCH_ID, goldenAVerdicts } from "./fixtures";

export interface FakeBackend {
  readonly exercises: ExerciseDto[];
  readonly sessions: Map<string, SessionDto>;
  /** Every `[command, commandId]` a write received, in order. */
  readonly writes: [string, string][];
  verdicts: SessionVerdictsDto;
  status: StartupStatusDto;
}

export const BENCH: ExerciseDto = {
  id: BENCH_ID,
  name: "Bench Press",
  mode: "weightReps",
  scheme: null,
};

export const AT = { utcMs: 1_795_440_600_000, offsetMin: -360 } as const;

/** An `IpcError` as Rust sends it; the UI must never show its message. */
export function rustError(code: IpcError["code"], field: string | null = null): IpcError {
  return { code, message: `RAW RUST MESSAGE for ${code}`, field };
}

/**
 * Installs the fake. `overrides` replace single handlers, for failures.
 */
export function installFakeBackend(overrides: Partial<MockCommandHandlers> = {}): FakeBackend {
  const backend: FakeBackend = {
    exercises: [BENCH],
    sessions: new Map(),
    writes: [],
    verdicts: goldenAVerdicts(""),
    status: { state: "ready", database: "/tmp/gymos.db" },
  };
  let ids = 0;
  const nextId = () => {
    ids += 1;
    return `00000000-0000-7000-8000-${String(ids).padStart(12, "0")}`;
  };
  const session = (id: string): SessionDto => {
    const found = backend.sessions.get(id);
    if (found === undefined) {
      throw rustError("SESSION_NOT_FOUND");
    }
    return found;
  };

  /* Replies are cloned, as IPC's JSON would: the app never shares our objects. */
  mockCommands({
    startupStatus: () => structuredClone(backend.status),
    listExercises: () => structuredClone(backend.exercises),
    createExercise: ({ commandId, exercise }) => {
      backend.writes.push(["create_exercise", commandId]);
      const created: ExerciseDto = { id: nextId(), ...exercise };
      backend.exercises.push(created);
      return created.id;
    },
    startSession: ({ commandId, session: draft }) => {
      backend.writes.push(["start_session", commandId]);
      const id = nextId();
      backend.sessions.set(id, {
        id,
        startedAt: AT,
        endedAt: null,
        title: draft.title,
        note: null,
        template: null,
        deload: false,
        source: { kind: "manual" },
        entries: [],
      });
      return id;
    },
    addExercise: ({ commandId, session: id, exercise }) => {
      backend.writes.push(["add_exercise", commandId]);
      const entry = nextId();
      session(id).entries.push({ id: entry, exercise, mode: "weightReps", note: null, sets: [] });
      return entry;
    },
    logSet: ({ commandId, session: id, entry, set }) => {
      backend.writes.push(["log_set", commandId]);
      const target = session(id).entries.find((e) => e.id === entry);
      if (target === undefined) {
        throw rustError("ENTRY_NOT_FOUND");
      }
      const setId = nextId();
      target.sets.push({ id: setId, ...set });
      return setId;
    },
    setDeload: ({ commandId, session: id, deload }) => {
      backend.writes.push(["set_deload", commandId]);
      session(id).deload = deload;
      return null;
    },
    finishSession: ({ commandId, session: id }) => {
      backend.writes.push(["finish_session", commandId]);
      session(id).endedAt = { utcMs: AT.utcMs + 3_600_000, offsetMin: AT.offsetMin };
      return null;
    },
    getSession: ({ session: id }) => structuredClone(session(id)),
    listSessions: () => ({
      sessions: [...backend.sessions.values()].map((s) => ({
        id: s.id,
        startedAt: s.startedAt,
        endedAt: s.endedAt,
        template: s.template,
        deload: s.deload,
      })),
      next: null,
    }),
    sessionVerdicts: ({ session: id }) => ({ ...backend.verdicts, session: id }),
    ...overrides,
  });
  return backend;
}
