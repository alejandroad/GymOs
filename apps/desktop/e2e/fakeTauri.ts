/**
 * An in-memory stand-in for the Rust commands, for Playwright. It runs in
 * the page before the app loads (`page.addInitScript`), so it must be self
 * contained: Playwright serializes the function, without its imports.
 *
 * It installs `window.__TAURI_INTERNALS__.invoke`, the one hook
 * `@tauri-apps/api` calls, and records every write's command ID in
 * `window.__gymosWrites`. The verdict is a fixed golden-example-A fixture;
 * the rules themselves are tested in Rust. The entry guide is a small model
 * of double progression for one unit, enough to log a workout against.
 */
export function installFakeTauri(): void {
  type Json = Record<string, unknown>;
  interface Moment {
    utcMs: number;
    offsetMin: number;
  }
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
    startedAt: Moment;
    endedAt: Moment | null;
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

  const now = (): Moment => ({ utcMs: Date.now(), offsetMin: -new Date().getTimezoneOffset() });
  /** Every session as the lists show it, newest first. */
  const summaries = () =>
    [...sessions.values()]
      .map((s) => ({
        id: s.id,
        startedAt: s.startedAt,
        endedAt: s.endedAt,
        template: null,
        deload: s.deload,
        title: s["title"],
        exercises: s.entries.map((e) => e.exercise),
        sets: s.entries.reduce((total, e) => total + e.sets.length, 0),
      }))
      .sort((a, b) => b.startedAt.utcMs - a.startedAt.utcMs);

  interface Metrics {
    load: { hundredths: number; unit: string };
    reps: number;
  }
  interface Scheme {
    minReps: number;
    maxReps: number;
    increment: { hundredths: number; unit: string };
  }
  const guide = (session: FakeSession, entry: FakeEntry) => {
    const compared = (sets: FakeSet[]) =>
      sets
        .filter((s) => ["working", "topSet", "failure"].includes(String(s["setType"])))
        .map((s) => ({ id: s.id, setType: s["setType"], ...(s["metrics"] as Metrics) }));
    const scheme = (exercises.find((e) => e["id"] === entry.exercise)?.["scheme"] ?? null) as Scheme | null;
    const before = summaries()
      .filter((s) => s.endedAt !== null && !s.deload && s.startedAt.utcMs < session.startedAt.utcMs)
      .map((s) => find(s.id))
      .find((s) => s.entries.some((e) => e.exercise === entry.exercise && e.sets.length > 0));
    const last = before?.entries.find((e) => e.exercise === entry.exercise);
    const lastSets = compared(last?.sets ?? []);
    const done = compared(entry.sets);
    const text = (load: Metrics["load"]) => ({ value: String(load.hundredths / 100), unit: load.unit });

    const aims = scheme !== null && !session.deload && lastSets.length > 0 ? scheme : null;
    const step = aims !== null && lastSets.every((s) => s.reps >= aims.maxReps);
    const targets = lastSets.map((s, index) => ({
      setNumber: index + 1,
      setType: s.setType,
      load: step ? { ...s.load, hundredths: s.load.hundredths + aims.increment.hundredths } : s.load,
      reps: step ? aims.minReps : s.reps + (s.reps < (aims?.maxReps ?? 0) ? 1 : 0),
      lastLoad: s.load,
      lastReps: s.reps,
      moreReps: !step && s.reps < (aims?.maxReps ?? 0),
      added: step ? aims.increment : null,
    }));
    const following = aims === null ? undefined : targets[done.length];
    const next = following === undefined ? null : { load: following.load, reps: following.reps };
    const e1rm = (s: Metrics) => (s.load.hundredths / 100) * (1 + s.reps / 30);
    const top = Math.max(...lastSets.map((s) => s.load.hundredths));
    const compare = (was: Metrics, is: Metrics, target: Metrics | undefined): [number, Json] => {
      const [load, reps] = [is.load.hundredths - was.load.hundredths, is.reps - was.reps];
      if (load === 0) {
        return reps === 0
          ? [0, { kind: "same" }]
          : [reps, { kind: "reps", before: was.reps, after: is.reps, change: Math.abs(reps) }];
      }
      if (reps === 0) {
        const change = text({ ...is.load, hundredths: Math.abs(load) });
        return [load, { kind: "load", before: text(was.load), after: text(is.load), change }];
      }
      if (scheme !== null && is.load.hundredths > top && is.reps >= scheme.minReps) {
        return [1, { kind: "loadStep", before: text({ ...is.load, hundredths: top }), after: text(is.load) }];
      }
      if (step && target && is.load.hundredths >= target.load.hundredths && is.reps >= target.reps) {
        return [1, { kind: "stepTarget", load: text(target.load), reps: target.reps }];
      }
      const [from, to] = [e1rm(was).toFixed(2), e1rm(is).toFixed(2)];
      return [Number(to) - Number(from), { kind: "e1rm", before: from, after: to, unit: is.load.unit }];
    };
    return {
      entry: entry.id,
      baseline:
        before === undefined || last === undefined
          ? null
          : { session: before.id, startedAt: before.startedAt, rule: { kind: "sameExercise" }, entry: last },
      hasScheme: scheme !== null,
      target: aims && {
        kind: step ? "step" : "hold",
        minReps: aims.minReps,
        maxReps: aims.maxReps,
        completesRange: step || targets.every((t) => t.reps >= aims.maxReps),
        sets: targets,
        version: 1,
      },
      next: { topSet: next, working: next, failure: next },
      feedback: session.deload
        ? []
        : done.flatMap((is, index) => {
            const was = lastSets[index];
            if (was === undefined) {
              return [];
            }
            const [by, reason] = compare(was, is, targets[index]);
            return [{ set: is.id, result: by > 0 ? "beat" : by < 0 ? "below" : "matched", reason }];
          }),
    };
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
      const repeated = draft["repeat"] === null ? null : find(draft["repeat"]);
      sessions.set(id, {
        id,
        startedAt: (draft["startedAt"] as Moment | null) ?? now(),
        endedAt: null,
        title: draft["title"] ?? repeated?.["title"] ?? null,
        note: null,
        template: null,
        deload: false,
        source: { kind: "manual" },
        entries: (repeated?.entries ?? []).map((e) => ({ ...e, id: nextId(), note: null, sets: [] })),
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
    entry_guide: (args) => guide(find(args["session"]), entryOf(args)),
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
      const session = find(args["session"]);
      session.endedAt = (args["endedAt"] as Moment | null) ?? now();
      session.entries = session.entries.filter((e) => e.sets.length > 0);
      return null;
    },
    edit_session: (args) => {
      const session = find(args["session"]);
      const changes = args["changes"] as Json;
      Object.assign(session, changes, { endedAt: changes["endedAt"] ?? session.endedAt });
      return null;
    },
    get_session: (args) => structuredClone(find(args["session"])),
    list_sessions: () => ({ sessions: summaries(), next: null }),
    unfinished_sessions: () => summaries().filter((s) => s.endedAt === null),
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
