/**
 * Logging one weight × reps set into a session entry: load, unit, reps,
 * set type and an optional RPE or RIR.
 *
 * Each submission is one action with its own command ID; "Try again" after
 * a failure resends that same ID, so a set is never logged twice (S-7).
 */
import { type SubmitEvent, useId, useState } from "react";

import type { EffortDto, NewSetDto, SetTypeDto, WeightUnitDto } from "../bindings";
import { ErrorNotice } from "../ErrorNotice";
import { parseCount, parseLoad, setTypeLabel } from "../format";
import { action, writes } from "../ipc";
import { useAction } from "../useAction";

interface Props {
  readonly session: string;
  readonly entry: string;
  readonly exerciseName: string;
  readonly onLogged: () => void;
}

type Scale = "none" | "rpe" | "rir";

const SET_TYPES: readonly SetTypeDto[] = ["working", "warmup", "topSet", "backoff", "drop", "failure"];

/** "8.5" as RPE half-points (17), exactly; `null` unless whole or .5. */
function parseRpe(text: string): number | null {
  const match = /^(\d{1,2})(?:[.,](0|5))?$/.exec(text.trim());
  if (match === null) {
    return null;
  }
  return Number(match[1]) * 2 + (match[2] === "5" ? 1 : 0);
}

function parseEffort(scale: Scale, text: string): EffortDto | null | "invalid" {
  switch (scale) {
    case "none":
      return null;
    case "rpe": {
      const halfPoints = parseRpe(text);
      return halfPoints === null ? "invalid" : { scale: "rpe", halfPoints };
    }
    case "rir": {
      const reps = parseCount(text);
      return reps === null ? "invalid" : { scale: "rir", reps };
    }
  }
}

export function LogSetForm({ session, entry, exerciseName, onLogged }: Props) {
  const id = useId();
  const [load, setLoad] = useState("");
  const [unit, setUnit] = useState<WeightUnitDto>("kg");
  const [reps, setReps] = useState("");
  const [setType, setSetType] = useState<SetTypeDto>("working");
  const [scale, setScale] = useState<Scale>("none");
  const [effortText, setEffortText] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  const runner = useAction();

  function submit(event: SubmitEvent) {
    event.preventDefault();
    const parsedLoad = parseLoad(load, unit);
    const parsedReps = parseCount(reps);
    const effort = parseEffort(scale, effortText);
    if (parsedLoad === null) {
      setProblem("Enter the load as a number, such as 102.5.");
      return;
    }
    if (parsedReps === null) {
      setProblem("Enter the reps as a whole number.");
      return;
    }
    if (effort === "invalid") {
      setProblem(scale === "rpe" ? "Enter RPE in half steps, such as 8 or 8.5." : "Enter RIR as a whole number.");
      return;
    }
    setProblem(null);
    const set: NewSetDto = {
      setType,
      metrics: { mode: "weightReps", load: parsedLoad, reps: parsedReps },
      effort,
      note: null,
    };
    void runner.perform(
      JSON.stringify(set),
      action((commandId) => writes.logSet(commandId, session, entry, set)),
      () => {
        setReps("");
        onLogged();
      },
    );
  }

  return (
    <form onSubmit={submit} aria-label={`Log a set of ${exerciseName}`} className="set-form">
      <label htmlFor={`${id}-load`}>Load</label>
      <input
        id={`${id}-load`}
        inputMode="decimal"
        value={load}
        onChange={(e) => {
          setLoad(e.target.value);
        }}
        size={6}
      />
      <label htmlFor={`${id}-unit`}>Unit</label>
      <select
        id={`${id}-unit`}
        value={unit}
        onChange={(e) => {
          setUnit(e.target.value === "lb" ? "lb" : "kg");
        }}
      >
        <option value="kg">kg</option>
        <option value="lb">lb</option>
      </select>
      <label htmlFor={`${id}-reps`}>Reps</label>
      <input
        id={`${id}-reps`}
        inputMode="numeric"
        value={reps}
        onChange={(e) => {
          setReps(e.target.value);
        }}
        size={3}
      />
      <label htmlFor={`${id}-type`}>Set type</label>
      <select
        id={`${id}-type`}
        value={setType}
        onChange={(e) => {
          setSetType(SET_TYPES.find((t) => t === e.target.value) ?? "working");
        }}
      >
        {SET_TYPES.map((t) => (
          <option key={t} value={t}>
            {setTypeLabel(t)}
          </option>
        ))}
      </select>
      <label htmlFor={`${id}-scale`}>Effort</label>
      <select
        id={`${id}-scale`}
        value={scale}
        onChange={(e) => {
          const next = e.target.value;
          setScale(next === "rpe" || next === "rir" ? next : "none");
        }}
      >
        <option value="none">None</option>
        <option value="rpe">RPE</option>
        <option value="rir">RIR</option>
      </select>
      {scale !== "none" && (
        <>
          <label htmlFor={`${id}-effort`}>{scale === "rpe" ? "RPE" : "RIR"} value</label>
          <input
            id={`${id}-effort`}
            inputMode="decimal"
            value={effortText}
            onChange={(e) => {
              setEffortText(e.target.value);
            }}
            size={3}
          />
        </>
      )}
      <button type="submit" disabled={runner.busy}>
        Log set
      </button>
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
    </form>
  );
}
