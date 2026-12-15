/**
 * Past sessions, newest first, a page at a time (T-6). Opening one shows
 * its sets and verdicts; past sessions stay editable (product §3.5).
 */
import type { SessionCursorDto, SessionSummaryDto } from "../bindings";
import { ErrorNotice } from "../ErrorNotice";
import { formatWhen } from "../format";
import { type Outcome, reads } from "../ipc";
import { sessionTitle, WorkoutSummary } from "../session/WorkoutSummary";
import { type Page, usePages } from "../usePages";

interface Props {
  readonly names: ReadonlyMap<string, string>;
  readonly onOpen: (session: string) => void;
}

async function readSessions(
  cursor: SessionCursorDto | null,
  limit: number,
): Promise<Outcome<Page<SessionSummaryDto, SessionCursorDto>>> {
  const page = await reads.listSessions(cursor, limit);
  return page.ok ? { ok: true, value: { items: page.value.sessions, next: page.value.next } } : page;
}

export function History({ names, onOpen }: Props) {
  const { items, loaded, loading, error, hasMore, more, retry } = usePages(readSessions);
  return (
    <main>
      <h1 tabIndex={-1}>History</h1>
      {error !== null && <ErrorNotice error={error} busy={loading} onRetry={retry} />}
      {loaded && items.length === 0 && <p className="muted">No sessions yet.</p>}
      <ul aria-label="Past sessions" className="list workouts">
        {items.map((s) => (
          <li key={s.id}>
            <span className="what">
              <button
                type="button"
                className="link"
                aria-label={`${sessionTitle(s.title)}, ${formatWhen(s.startedAt)}`}
                onClick={() => {
                  onOpen(s.id);
                }}
              >
                {sessionTitle(s.title)}
              </button>
              <span className="muted">{formatWhen(s.startedAt)}</span>
              <WorkoutSummary summary={s} names={names} />
            </span>
            {s.endedAt === null && <span className="badge">In progress</span>}
            {s.deload && <span className="badge badge-deload">Deload</span>}
          </li>
        ))}
      </ul>
      {hasMore && (
        <button type="button" className="secondary" disabled={loading} onClick={more}>
          Show older sessions
        </button>
      )}
    </main>
  );
}
