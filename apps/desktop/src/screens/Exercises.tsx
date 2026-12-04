/**
 * The exercise catalog: the list, and a form for a new weight × reps
 * exercise with an optional double-progression scheme (T-6: the forms are
 * weight × reps only for now).
 */
import { type SubmitEvent, useState } from "react";

import type { ExerciseDto, NewExerciseDto, WeightUnitDto } from "../bindings";
import { ErrorNotice } from "../ErrorNotice";
import { formatLoad, modeLabel, parseCount, parseLoad } from "../format";
import { action, writes } from "../ipc";
import { useAction } from "../useAction";

interface Props {
  readonly exercises: readonly ExerciseDto[];
  /** Called with the new exercise's ID once it is created. */
  readonly onCreated: (id: string) => void;
}

/** The form's fields, as typed. */
interface Draft {
  name: string;
  withScheme: boolean;
  minReps: string;
  maxReps: string;
  increment: string;
  unit: WeightUnitDto;
}

const EMPTY: Draft = { name: "", withScheme: false, minReps: "6", maxReps: "8", increment: "2.5", unit: "kg" };

/** The payload for a draft, or why it can't be sent yet. */
function toPayload(draft: Draft): NewExerciseDto | string {
  if (!draft.withScheme) {
    return { name: draft.name, mode: "weightReps", scheme: null };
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
  return { name: draft.name, mode: "weightReps", scheme: { minReps, maxReps, increment } };
}

export function Exercises({ exercises, onCreated }: Props) {
  const [draft, setDraft] = useState<Draft>(EMPTY);
  const [problem, setProblem] = useState<string | null>(null);
  const runner = useAction();

  function submit(event: SubmitEvent) {
    event.preventDefault();
    const payload = toPayload(draft);
    if (typeof payload === "string") {
      setProblem(payload);
      return;
    }
    setProblem(null);
    void runner.perform(
      JSON.stringify(payload),
      action((commandId) => writes.createExercise(commandId, payload)),
      (id) => {
        setDraft(EMPTY);
        onCreated(id);
      },
    );
  }

  return (
    <main>
      <h1>Exercises</h1>
      {exercises.length === 0 ? (
        <p className="muted">No exercises yet. Create one to start logging.</p>
      ) : (
        <ul aria-label="Exercises" className="list">
          {exercises.map((e) => (
            <li key={e.id}>
              <strong>{e.name}</strong> <span className="muted">· {modeLabel(e.mode)}</span>
              {e.scheme !== null && (
                <span className="muted">
                  {" "}
                  · {e.scheme.minReps}–{e.scheme.maxReps} reps, +{formatLoad(e.scheme.increment)}
                </span>
              )}
            </li>
          ))}
        </ul>
      )}

      <form onSubmit={submit} className="panel" aria-label="New exercise">
        <h2>New exercise</h2>
        <label>
          Name
          <input
            value={draft.name}
            onChange={(e) => {
              setDraft({ ...draft, name: e.target.value });
            }}
            required
            maxLength={100}
          />
        </label>
        <p className="muted small">Tracked as weight × reps.</p>
        <label className="inline">
          <input
            type="checkbox"
            checked={draft.withScheme}
            onChange={(e) => {
              setDraft({ ...draft, withScheme: e.target.checked });
            }}
          />
          Use double progression
        </label>
        {draft.withScheme && (
          <fieldset>
            <legend>Double progression</legend>
            <label>
              Fewest reps
              <input
                inputMode="numeric"
                value={draft.minReps}
                onChange={(e) => {
                  setDraft({ ...draft, minReps: e.target.value });
                }}
              />
            </label>
            <label>
              Most reps
              <input
                inputMode="numeric"
                value={draft.maxReps}
                onChange={(e) => {
                  setDraft({ ...draft, maxReps: e.target.value });
                }}
              />
            </label>
            <label>
              Load step
              <input
                inputMode="decimal"
                value={draft.increment}
                onChange={(e) => {
                  setDraft({ ...draft, increment: e.target.value });
                }}
              />
            </label>
            <label>
              Unit
              <select
                value={draft.unit}
                onChange={(e) => {
                  setDraft({ ...draft, unit: e.target.value === "lb" ? "lb" : "kg" });
                }}
              >
                <option value="kg">kg</option>
                <option value="lb">lb</option>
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
          <ErrorNotice
            error={runner.failure.error}
            busy={runner.busy}
            onRetry={runner.retry}
            onDismiss={runner.dismiss}
          />
        )}
        <button type="submit" disabled={runner.busy}>
          Create exercise
        </button>
      </form>
    </main>
  );
}
