/**
 * Logging a session: start it, add exercises, log sets, mark it as a
 * deload, finish it, and see the verdict panel (the walking skeleton).
 */
import { type SubmitEvent, useState } from "react";

import type { ExerciseDto } from "../bindings";
import { ErrorNotice } from "../ErrorNotice";
import { formatWhen } from "../format";
import { action, writes } from "../ipc";
import { SessionDetails } from "../SessionDetails";
import { useAction } from "../useAction";
import { useSession } from "../useSession";
import { VerdictPanel } from "../verdict/VerdictPanel";
import { LogSetForm } from "./LogSetForm";

interface StartProps {
  readonly onStarted: (session: string) => void;
}

function StartSession({ onStarted }: StartProps) {
  const [title, setTitle] = useState("");
  const runner = useAction();

  function submit(event: SubmitEvent) {
    event.preventDefault();
    const session = { title: title.trim() === "" ? null : title };
    void runner.perform(
      JSON.stringify(session),
      action((commandId) => writes.startSession(commandId, session)),
      onStarted,
    );
  }

  return (
    <main>
      <h1>Log a session</h1>
      <form onSubmit={submit} className="panel" aria-label="Start a session">
        <label>
          Title (optional)
          <input
            value={title}
            maxLength={100}
            onChange={(e) => {
              setTitle(e.target.value);
            }}
          />
        </label>
        {runner.failure !== null && (
          <ErrorNotice error={runner.failure.error} busy={runner.busy} onRetry={runner.retry} onDismiss={runner.dismiss} />
        )}
        <button type="submit" disabled={runner.busy}>
          Start session
        </button>
      </form>
    </main>
  );
}

interface ActiveProps {
  readonly session: string;
  readonly exercises: readonly ExerciseDto[];
  readonly names: ReadonlyMap<string, string>;
  readonly onClose: () => void;
}

/** A session being logged, or a finished one being reviewed. */
export function ActiveSession({ session: id, exercises, names, onClose }: ActiveProps) {
  const { session, verdicts, error, reload } = useSession(id);
  const [choice, setChoice] = useState("");
  const runner = useAction();

  if (session === null) {
    return error === null ? <p>Loading the session…</p> : <ErrorNotice error={error} onRetry={reload} />;
  }

  const pick = choice === "" ? exercises[0]?.id : choice;
  function addExercise(event: SubmitEvent) {
    event.preventDefault();
    if (pick === undefined) {
      return;
    }
    void runner.perform(
      `add ${pick}`,
      action((commandId) => writes.addExercise(commandId, id, pick)),
      reload,
    );
  }

  const finished = session.endedAt !== null;
  return (
    <main>
      <h1>{session.title ?? (finished ? "Session" : "Session in progress")}</h1>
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

      <SessionDetails session={session} names={names} />
      {session.entries.map((entry) => (
        <LogSetForm
          key={entry.id}
          session={id}
          entry={entry.id}
          exerciseName={names.get(entry.exercise) ?? "exercise"}
          onLogged={reload}
        />
      ))}

      {exercises.length === 0 ? (
        <p className="muted">Create an exercise first, on the Exercises screen.</p>
      ) : (
        <form onSubmit={addExercise} aria-label="Add an exercise" className="inline-form">
          <label>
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
        </form>
      )}

      {runner.failure !== null && (
        <ErrorNotice error={runner.failure.error} busy={runner.busy} onRetry={runner.retry} onDismiss={runner.dismiss} />
      )}
      {error !== null && <ErrorNotice error={error} onRetry={reload} />}

      <div className="actions">
        {!finished && (
          <button
            type="button"
            disabled={runner.busy}
            onClick={() => {
              void runner.perform(
                "finish",
                action((commandId) => writes.finishSession(commandId, id)),
                reload,
              );
            }}
          >
            Finish session
          </button>
        )}
        <button type="button" className="secondary" onClick={onClose}>
          {finished ? "Done" : "Leave for now"}
        </button>
      </div>

      {verdicts !== null && <VerdictPanel verdicts={verdicts} names={names} />}
    </main>
  );
}

interface Props {
  readonly active: string | null;
  readonly exercises: readonly ExerciseDto[];
  readonly names: ReadonlyMap<string, string>;
  readonly onActiveChange: (session: string | null) => void;
}

export function Session({ active, exercises, names, onActiveChange }: Props) {
  if (active === null) {
    return <StartSession onStarted={onActiveChange} />;
  }
  return (
    <ActiveSession
      key={active}
      session={active}
      exercises={exercises}
      names={names}
      onClose={() => {
        onActiveChange(null);
      }}
    />
  );
}
