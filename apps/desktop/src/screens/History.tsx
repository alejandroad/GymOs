/**
 * Past sessions, newest first, a page at a time (T-6). Opening one shows
 * its sets and verdicts; past sessions stay editable (product §3.5).
 */
import { useCallback, useEffect, useState } from "react";

import type { IpcError, SessionCursorDto, SessionHeaderDto, SessionPageDto } from "../bindings";
import { ErrorNotice } from "../ErrorNotice";
import { formatWhen } from "../format";
import { type Outcome, reads } from "../ipc";

/** Sessions per page. */
export const PAGE_SIZE = 20;

interface Props {
  readonly onOpen: (session: string) => void;
}

export function History({ onOpen }: Props) {
  const [sessions, setSessions] = useState<SessionHeaderDto[]>([]);
  const [next, setNext] = useState<SessionCursorDto | null>(null);
  const [loaded, setLoaded] = useState(false);
  /* One page at a time: a second click would append the same page again. */
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<IpcError | null>(null);

  /* Shows a page read after `cursor`: the first page replaces, later ones append. */
  const show = useCallback((cursor: SessionCursorDto | null, page: Outcome<SessionPageDto>) => {
    if (!page.ok) {
      setError(page.error);
      return;
    }
    setError(null);
    setSessions((shown) => (cursor === null ? page.value.sessions : [...shown, ...page.value.sessions]));
    setNext(page.value.next);
    setLoaded(true);
  }, []);

  const load = useCallback(
    (cursor: SessionCursorDto | null) => {
      setLoading(true);
      void reads.listSessions(cursor, PAGE_SIZE).then((page) => {
        setLoading(false);
        show(cursor, page);
      });
    },
    [show],
  );

  useEffect(() => {
    const stale = new AbortController();
    void reads.listSessions(null, PAGE_SIZE).then((page) => {
      if (!stale.signal.aborted) {
        show(null, page);
      }
    });
    return () => {
      stale.abort();
    };
  }, [show]);

  return (
    <main>
      <h1>History</h1>
      {error !== null && (
        <ErrorNotice
          error={error}
          busy={loading}
          onRetry={() => {
            load(loaded ? next : null);
          }}
        />
      )}
      {loaded && sessions.length === 0 && <p className="muted">No sessions yet.</p>}
      <ul aria-label="Past sessions" className="list">
        {sessions.map((s) => (
          <li key={s.id}>
            <button
              type="button"
              className="link"
              onClick={() => {
                onOpen(s.id);
              }}
            >
              {formatWhen(s.startedAt)}
            </button>
            {s.endedAt === null && <span className="badge">In progress</span>}
            {s.deload && <span className="badge badge-deload">Deload</span>}
          </li>
        ))}
      </ul>
      {next !== null && (
        <button
          type="button"
          className="secondary"
          disabled={loading}
          onClick={() => {
            load(next);
          }}
        >
          Show older sessions
        </button>
      )}
    </main>
  );
}
