/**
 * The exercise catalog: the list, changing an exercise, and creating one
 * (T-6: the forms are weight × reps only for now).
 */
import { useState } from "react";

import type { ExerciseDto } from "../bindings";
import { formatLoad, modeLabel } from "../format";
import { writes } from "../ipc";
import { useReturnFocus } from "../useReturnFocus";
import { ExerciseForm } from "./ExerciseForm";

interface RowProps {
  readonly exercise: ExerciseDto;
  readonly onChanged: () => void;
}

function Row({ exercise, onChanged }: RowProps) {
  const [editing, setEditing] = useState(false);
  const editButton = useReturnFocus<HTMLButtonElement>(editing);
  const close = () => {
    setEditing(false);
  };
  if (editing) {
    return (
      <li className="editing">
        <ExerciseForm
          title={`Edit ${exercise.name}`}
          submitLabel="Save"
          exercise={exercise}
          send={(commandId, changes) => writes.updateExercise(commandId, exercise.id, changes)}
          onSaved={() => {
            close();
            onChanged();
          }}
          onCancel={(unsure) => {
            close();
            if (unsure) {
              onChanged();
            }
          }}
        />
      </li>
    );
  }
  return (
    <li>
      <strong>{exercise.name}</strong> <span className="muted">· {modeLabel(exercise.mode)}</span>
      {exercise.scheme !== null && (
        <span className="muted">
          {" "}
          · {exercise.scheme.minReps}–{exercise.scheme.maxReps} reps, +{formatLoad(exercise.scheme.increment)}
        </span>
      )}
      <button
        ref={editButton}
        type="button"
        className="quiet end"
        aria-label={`Edit ${exercise.name}`}
        onClick={() => {
          setEditing(true);
        }}
      >
        Edit
      </button>
    </li>
  );
}

interface Props {
  /** `null` until the list has been read. */
  readonly exercises: readonly ExerciseDto[] | null;
  /** Called after an exercise is created or changed, to read the list again. */
  readonly onChanged: () => void;
}

export function Exercises({ exercises, onChanged }: Props) {
  return (
    <main>
      <h1 tabIndex={-1}>Exercises</h1>
      {exercises?.length === 0 ? (
        <p className="muted">No exercises yet. Create one to start logging.</p>
      ) : (
        <ul aria-label="Exercises" className="list">
          {exercises?.map((e) => (
            <Row key={e.id} exercise={e} onChanged={onChanged} />
          ))}
        </ul>
      )}
      <ExerciseForm
        title="New exercise"
        submitLabel="Create exercise"
        exercise={null}
        send={(commandId, { name, scheme }) => writes.createExercise(commandId, { name, mode: "weightReps", scheme })}
        onSaved={onChanged}
      />
    </main>
  );
}
