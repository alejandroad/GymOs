/**
 * Logging a session: add exercises, log and correct sets, mark it
 * as a deload, finish it, and see the verdict panel.
 */
import { useRef, useState } from "react";

import type { ExerciseDto, SessionDto } from "../bindings";
import { DeleteButton } from "../DeleteButton";
import { ErrorNotice } from "../ErrorNotice";
import { counted, formatDay } from "../format";
import { action, writes } from "../ipc";
import { AddExercise } from "../session/AddExercise";
import { EntryCard } from "../session/EntryCard";
import { FinishSession } from "../session/FinishSession";
import { SessionDetails } from "../session/SessionDetails";
import { useStartAgain } from "../session/useStartAgain";
import { useAction } from "../useAction";
import { useSession } from "../useSession";
import { VerdictPanel } from "../verdict/VerdictPanel";
import { StartSession } from "./StartSession";

/**
 * Where focus goes once `card` has no target left: the next exercise that
 * has one, else Finish, so a whole workout can be logged from the keyboard.
 */
function focusNext(card: HTMLElement) {
  const buttons = [...document.querySelectorAll<HTMLElement>("[data-log-target], [data-finish-session]")];
  buttons.find((b) => (card.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0 && !card.contains(b))?.focus();
}

/** "Delete Push day from Fri, 4 Dec 2026, with 3 exercises and 9 sets?" */
function deleteQuestion(session: SessionDto): string {
  const sets = session.entries.reduce((total, entry) => total + entry.sets.length, 0);
  const what = session.title ?? "the session";
  return `Delete ${what} from ${formatDay(session.startedAt)}, with ${counted(session.entries.length, "exercise")} and ${counted(sets, "set")}?`;
}

interface ActiveProps {
  readonly session: string;
  /** `null` until the list has been read. */
  readonly exercises: readonly ExerciseDto[] | null;
  readonly names: ReadonlyMap<string, string>;
  readonly onExercisesChanged: () => void;
  readonly onClose: () => void;
  readonly onDeleted: () => void;
  /** Opens the session that "Start again" started, if it is offered here. */
  readonly onStartedAgain?: (session: string) => void;
}

/** A session being logged, or a finished one being reviewed. */
export function ActiveSession({
  session: id,
  exercises,
  names,
  onExercisesChanged,
  onClose,
  onDeleted,
  onStartedAgain,
}: ActiveProps) {
  const { session, verdicts, error, reload } = useSession(id);
  const heading = useRef<HTMLHeadingElement>(null);
  /* Finished here, rather than opened to review: show the verdict at once. */
  const [justFinished, setJustFinished] = useState(false);
  const [justAdded, setJustAdded] = useState<string | null>(null);
  const runner = useAction();
  const again = useStartAgain((started) => onStartedAgain?.(started));

  if (session === null) {
    return (
      <main>
        {/* The same heading once loaded, so focus on it isn't lost. */}
        <h1 ref={heading} tabIndex={-1}>
          Session
        </h1>
        {error === null ? <p className="muted">Loading the session…</p> : <ErrorNotice error={error} onRetry={reload} />}
      </main>
    );
  }

  const finished = session.endedAt !== null;
  return (
    <main>
      <h1 ref={heading} tabIndex={-1}>
        {session.title ?? (finished ? "Session" : "Session in progress")}
      </h1>
      <SessionDetails session={session} onChanged={reload} />
      <label className="inline">
        <input
          type="checkbox"
          checked={session.deload}
          disabled={runner.busy}
          onChange={(e) => {
            const deload = e.target.checked;
            void runner.perform(
              `deload ${String(deload)}`,
              action((commandId) => writes.setDeload(commandId, id, deload)),
              reload,
            );
          }}
        />
        This is a deload session
      </label>

      {verdicts !== null && <VerdictPanel verdicts={verdicts} names={names} focus={justFinished} />}

      {session.entries.map((entry) => (
        <EntryCard
          key={entry.id}
          session={session}
          entry={entry}
          exercise={exercises?.find((e) => e.id === entry.exercise)}
          stale={error !== null}
          justAdded={entry.id === justAdded}
          onChanged={reload}
          onRemoved={() => {
            heading.current?.focus();
            reload();
          }}
          onExercisesChanged={onExercisesChanged}
          onTargetsDone={focusNext}
        />
      ))}
      <AddExercise
        session={id}
        exercises={exercises}
        onExercisesChanged={onExercisesChanged}
        onAdded={(entry) => {
          setJustAdded(entry);
          reload();
        }}
      />

      {runner.failure !== null && (
        <ErrorNotice error={runner.failure.error} busy={runner.busy} onRetry={runner.retry} onDismiss={runner.dismiss} />
      )}
      {again.runner.failure !== null && (
        <ErrorNotice
          error={again.runner.failure.error}
          busy={again.runner.busy}
          onRetry={again.runner.retry}
          onDismiss={again.runner.dismiss}
        />
      )}
      {error !== null && <ErrorNotice error={error} onRetry={reload} />}

      <div className="actions session-actions">
        {!finished && (
          <FinishSession
            session={session}
            names={names}
            onFinished={() => {
              setJustFinished(true);
              reload();
            }}
            onUnsure={reload}
          />
        )}
        {finished && onStartedAgain !== undefined && (
          <button
            type="button"
            className="primary"
            disabled={again.runner.busy}
            onClick={() => {
              again.start(id);
            }}
          >
            Start again
          </button>
        )}
        <button type="button" className="secondary" onClick={onClose}>
          {finished ? "Done" : "Leave for now"}
        </button>
        <DeleteButton
          text="Delete session"
          label="Delete session"
          question={deleteQuestion(session)}
          target={id}
          send={(commandId) => writes.deleteSession(commandId, id)}
          onDeleted={onDeleted}
          onUnsure={reload}
        />
      </div>
    </main>
  );
}

interface Props {
  readonly active: string | null;
  /** `null` until the list has been read. */
  readonly exercises: readonly ExerciseDto[] | null;
  readonly names: ReadonlyMap<string, string>;
  readonly onExercisesChanged: () => void;
  readonly onActiveChange: (session: string | null) => void;
}

export function Session({ active, exercises, names, onExercisesChanged, onActiveChange }: Props) {
  if (active === null) {
    return <StartSession names={names} onOpen={onActiveChange} />;
  }
  const close = () => {
    onActiveChange(null);
  };
  return (
    <ActiveSession
      key={active}
      session={active}
      exercises={exercises}
      names={names}
      onExercisesChanged={onExercisesChanged}
      onClose={close}
      onDeleted={close}
    />
  );
}
