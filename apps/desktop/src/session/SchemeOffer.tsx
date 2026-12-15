/**
 * One quiet line for an exercise without a progression scheme: without one
 * there is nothing to aim for, and setting it shouldn't mean leaving the
 * workout.
 */
import { useState } from "react";

import type { ExerciseDto, WeightUnitDto } from "../bindings";
import { writes } from "../ipc";
import { ExerciseForm } from "../screens/ExerciseForm";
import { useReturnFocus } from "../useReturnFocus";

interface Props {
  readonly exercise: ExerciseDto;
  /** The unit it is logged in, if known. */
  readonly unit: WeightUnitDto | null;
  readonly onSaved: () => void;
}

export function SchemeOffer({ exercise, unit, onSaved }: Props) {
  const [editing, setEditing] = useState(false);
  const [saved, setSaved] = useState(false);
  const button = useReturnFocus<HTMLButtonElement>(editing);
  if (saved) {
    /* Gone at once, so it doesn't take focus back before the target arrives. */
    return null;
  }
  if (editing) {
    return (
      <ExerciseForm
        title={`Set a rep range for ${exercise.name}`}
        submitLabel="Save"
        exercise={exercise}
        offerScheme={unit ?? "lb"}
        send={(commandId, changes) => writes.updateExercise(commandId, exercise.id, changes)}
        onSaved={() => {
          setSaved(true);
          onSaved();
        }}
        onCancel={(unsure) => {
          setEditing(false);
          if (unsure) {
            onSaved();
          }
        }}
      />
    );
  }
  return (
    <p className="muted small scheme-offer">
      No target without a rep range.{" "}
      <button
        ref={button}
        type="button"
        className="link"
        aria-label={`Set a rep range for ${exercise.name}`}
        onClick={() => {
          setEditing(true);
        }}
      >
        Set a rep range
      </button>
    </p>
  );
}
