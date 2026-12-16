/**
 * A small in-memory stand-in for the Rust commands, installed through the
 * generated `mockCommands` (IPC mocked, DD-09). It keeps sessions and sets
 * so the UI can be driven through a whole flow, records every command ID
 * it receives, and returns a fixed verdict fixture: the engine's rules are
 * tested in Rust, not here.
 */
import {
  type EntryGuideDto,
  type ExerciseDto,
  type IpcError,
  type MockCommandHandlers,
  type RunDto,
  type RunValuesDto,
  type SessionDto,
  type SessionSummaryDto,
  type SessionVerdictsDto,
  type StartupStatusDto,
  mockCommands,
} from "../bindings";
import { BENCH_ID, goldenAVerdicts } from "./fixtures";

export interface FakeBackend {
  readonly exercises: ExerciseDto[];
  readonly sessions: Map<string, SessionDto>;
  readonly runs: RunDto[];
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

/** The guide of an exercise done for the first time. */
export function noGuide(entry: string): EntryGuideDto {
  return {
    entry,
    baseline: null,
    hasScheme: false,
    target: null,
    next: { topSet: null, working: null, failure: null },
    feedback: [],
    medals: [],
  };
}

/** An `IpcError` as Rust sends it; the UI must never show its message. */
export function rustError(code: IpcError["code"], field: string | null = null): IpcError {
  return { code, message: `RAW RUST MESSAGE for ${code}`, field };
}

/**
 * A run as Rust would return it. The texts are placeholders: the real ones
 * are formatted and tested in Rust (`tests/runs.rs`).
 */
function storedRun(id: string, startedAt: RunDto["startedAt"], values: RunValuesDto): RunDto {
  const { distance, ...rest } = values;
  return {
    ...rest,
    id,
    startedAt,
    distance: distance && {
      millimetres: distance.kind === "stored" ? distance.millimetres : distance.hundredths * 10_000,
      km: { distance: "5", pace: "5:00" },
      mi: { distance: "3.11", pace: "8:03" },
    },
  };
}

/**
 * Installs the fake. `overrides` replace single handlers, for failures.
 */
export function installFakeBackend(overrides: Partial<MockCommandHandlers> = {}): FakeBackend {
  const backend: FakeBackend = {
    exercises: [BENCH],
    sessions: new Map(),
    runs: [],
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

  const entryOf = (id: string, entry: string) => {
    const found = session(id).entries.find((e) => e.id === entry);
    if (found === undefined) {
      throw rustError("ENTRY_NOT_FOUND");
    }
    return found;
  };
  const setIndex = (id: string, entry: string, set: string): number => {
    const index = entryOf(id, entry).sets.findIndex((s) => s.id === set);
    if (index === -1) {
      throw rustError("SET_NOT_FOUND");
    }
    return index;
  };

  /** Every session as the lists show it, newest first. */
  const summaries = (): SessionSummaryDto[] =>
    [...backend.sessions.values()]
      .map(({ entries, id, startedAt, endedAt, template, deload, title }) => ({
        id,
        startedAt,
        endedAt,
        template,
        deload,
        title,
        exercises: entries.map((e) => e.exercise),
        sets: entries.reduce((total, e) => total + e.sets.length, 0),
      }))
      .sort((a, b) => b.startedAt.utcMs - a.startedAt.utcMs);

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
      const repeated = draft.repeat === null ? null : session(draft.repeat);
      backend.sessions.set(id, {
        id,
        startedAt: draft.startedAt ?? { utcMs: Date.now(), offsetMin: AT.offsetMin },
        endedAt: null,
        title: draft.title ?? repeated?.title ?? null,
        note: null,
        template: null,
        deload: false,
        source: { kind: "manual" },
        entries: (repeated?.entries ?? []).map((e) => ({ ...e, id: nextId(), note: null, sets: [] })),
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
      const target = entryOf(id, entry);
      const setId = nextId();
      target.sets.push({ id: setId, ...set });
      return setId;
    },
    setDeload: ({ commandId, session: id, deload }) => {
      backend.writes.push(["set_deload", commandId]);
      session(id).deload = deload;
      return null;
    },
    finishSession: ({ commandId, session: id, endedAt }) => {
      backend.writes.push(["finish_session", commandId]);
      const target = session(id);
      target.endedAt = endedAt ?? { utcMs: Date.now(), offsetMin: AT.offsetMin };
      target.entries = target.entries.filter((e) => e.sets.length > 0 || e.note !== null);
      return null;
    },
    editSession: ({ commandId, session: id, changes }) => {
      backend.writes.push(["edit_session", commandId]);
      const target = session(id);
      Object.assign(target, changes, { endedAt: changes.endedAt ?? target.endedAt });
      return null;
    },
    getSession: ({ session: id }) => structuredClone(session(id)),
    listSessions: () => ({ sessions: summaries(), next: null }),
    unfinishedSessions: () => summaries().filter((s) => s.endedAt === null),
    sessionVerdicts: ({ session: id }) => ({ ...backend.verdicts, session: id }),
    entryGuide: ({ entry }) => noGuide(entry),
    editSet: ({ commandId, session: id, entry, set, values }) => {
      backend.writes.push(["edit_set", commandId]);
      entryOf(id, entry).sets[setIndex(id, entry, set)] = { id: set, ...values };
      return null;
    },
    deleteSet: ({ commandId, session: id, entry, set }) => {
      backend.writes.push(["delete_set", commandId]);
      entryOf(id, entry).sets.splice(setIndex(id, entry, set), 1);
      return null;
    },
    removeExercise: ({ commandId, session: id, entry }) => {
      backend.writes.push(["remove_exercise", commandId]);
      const target = session(id);
      target.entries = target.entries.filter((e) => e !== entryOf(id, entry));
      return null;
    },
    deleteSession: ({ commandId, session: id }) => {
      backend.writes.push(["delete_session", commandId]);
      backend.sessions.delete(session(id).id);
      return null;
    },
    updateExercise: ({ commandId, exercise, changes }) => {
      backend.writes.push(["update_exercise", commandId]);
      const target = backend.exercises.find((e) => e.id === exercise);
      if (target === undefined) {
        throw rustError("EXERCISE_NOT_FOUND");
      }
      Object.assign(target, changes);
      return null;
    },
    listRuns: () => ({ runs: structuredClone(backend.runs), next: null }),
    logRun: ({ commandId, startedAt, run }) => {
      backend.writes.push(["log_run", commandId]);
      const id = nextId();
      backend.runs.unshift(storedRun(id, startedAt ?? AT, run));
      return id;
    },
    editRun: ({ commandId, run, startedAt, values }) => {
      backend.writes.push(["edit_run", commandId]);
      const index = backend.runs.findIndex((r) => r.id === run);
      backend.runs[index] = storedRun(run, startedAt, values);
      return null;
    },
    deleteRun: ({ commandId, run }) => {
      backend.writes.push(["delete_run", commandId]);
      backend.runs.splice(
        backend.runs.findIndex((r) => r.id === run),
        1,
      );
      return null;
    },
    exportArchive: () => ({
      file: "GymOs 2026-11-23.json",
      exercises: backend.exercises.length,
      sessions: backend.sessions.size,
      activities: backend.runs.length,
    }),
    previewImport: () => null,
    importArchive: ({ commandId }) => {
      backend.writes.push(["import_archive", commandId]);
      return null;
    },
    ...overrides,
  });
  return backend;
}
