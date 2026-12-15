/**
 * Creating a weight × reps exercise, or changing one: its name and an
 * optional double-progression scheme. The tracking mode is fixed once an
 * exercise exists (DD-15).
 */
import { type SubmitEvent, useState } from "react";

import type { ExerciseChangesDto, ExerciseDto, SchemeDto, WeightUnitDto } from "../bindings";
import { ErrorNotice } from "../ErrorNotice";
import { hundredths, parseCount, parseLoad } from "../format";
import { action, type Outcome } from "../ipc";
import { useAction } from "../useAction";

/** The form's fields, as typed. */
interface Draft {
  name: string;
  withScheme: boolean;
  minReps: string;
  maxReps: string;
  increment: string;
  unit: WeightUnitDto;
}

/** Pounds by default (product D10), and double progression for a new exercise (product §3.2, DD-17). */
const EMPTY: Draft = { name: "", withScheme: true, minReps: "6", maxReps: "8", increment: "5", unit: "lb" };

/** The smallest usual step: two 2.5 lb plates, or two of 1.25 kg. */
const STEP: Readonly<Record<WeightUnitDto, string>> = { lb: "5", kg: "2.5" };

function toDraft(exercise: ExerciseDto, offered: WeightUnitDto | null): Draft {
  if (exercise.scheme === null) {
    const unit = offered ?? EMPTY.unit;
    return { ...EMPTY, name: exercise.name, withScheme: offered !== null, increment: STEP[unit], unit };
  }
  const { minReps, maxReps, increment } = exercise.scheme;
  return {
    name: exercise.name,
    withScheme: true,
    minReps: String(minReps),
    maxReps: String(maxReps),
    increment: hundredths(increment.hundredths),
    unit: increment.unit,
  };
}

/** The scheme for a draft, or why it can't be sent yet. */
function toScheme(draft: Draft): SchemeDto | null | string {
  if (!draft.withScheme) {
    return null;
  }
  const minReps = parseCount(draft.minReps);
  const maxReps = parseCount(draft.maxReps);
  const increment = parseLoad(draft.increment, draft.unit);
  if (minReps === null || maxReps === null) {
    return "Enter the rep range as whole numbers.";
  }
  if (increment === null) {
    return "Enter the load step as a number, such as 2.5.";
  }
  return { minReps, maxReps, increment };
}

interface Props<T> {
  /** The form's accessible name and heading. */
  readonly title: string;
  readonly submitLabel: string;
  /** The exercise being changed, or `null` for a new one. */
  readonly exercise: ExerciseDto | null;
  /** The name a new exercise starts with, if the user already typed one. */
  readonly initialName?: string;
  /** Opens an exercise without a scheme with one filled in, in this unit, because the user asked to set it. */
  readonly offerScheme?: WeightUnitDto | null;
  readonly send: (commandId: string, values: ExerciseChangesDto) => Promise<Outcome<T>>;
  readonly onSaved: (value: T) => void;
  /** `unsure` if a save failed: it may still have been applied. */
  readonly onCancel?: (unsure: boolean) => void;
}

export function ExerciseForm<T>({
  title,
  submitLabel,
  exercise,
  initialName = "",
  offerScheme = null,
  send,
  onSaved,
  onCancel,
}: Props<T>) {
  const [draft, setDraft] = useState<Draft>(exercise === null ? { ...EMPTY, name: initialName.trim() } : toDraft(exercise, offerScheme));
  const [problem, setProblem] = useState<string | null>(null);
  const runner = useAction();
  const change = (changed: Partial<Draft>) => {
    setDraft((d) => ({ ...d, ...changed }));
  };

  const cancel = () => {
    onCancel?.(runner.failure !== null);
  };

  function submit(event: SubmitEvent) {
    event.preventDefault();
    const scheme = toScheme(draft);
    if (typeof scheme === "string") {
      setProblem(scheme);
      return;
    }
    setProblem(null);
    const values: ExerciseChangesDto = { name: draft.name, scheme };
    void runner.perform(
      `${exercise?.id ?? "new"} ${JSON.stringify(values)}`,
      action((commandId) => send(commandId, values)),
      (value) => {
        if (exercise === null) {
          setDraft(EMPTY);
        }
        onSaved(value);
      },
    );
  }

  return (
    <form
      onSubmit={submit}
      className="card stacked"
      aria-label={title}
      onKeyDown={(e) => {
        if (e.key === "Escape" && !runner.busy) {
          cancel();
        }
      }}
    >
      <h2>{title}</h2>
      <label className="field">
        Name
        <input
          value={draft.name}
          onChange={(e) => {
            change({ name: e.target.value });
          }}
          required
          maxLength={100}
          autoFocus={onCancel !== undefined}
        />
      </label>
      <p className="muted small">Tracked as weight × reps.</p>
      <label className="inline">
        <input
          type="checkbox"
          checked={draft.withScheme}
          onChange={(e) => {
            change({ withScheme: e.target.checked });
          }}
        />
        Use double progression
      </label>
      {draft.withScheme && (
        <fieldset>
          <legend>Double progression</legend>
          <label className="field">
            Fewest reps
            <input
              className="number"
              inputMode="numeric"
              value={draft.minReps}
              onChange={(e) => {
                change({ minReps: e.target.value });
              }}
            />
          </label>
          <label className="field">
            Most reps
            <input
              className="number"
              inputMode="numeric"
              value={draft.maxReps}
              onChange={(e) => {
                change({ maxReps: e.target.value });
              }}
            />
          </label>
          <label className="field">
            Load step
            <input
              className="number"
              inputMode="decimal"
              value={draft.increment}
              onChange={(e) => {
                change({ increment: e.target.value });
              }}
            />
          </label>
          <label className="field">
            Unit
            <select
              value={draft.unit}
              onChange={(e) => {
                change({ unit: e.target.value === "lb" ? "lb" : "kg" });
              }}
            >
              <option value="lb">lb</option>
              <option value="kg">kg</option>
            </select>
          </label>
        </fieldset>
      )}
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
          {submitLabel}
        </button>
        {onCancel !== undefined && (
          <button type="button" className="secondary" disabled={runner.busy} onClick={cancel}>
            Cancel
          </button>
        )}
      </div>
    </form>
  );
}
