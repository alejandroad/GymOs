/**
 * The app: checks startup first (T-8), then five screens: log a session,
 * runs, the exercise catalog, history, and the data itself.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import type { ExerciseDto, IpcError, StartupStatusDto } from "./bindings";
import { ErrorNotice } from "./ErrorNotice";
import { reads } from "./ipc";
import { Data } from "./screens/Data";
import { Exercises } from "./screens/Exercises";
import { History } from "./screens/History";
import { Runs } from "./screens/Runs";
import { ActiveSession, Session } from "./screens/Session";
import { Unavailable } from "./screens/Unavailable";

type Tab = "session" | "runs" | "exercises" | "history" | "data";

type View = { kind: Tab } | { kind: "past"; session: string };

function Main({ database }: { readonly database: string }) {
  const [view, setView] = useState<View>({ kind: "session" });
  /* The session being logged; `undefined` until the unfinished one is looked up. */
  const [active, setActive] = useState<string | null | undefined>(undefined);
  const [exercises, setExercises] = useState<ExerciseDto[] | null>(null);
  const [error, setError] = useState<IpcError | null>(null);
  /* Bumped to read the exercise list again, after a create or a retry. */
  const [listVersion, setListVersion] = useState(0);
  const reloadExercises = useCallback(() => {
    setListVersion((v) => v + 1);
  }, []);

  /* Bumped when an import may have added a session that is still unfinished. */
  const [imports, setImports] = useState(0);

  /* A session left unfinished opens by itself, unless one is open already.
   * With several, the start screen lists them. If they can't be looked up, a
   * new one can still be started. */
  useEffect(() => {
    const stale = new AbortController();
    void reads.unfinishedSessions().then((found) => {
      if (!stale.signal.aborted) {
        const only = found.ok && found.value.length === 1 ? (found.value[0]?.id ?? null) : null;
        setActive((open) => (typeof open === "string" ? open : only));
      }
    });
    return () => {
      stale.abort();
    };
  }, [imports]);

  /* When a screen closes itself, its focused button is gone: move focus to
   * the new screen's heading. Navigating by the menu leaves focus there. */
  const screen = useRef<HTMLDivElement>(null);
  const [closed, setClosed] = useState(0);
  useEffect(() => {
    if (closed > 0) {
      screen.current?.querySelector("h1")?.focus();
    }
  }, [closed]);
  const showActive = (session: string | null) => {
    setActive(session);
    setClosed((n) => n + 1);
  };
  const showHistory = () => {
    setView({ kind: "history" });
    setClosed((n) => n + 1);
  };

  useEffect(() => {
    const stale = new AbortController();
    void reads.listExercises().then((listed) => {
      if (stale.signal.aborted) {
        return;
      }
      if (listed.ok) {
        setExercises(listed.value);
        setError(null);
      } else {
        setError(listed.error);
      }
    });
    return () => {
      stale.abort();
    };
  }, [listVersion]);

  const names = useMemo(() => new Map(exercises?.map((e) => [e.id, e.name])), [exercises]);
  const tab = (kind: Tab, label: string) => (
    <button
      type="button"
      aria-current={view.kind === kind ? "page" : undefined}
      onClick={() => {
        setView({ kind });
      }}
    >
      {label}
    </button>
  );

  return (
    <div className="app">
      <nav aria-label="Main">
        <span className="brand">GymOs</span>
        {tab("session", typeof active === "string" ? "Current session" : "Log a session")}
        {tab("runs", "Runs")}
        {tab("exercises", "Exercises")}
        {tab("history", "History")}
        {tab("data", "Data")}
      </nav>
      <div ref={screen} className="screen">
        {error !== null && <ErrorNotice error={error} onRetry={reloadExercises} />}
        {view.kind === "session" && active !== undefined && (
          <Session
            active={active}
            exercises={exercises}
            names={names}
            onExercisesChanged={reloadExercises}
            onActiveChange={showActive}
          />
        )}
        {view.kind === "runs" && <Runs />}
        {view.kind === "exercises" && <Exercises exercises={exercises} onChanged={reloadExercises} />}
        {view.kind === "history" && (
          <History
            names={names}
            onOpen={(session) => {
              setView({ kind: "past", session });
            }}
          />
        )}
        {view.kind === "past" && (
          <ActiveSession
            key={view.session}
            session={view.session}
            exercises={exercises}
            names={names}
            onExercisesChanged={reloadExercises}
            onClose={showHistory}
            onDeleted={() => {
              if (active === view.session) {
                setActive(null);
              }
              showHistory();
            }}
            onStartedAgain={(started) => {
              setView({ kind: "session" });
              showActive(started);
            }}
          />
        )}
        {/* Only hidden, so that an export or import that is still running
          * keeps its buttons disabled and its result is there on return.
          * Last, so that the first heading is the visible screen's. */}
        <div hidden={view.kind !== "data"}>
          <Data
            database={database}
            onImported={() => {
              reloadExercises();
              setImports((n) => n + 1);
            }}
          />
        </div>
      </div>
    </div>
  );
}

export function App() {
  const [status, setStatus] = useState<StartupStatusDto | null>(null);
  const [error, setError] = useState<IpcError | null>(null);

  useEffect(() => {
    const stale = new AbortController();
    void reads.startupStatus().then((result) => {
      if (stale.signal.aborted) {
        return;
      }
      if (result.ok) {
        setStatus(result.value);
      } else {
        setError(result.error);
      }
    });
    return () => {
      stale.abort();
    };
  }, []);

  if (error !== null) {
    return <Unavailable error={error} database={null} backups={null} schema={null} />;
  }
  if (status === null) {
    return <p className="muted">Opening your data…</p>;
  }
  if (status.state === "unavailable") {
    return (
      <Unavailable error={status.error} database={status.database} backups={status.backups} schema={status.schema} />
    );
  }
  return <Main database={status.database} />;
}
