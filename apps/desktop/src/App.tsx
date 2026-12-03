/**
 * The app: checks startup first (T-8), then three screens: log a session,
 * the exercise catalog, and history.
 */
import { useCallback, useEffect, useMemo, useState } from "react";

import type { ExerciseDto, IpcError, StartupStatusDto } from "./bindings";
import { ErrorNotice } from "./ErrorNotice";
import { reads } from "./ipc";
import { Exercises } from "./screens/Exercises";
import { History } from "./screens/History";
import { ActiveSession, Session } from "./screens/Session";
import { Unavailable } from "./screens/Unavailable";

type View = { kind: "session" } | { kind: "exercises" } | { kind: "history" } | { kind: "past"; session: string };

function Main() {
  const [view, setView] = useState<View>({ kind: "session" });
  const [active, setActive] = useState<string | null>(null);
  const [exercises, setExercises] = useState<ExerciseDto[]>([]);
  const [error, setError] = useState<IpcError | null>(null);
  /* Bumped to read the exercise list again, after a create or a retry. */
  const [listVersion, setListVersion] = useState(0);
  const reloadExercises = useCallback(() => {
    setListVersion((v) => v + 1);
  }, []);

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

  const names = useMemo(() => new Map(exercises.map((e) => [e.id, e.name])), [exercises]);
  const tab = (kind: "session" | "exercises" | "history", label: string) => (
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
    <>
      <nav aria-label="Main">
        <span className="brand">GymOs</span>
        {tab("session", active === null ? "Log a session" : "Current session")}
        {tab("exercises", "Exercises")}
        {tab("history", "History")}
      </nav>
      {error !== null && <ErrorNotice error={error} onRetry={reloadExercises} />}
      {view.kind === "session" && (
        <Session active={active} exercises={exercises} names={names} onActiveChange={setActive} />
      )}
      {view.kind === "exercises" && <Exercises exercises={exercises} onCreated={reloadExercises} />}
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
          onClose={() => {
            setView({ kind: "history" });
          }}
        />
      )}
    </>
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
