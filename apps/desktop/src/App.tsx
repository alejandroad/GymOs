/**
 * The app: checks startup first (T-8), then four screens: log a session,
 * runs, the exercise catalog, and history.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import type { ExerciseDto, IpcError, StartupStatusDto } from "./bindings";
import { ErrorNotice } from "./ErrorNotice";
import { reads } from "./ipc";
import { Exercises } from "./screens/Exercises";
import { History } from "./screens/History";
import { Runs } from "./screens/Runs";
import { ActiveSession, Session } from "./screens/Session";
import { Unavailable } from "./screens/Unavailable";

type View = { kind: "session" } | { kind: "exercises" } | { kind: "runs" } | { kind: "history" } | { kind: "past"; session: string };

function Main() {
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

  /* A session left unfinished opens by itself. If it can't be looked up, a
   * new one can still be started. */
  useEffect(() => {
    const stale = new AbortController();
    void reads.unfinishedSession().then((found) => {
      if (!stale.signal.aborted) {
        setActive(found.ok ? (found.value?.id ?? null) : null);
      }
    });
    return () => {
      stale.abort();
    };
  }, []);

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
  const tab = (kind: "session" | "runs" | "exercises" | "history", label: string) => (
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
          />
        )}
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
  return <Main />;
}
