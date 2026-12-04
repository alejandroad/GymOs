/**
 * Logging a session: start it, add exercises, log and correct sets, mark it
 * as a deload, finish it, and see the verdict panel.
 */
import { type SubmitEvent, useEffect, useRef, useState } from "react";

import type { ExerciseDto, SessionDto, SessionHeaderDto } from "../bindings";
import { DeleteButton } from "../DeleteButton";
import { ErrorNotice } from "../ErrorNotice";
import { formatDay, formatWhen } from "../format";
import { action, reads, writes } from "../ipc";
import { EntryCard } from "../session/EntryCard";
import { useAction } from "../useAction";
import { useReturnFocus } from "../useReturnFocus";
import { useSession } from "../useSession";
import { VerdictPanel } from "../verdict/VerdictPanel";
import { ExerciseForm } from "./ExerciseForm";

interface StartProps {
  /** Opens a session: the one just started, or the unfinished one. */
  readonly onOpen: (session: string) => void;
}

function StartSession({ onOpen }: StartProps) {
  const [title, setTitle] = useState("");
  const [unfinished, setUnfinished] = useState<SessionHeaderDto | null>(null);
  const runner = useAction();

  /* Left for now: offer the way back. Not finding one is not worth an error. */
  useEffect(() => {
    const stale = new AbortController();
    void reads.unfinishedSession().then((found) => {
      if (!stale.signal.aborted && found.ok) {
        setUnfinished(found.value);
      }
    });
    return () => {
      stale.abort();
    };
  }, []);

  function submit(event: SubmitEvent) {
    event.preventDefault();
    const session = { title: title.trim() === "" ? null : title };
    void runner.perform(
      JSON.stringify(session),
      action((commandId) => writes.startSession(commandId, session)),
      onOpen,
    );
  }

  return (
    <main>
      <h1 tabIndex={-1}>Log a session</h1>
      {unfinished !== null && (
        <section className="card resume" aria-label="Session in progress">
          <p>You have a session in progress, started {formatWhen(unfinished.startedAt)}.</p>
          <button
            type="button"
            onClick={() => {
              onOpen(unfinished.id);
            }}
          >
            Resume session
          </button>
        </section>
      )}
      <form onSubmit={submit} className="card stacked" aria-label="Start a session">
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
        {runner.failure !== null && (
          <ErrorNotice error={runner.failure.error} busy={runner.busy} onRetry="submit" onDismiss={runner.dismiss} />
        )}
        <div className="actions">
          <button type="submit" disabled={runner.busy}>
            Start session
          </button>
        </div>
      </form>
    </main>
  );
}

interface AddExerciseProps {
  readonly session: string;
  /** `null` until the list has been read. */
  readonly exercises: readonly ExerciseDto[] | null;
  readonly onAdded: (entry: string) => void;
  /** Reads the exercise list again, after one is created here. */
  readonly onExercisesChanged: () => void;
}

/** Adds an exercise to the session, creating it first if it's new. */
function AddExercise({ session, exercises, onAdded, onExercisesChanged }: AddExerciseProps) {
  const [choice, setChoice] = useState("");
  const [creating, setCreating] = useState(false);
  const newButton = useReturnFocus<HTMLButtonElement>(creating);
  const runner = useAction();
  const pick = choice === "" ? exercises?.[0]?.id : choice;

  function add(exercise: string) {
    void runner.perform(
      `add ${exercise}`,
      action((commandId) => writes.addExercise(commandId, session, exercise)),
      onAdded,
    );
  }
  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (pick !== undefined) {
      add(pick);
    }
  }
  const failure = (onRetry: "submit" | (() => void)) =>
    runner.failure !== null && (
      <ErrorNotice error={runner.failure.error} busy={runner.busy} onRetry={onRetry} onDismiss={runner.dismiss} />
    );

  /* Not the same as having none: creating one now could duplicate it. */
  if (exercises === null) {
    return <p className="muted">Loading your exercises…</p>;
  }
  if (creating || exercises.length === 0) {
    const close = () => {
      setCreating(false);
    };
    return (
      <>
        <ExerciseForm
          title="New exercise"
          submitLabel="Create and add"
          exercise={null}
          send={(commandId, { name, scheme }) => writes.createExercise(commandId, { name, mode: "weightReps", scheme })}
          onSaved={(created) => {
            close();
            /* Also what "Try again" adds if only this second step fails. */
            setChoice(created);
            onExercisesChanged();
            add(created);
          }}
          {...(exercises.length === 0 ? {} : {
                onCancel: (unsure: boolean) => {
                  close();
                  if (unsure) {
                    onExercisesChanged();
                  }
                },
              })}
        />
        {failure(runner.retry)}
      </>
    );
  }
  return (
    <form onSubmit={submit} aria-label="Add an exercise" className="card inline-form">
      <label className="field">
        Exercise
        <select
          value={pick ?? ""}
          onChange={(e) => {
            setChoice(e.target.value);
          }}
        >
          {exercises.map((e) => (
            <option key={e.id} value={e.id}>
              {e.name}
            </option>
          ))}
        </select>
      </label>
      <button type="submit" disabled={runner.busy}>
        Add exercise
      </button>
      <button
        ref={newButton}
        type="button"
        className="quiet"
        onClick={() => {
          setCreating(true);
        }}
      >
        New exercise
      </button>
      {failure("submit")}
    </form>
  );
}

/** "Delete Push day from Fri, 4 Dec 2026, with 3 exercises and 9 sets?" */
function deleteQuestion(session: SessionDto): string {
  const count = (n: number, one: string) => `${String(n)} ${n === 1 ? one : `${one}s`}`;
  const sets = session.entries.reduce((total, entry) => total + entry.sets.length, 0);
  const what = session.title ?? "the session";
  return `Delete ${what} from ${formatDay(session.startedAt)}, with ${count(session.entries.length, "exercise")} and ${count(sets, "set")}?`;
}

interface ActiveProps {
  readonly session: string;
  /** `null` until the list has been read. */
  readonly exercises: readonly ExerciseDto[] | null;
  readonly names: ReadonlyMap<string, string>;
  readonly onExercisesChanged: () => void;
  readonly onClose: () => void;
  readonly onDeleted: () => void;
}

/** A session being logged, or a finished one being reviewed. */
export function ActiveSession({ session: id, exercises, names, onExercisesChanged, onClose, onDeleted }: ActiveProps) {
  const { session, verdicts, error, reload } = useSession(id);
  const heading = useRef<HTMLHeadingElement>(null);
  /* Finished here, rather than opened to review: show the verdict at once. */
  const [justFinished, setJustFinished] = useState(false);
  const [justAdded, setJustAdded] = useState<string | null>(null);
  const runner = useAction();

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
      <p className="muted">
        Started {formatWhen(session.startedAt)}
        {session.endedAt !== null && <> · finished {formatWhen(session.endedAt)}</>}
      </p>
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
          name={names.get(entry.exercise) ?? "Exercise"}
          justAdded={entry.id === justAdded}
          onChanged={reload}
          onRemoved={() => {
            heading.current?.focus();
            reload();
          }}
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
      {error !== null && <ErrorNotice error={error} onRetry={reload} />}

      <div className="actions session-actions">
        {!finished && (
          <button
            type="button"
            className="primary"
            disabled={runner.busy}
            onClick={() => {
              void runner.perform(
                "finish",
                action((commandId) => writes.finishSession(commandId, id)),
                () => {
                  setJustFinished(true);
                  reload();
                },
              );
            }}
          >
            Finish session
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
    return <StartSession onOpen={onActiveChange} />;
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
