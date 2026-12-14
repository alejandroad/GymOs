/**
 * An in-memory stand-in for the Rust commands, for Playwright. It runs in
 * the page before the app loads (`page.addInitScript`), so it must be self
 * contained: Playwright serializes the function, without its imports.
 *
 * It installs `window.__TAURI_INTERNALS__.invoke`, the one hook
 * `@tauri-apps/api` calls, and records every write's command ID in
 * `window.__gymosWrites`. The verdict is a fixed golden-example-A fixture;
 * the rules themselves are tested in Rust.
 */
export function installFakeTauri(): void {
  type Json = Record<string, unknown>;
  interface FakeSet extends Json {
    id: string;
  }
  interface FakeEntry extends Json {
    id: string;
    exercise: string;
    sets: FakeSet[];
  }
  interface FakeSession extends Json {
    id: string;
    entries: FakeEntry[];
    endedAt: Json | null;
    deload: boolean;
  }

  const at = { utcMs: 1_795_440_600_000, offsetMin: -360 };
  const exercises: Json[] = [];
  const sessions = new Map<string, FakeSession>();
  const runs: Json[] = [];
  const writes: [string, string][] = [];
  let exported: { exercises: number; sessions: number; activities: number } | null = null;
  let counter = 0;
  const nextId = (): string => {
    counter += 1;
    return `00000000-0000-7000-8000-${String(counter).padStart(12, "0")}`;
  };
  const notFound = (code: string) => ({ code, message: "raw", field: null });
  const find = (id: unknown): FakeSession => {
    const session = sessions.get(String(id));
    if (session === undefined) {
      throw notFound("SESSION_NOT_FOUND");
    }
    return session;
  };

  const entryOf = (args: Json): FakeEntry => {
    const entry = find(args["session"]).entries.find((e) => e.id === args["entry"]);
    if (entry === undefined) {
      throw notFound("ENTRY_NOT_FOUND");
    }
    return entry;
  };

  const handlers: Record<string, (args: Json) => unknown> = {
    startup_status: () => ({ state: "ready", database: "/fake/gymos.db" }),
    list_exercises: () => exercises,
    create_exercise: (args) => {
      const id = nextId();
      exercises.push({ id, ...(args["exercise"] as Json) });
      return id;
    },
    start_session: (args) => {
      const id = nextId();
      const draft = args["session"] as Json;
      sessions.set(id, {
        id,
        startedAt: at,
        endedAt: null,
        title: draft["title"] ?? null,
        note: null,
        template: null,
        deload: false,
        source: { kind: "manual" },
        entries: [],
      });
      return id;
    },
    add_exercise: (args) => {
      const id = nextId();
      find(args["session"]).entries.push({
        id,
        exercise: String(args["exercise"]),
        mode: "weightReps",
        note: null,
        sets: [],
      });
      return id;
    },
    log_set: (args) => {
      const id = nextId();
      entryOf(args).sets.push({ id, ...(args["set"] as Json) });
      return id;
    },
    edit_set: (args) => {
      const entry = entryOf(args);
      entry.sets = entry.sets.map((s) => (s.id === args["set"] ? { id: s.id, ...(args["values"] as Json) } : s));
      return null;
    },
    delete_set: (args) => {
      const entry = entryOf(args);
      entry.sets = entry.sets.filter((s) => s.id !== args["set"]);
      return null;
    },
    last_time: () => null,
    list_runs: () => ({ runs, next: null }),
    log_run: (args) => {
      const id = nextId();
      const run = args["run"] as Json;
      /* Five kilometres, whatever was typed: Rust formats the real values. */
      const distance = run["distance"] && {
        millimetres: 5_000_000,
        km: { distance: "5", pace: "5:00" },
        mi: { distance: "3.11", pace: "8:03" },
      };
      runs.unshift({ ...run, id, startedAt: args["startedAt"] ?? at, distance });
      return id;
    },
    /* The dialogs answer at once. The file is whatever was exported last, so
     * opening it again finds everything already here. */
    export_archive: () => {
      const saved = { exercises: exercises.length, sessions: sessions.size, activities: runs.length };
      exported = saved;
      return { file: "GymOs 2026-11-23.json", ...saved };
    },
    preview_import: () => {
      if (exported === null) {
        return null;
      }
      const here = (identical: number) => ({ new: 0, identical, deleted: 0 });
      return {
        preview: 1,
        file: "GymOs 2026-11-23.json",
        exportedAt: at,
        exercises: here(exported.exercises),
        sessions: here(exported.sessions),
        activities: here(exported.activities),
        conflict: null,
      };
    },
    set_deload: (args) => {
      find(args["session"]).deload = args["deload"] === true;
      return null;
    },
    finish_session: (args) => {
      find(args["session"]).endedAt = { utcMs: at.utcMs + 3_600_000, offsetMin: at.offsetMin };
      return null;
    },
    get_session: (args) => structuredClone(find(args["session"])),
    list_sessions: () => ({
      sessions: [...sessions.values()].map((s) => ({
        id: s.id,
        startedAt: s["startedAt"],
        endedAt: s.endedAt,
        template: null,
        deload: s.deload,
      })),
      next: null,
    }),
    session_verdicts: (args) => {
      const session = find(args["session"]);
      return {
        session: session.id,
        tally: { progressed: 1, matched: 0, regressed: 0, insufficient: 0, deload: 0 },
        entries: session.entries.map((entry) => ({
          entry: entry.id,
          exercise: entry.exercise,
          baseline: null,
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
        })),
      };
    },
  };

  const target = window as unknown as Json;
  target["__gymosWrites"] = writes;
  target["__TAURI_INTERNALS__"] = {
    invoke: (cmd: string, args: Json = {}) => {
      const handler = handlers[cmd];
      if (handler === undefined) {
        return Promise.reject(new Error(`no fake for ${cmd}`));
      }
      if (typeof args["commandId"] === "string") {
        writes.push([cmd, args["commandId"]]);
      }
      try {
        /* Cloned, as IPC's JSON would: the app never shares our objects. */
        return Promise.resolve(structuredClone(handler(args)));
      } catch (error: unknown) {
        return Promise.reject(error);
      }
    },
  };
}
