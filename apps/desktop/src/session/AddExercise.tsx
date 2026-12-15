/**
 * Adding an exercise to a session: type to find it, Enter adds the first
 * match, and what doesn't exist yet can be created with the name already
 * filled in.
 */
import { type SubmitEvent, useId, useState } from "react";

import type { ExerciseDto } from "../bindings";
import { ErrorNotice } from "../ErrorNotice";
import { action, writes } from "../ipc";
import { ExerciseForm } from "../screens/ExerciseForm";
import { useAction } from "../useAction";
import { useReturnFocus } from "../useReturnFocus";
import { findExercises } from "./findExercises";

/** How many matches are shown; typing more narrows them down. */
const SHOWN = 8;

interface Props {
  readonly session: string;
  /** `null` until the list has been read. */
  readonly exercises: readonly ExerciseDto[] | null;
  readonly onAdded: (entry: string) => void;
  /** Reads the exercise list again, after one is created here. */
  readonly onExercisesChanged: () => void;
}

export function AddExercise({ session, exercises, onAdded, onExercisesChanged }: Props) {
  const hint = useId();
  const [typed, setTyped] = useState("");
  const [creating, setCreating] = useState(false);
  const createButton = useReturnFocus<HTMLButtonElement>(creating);
  const runner = useAction();

  function add(exercise: string) {
    void runner.perform(
      `add ${exercise}`,
      action((commandId) => writes.addExercise(commandId, session, exercise)),
      (entry) => {
        setTyped("");
        onAdded(entry);
      },
    );
  }
  const failure = runner.failure !== null && (
    <ErrorNotice
      error={runner.failure.error}
      busy={runner.busy}
      onRetry={runner.retry}
      onDismiss={runner.dismiss}
    />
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
          initialName={typed}
          send={(commandId, { name, scheme }) => writes.createExercise(commandId, { name, mode: "weightReps", scheme })}
          onSaved={(created) => {
            close();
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
        {failure}
      </>
    );
  }

  const { matches, exact } = findExercises(exercises, typed);
  const first = typed.trim() === "" ? undefined : matches[0];
  const more = matches.length - SHOWN;
  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (runner.busy || typed.trim() === "") {
      return;
    }
    if (first === undefined) {
      setCreating(true);
    } else {
      add(first.id);
    }
  }
  return (
    <form onSubmit={submit} aria-label="Exercise picker" className="card stacked">
      <label className="field">
        Add an exercise
        <input
          value={typed}
          maxLength={100}
          autoComplete="off"
          placeholder="Type to find one, such as bench"
          aria-describedby={hint}
          onChange={(e) => {
            setTyped(e.target.value);
          }}
        />
      </label>
      <p id={hint} role="status" className="muted small">
        {typed.trim() !== "" &&
          (first === undefined ? "No exercise matches. Enter creates it." : `Enter adds ${first.name}.`)}
      </p>
      <ul aria-label="Exercises to add" className="choices">
        {matches.slice(0, SHOWN).map((exercise) => (
          <li key={exercise.id}>
            <button
              type="button"
              className="secondary"
              aria-label={`Add ${exercise.name}`}
              disabled={runner.busy}
              onClick={() => {
                add(exercise.id);
              }}
            >
              {exercise.name}
            </button>
          </li>
        ))}
        {!exact && (
          <li>
            <button
              ref={createButton}
              type="button"
              className="quiet"
              disabled={runner.busy}
              onClick={() => {
                setCreating(true);
              }}
            >
              {typed.trim() === "" ? "New exercise" : `Create “${typed.trim()}”`}
            </button>
          </li>
        )}
      </ul>
      {more > 0 && (
        <p className="muted small">
          {String(more)} more. Type to find {more === 1 ? "it" : "them"}.
        </p>
      )}
      {failure}
    </form>
  );
}
