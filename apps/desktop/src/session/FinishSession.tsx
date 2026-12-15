/**
 * Finishing a session. A session that started hours ago was typed up later
 * or left open by mistake, so it asks when it ended (W-3) instead of
 * recording a workout of 14 hours. Exercises without sets are removed, and
 * that is said before (W-4).
 */
import { type SubmitEvent, useId, useState } from "react";

import type { SessionDto, TimestampDto } from "../bindings";
import { ErrorNotice } from "../ErrorNotice";
import { counted, formatWhen, parseLocalTime, toLocalTime } from "../format";
import { action, writes } from "../ipc";
import { noRepeat } from "../noRepeat";
import { useAction } from "../useAction";
import { useReturnFocus } from "../useReturnFocus";

/** A session older than this asks when it ended. */
const ASK_AFTER_MS = 4 * 3_600_000;

/** The exercises nothing was recorded for; finishing removes them. */
function emptyEntries(session: SessionDto, names: ReadonlyMap<string, string>): string[] {
  return session.entries
    .filter((entry) => entry.sets.length === 0 && entry.note === null)
    .map((entry) => names.get(entry.exercise) ?? "Exercise");
}

interface Props {
  readonly session: SessionDto;
  readonly names: ReadonlyMap<string, string>;
  readonly onFinished: () => void;
  /** Finishing failed and wasn't retried: it may still have been applied. */
  readonly onUnsure: () => void;
}

export function FinishSession({ session, names, onFinished, onUnsure }: Props) {
  const id = useId();
  const [asking, setAsking] = useState(false);
  const finishButton = useReturnFocus<HTMLButtonElement>(asking);
  /* Starts at the day it began, so usually only the hour has to change. */
  const start = toLocalTime(session.startedAt);
  /* `null` until the user changes it: the start is not an answer. */
  const [typed, setTyped] = useState<string | null>(null);
  const ended = typed ?? start;
  const [problem, setProblem] = useState<string | null>(null);
  const runner = useAction();
  const empty = emptyEntries(session, names);

  function finish(endedAt: TimestampDto | null) {
    void runner.perform(
      `finish ${JSON.stringify(endedAt)}`,
      action((commandId) => writes.finishSession(commandId, session.id, endedAt)),
      onFinished,
    );
  }
  function dismiss() {
    if (runner.failure !== null) {
      runner.dismiss();
      onUnsure();
    }
  }
  function submit(event: SubmitEvent) {
    event.preventDefault();
    const endedAt = ended === start ? null : parseLocalTime(ended, session.startedAt);
    if (endedAt === null) {
      setProblem("Enter when the session ended.");
      return;
    }
    setProblem(null);
    finish(endedAt);
  }

  const notice = empty.length > 0 && (
    <p id={`${id}-empty`} className="muted small wide">
      {counted(empty.length, "exercise")} without sets will be removed: {empty.join(", ")}.
    </p>
  );
  if (asking) {
    const cancel = () => {
      dismiss();
      setProblem(null);
      setAsking(false);
    };
    return (
      <form
        onSubmit={submit}
        aria-label="Finish session"
        className="card stacked wide"
        onKeyDown={(e) => {
          if (e.key === "Escape" && !runner.busy) {
            cancel();
          }
        }}
      >
        <label className="field">
          When did it end? It started {formatWhen(session.startedAt)}.
          <input
            type="datetime-local"
            value={ended}
            autoFocus
            onChange={(e) => {
              setTyped(e.target.value);
            }}
          />
        </label>
        {notice}
        {problem !== null && (
          <p role="alert" className="error">
            {problem}
          </p>
        )}
        {runner.failure !== null && (
          <ErrorNotice error={runner.failure.error} busy={runner.busy} onRetry="submit" onDismiss={dismiss} />
        )}
        <div className="actions">
          <button type="submit" disabled={runner.busy}>
            Finish session
          </button>
          <button type="button" className="secondary" disabled={runner.busy} onClick={cancel}>
            Keep going
          </button>
        </div>
      </form>
    );
  }
  return (
    <>
      {notice}
      {runner.failure !== null && (
        <ErrorNotice
          error={runner.failure.error}
          busy={runner.busy}
          onRetry={runner.retry}
          onDismiss={dismiss}
        />
      )}
      <button
        ref={finishButton}
        type="button"
        data-finish-session
        onKeyDown={noRepeat}
        className="primary"
        aria-describedby={empty.length > 0 ? `${id}-empty` : undefined}
        disabled={runner.busy}
        onClick={() => {
          if (Date.now() - session.startedAt.utcMs > ASK_AFTER_MS) {
            setTyped(null);
            setAsking(true);
          } else {
            finish(null);
          }
        }}
      >
        Finish session
      </button>
    </>
  );
}
