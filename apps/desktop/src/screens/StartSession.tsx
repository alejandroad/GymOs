/**
 * Starting a workout: carry on with one in progress, start a past one
 * again, or start an empty one, now or on the day it happened.
 */
import { type SubmitEvent, useEffect, useState } from "react";

import type { SessionSummaryDto, TimestampDto } from "../bindings";
import { ErrorNotice } from "../ErrorNotice";
import { formatDay, formatWhen, parseLocalTime } from "../format";
import { action, type Outcome, reads, writes } from "../ipc";
import { useStartAgain } from "../session/useStartAgain";
import { sessionTitle, WorkoutSummary } from "../session/WorkoutSummary";
import { useAction } from "../useAction";

/** How many past workouts are offered, and how many are read to find them. */
const OFFERED = 5;
const READ = 20;

/** Reads a list once: empty until it has been read, `null` if it can't be. */
function useList(read: () => Promise<Outcome<readonly SessionSummaryDto[]>>): readonly SessionSummaryDto[] | null {
  const [list, setList] = useState<readonly SessionSummaryDto[] | null>([]);
  useEffect(() => {
    const stale = new AbortController();
    void read().then((found) => {
      if (!stale.signal.aborted) {
        setList(found.ok ? found.value : null);
      }
    });
    return () => {
      stale.abort();
    };
  }, [read]);
  return list;
}

/** The last workouts worth repeating: finished, with at least one exercise. */
async function readRecent(): Promise<Outcome<readonly SessionSummaryDto[]>> {
  const page = await reads.listSessions(null, READ);
  return page.ok
    ? {
        ok: true,
        value: page.value.sessions.filter((s) => s.endedAt !== null && s.exercises.length > 0).slice(0, OFFERED),
      }
    : page;
}

interface Props {
  readonly names: ReadonlyMap<string, string>;
  /** Opens a session: one just started, or one in progress. */
  readonly onOpen: (session: string) => void;
}

function NewSession({ onOpen }: Pick<Props, "onOpen">) {
  const [title, setTitle] = useState("");
  const [when, setWhen] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  const runner = useAction();

  function submit(event: SubmitEvent) {
    event.preventDefault();
    let startedAt: TimestampDto | null = null;
    if (when !== "") {
      startedAt = parseLocalTime(when, null);
      if (startedAt === null) {
        setProblem("Enter when the session started, or leave it empty for now.");
        return;
      }
    }
    setProblem(null);
    const session = { title: title.trim() === "" ? null : title, startedAt, repeat: null };
    void runner.perform(
      JSON.stringify(session),
      action((commandId) => writes.startSession(commandId, session)),
      onOpen,
    );
  }

  return (
    <form onSubmit={submit} className="card stacked" aria-label="Start a session">
      <h2>New session</h2>
      <label className="field">
        Title (optional)
        <input
          value={title}
          maxLength={100}
          placeholder="Push day"
          onChange={(e) => {
            setTitle(e.target.value);
          }}
        />
      </label>
      <label className="field">
        When (leave empty for now)
        <input
          type="datetime-local"
          value={when}
          onChange={(e) => {
            setWhen(e.target.value);
          }}
        />
      </label>
      {problem !== null && (
        <p role="alert" className="error">
          {problem}
        </p>
      )}
      {runner.failure !== null && (
        <ErrorNotice error={runner.failure.error} busy={runner.busy} onRetry="submit" onDismiss={runner.dismiss} />
      )}
      <div className="actions">
        <button type="submit" disabled={runner.busy}>
          Start session
        </button>
      </div>
    </form>
  );
}

export function StartSession({ names, onOpen }: Props) {
  const unfinished = useList(reads.unfinishedSessions);
  /* Starting an empty session works without these. */
  const recent = useList(readRecent) ?? [];
  const { runner, start } = useStartAgain(onOpen);

  return (
    <main>
      <h1 tabIndex={-1}>Log a session</h1>
      {/* Otherwise a forgotten session would look as if it weren't there. */}
      {unfinished === null && (
        <p className="muted">Sessions in progress couldn't be read. If you left one open, look in History.</p>
      )}
      {unfinished !== null && unfinished.length > 0 && (
        <section className="card" aria-labelledby="in-progress-title">
          <h2 id="in-progress-title">In progress</h2>
          <ul className="list workouts">
            {unfinished.map((s) => (
              <li key={s.id}>
                <span className="what">
                  <strong>{sessionTitle(s.title)}</strong>
                  <span className="muted">Started {formatWhen(s.startedAt)}</span>
                  <WorkoutSummary summary={s} names={names} />
                </span>
                <button
                  type="button"
                  className="primary"
                  aria-label={`Resume session: ${sessionTitle(s.title)}, ${formatWhen(s.startedAt)}`}
                  onClick={() => {
                    onOpen(s.id);
                  }}
                >
                  Resume session
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
      {recent.length > 0 && (
        <section className="card" aria-labelledby="recent-title">
          <h2 id="recent-title">Recent workouts</h2>
          {runner.failure !== null && (
            <ErrorNotice
              error={runner.failure.error}
              busy={runner.busy}
              onRetry={runner.retry}
              onDismiss={runner.dismiss}
            />
          )}
          <ul className="list workouts">
            {recent.map((s) => (
              <li key={s.id}>
                <span className="what">
                  <strong>{sessionTitle(s.title)}</strong>
                  <span className="muted">{formatDay(s.startedAt)}</span>
                  <WorkoutSummary summary={s} names={names} />
                </span>
                <button
                  type="button"
                  /* Every row does the same thing, so every row looks the same: the
                   * newest workout is first, never a different-looking button. */
                  className="secondary"
                  aria-label={`Start again: ${sessionTitle(s.title)}, ${formatDay(s.startedAt)}`}
                  disabled={runner.busy}
                  onClick={() => {
                    start(s.id);
                  }}
                >
                  Start again
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
      <NewSession onOpen={onOpen} />
    </main>
  );
}
