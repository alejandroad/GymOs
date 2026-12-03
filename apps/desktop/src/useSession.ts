/**
 * Loading one session and, once it is finished, its verdicts. `reload`
 * reads both again after a write; verdicts are computed on read (DD-15),
 * so they are always current.
 */
import { useCallback, useEffect, useState } from "react";

import type { IpcError, SessionDto, SessionVerdictsDto } from "./bindings";
import { reads } from "./ipc";

export interface LoadedSession {
  readonly session: SessionDto | null;
  readonly verdicts: SessionVerdictsDto | null;
  readonly error: IpcError | null;
  readonly reload: () => void;
}

export function useSession(id: string): LoadedSession {
  const [session, setSession] = useState<SessionDto | null>(null);
  const [verdicts, setVerdicts] = useState<SessionVerdictsDto | null>(null);
  const [error, setError] = useState<IpcError | null>(null);
  const [version, setVersion] = useState(0);

  useEffect(() => {
    /* A reply that arrives after a newer read started is dropped. */
    const stale = new AbortController();
    /* A call, so the check isn't narrowed away across the awaits. */
    const isStale = () => stale.signal.aborted;
    void (async () => {
      const loaded = await reads.getSession(id);
      if (isStale()) {
        return;
      }
      if (!loaded.ok) {
        setError(loaded.error);
        return;
      }
      setSession(loaded.value);
      if (loaded.value.endedAt === null) {
        setVerdicts(null);
        setError(null);
        return;
      }
      const judged = await reads.sessionVerdicts(id);
      if (isStale()) {
        return;
      }
      setVerdicts(judged.ok ? judged.value : null);
      setError(judged.ok ? null : judged.error);
    })();
    return () => {
      stale.abort();
    };
  }, [id, version]);

  const reload = useCallback(() => {
    setVersion((v) => v + 1);
  }, []);

  return { session, verdicts, error, reload };
}
