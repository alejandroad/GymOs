/** The inputs of a weight × reps set, shared by logging and editing. */
import { type FocusEvent as ReactFocusEvent, type RefObject, useId } from "react";

import type { SetTypeDto } from "../bindings";
import { setTypeLabel } from "../format";
import type { SetDraft } from "./setDraft";

const SET_TYPES: readonly SetTypeDto[] = ["working", "warmup", "topSet", "backoff", "drop", "failure"];

interface Props {
  readonly draft: SetDraft;
  readonly onChange: (changed: Partial<SetDraft>) => void;
  readonly repsRef?: RefObject<HTMLInputElement | null>;
  readonly autoFocus?: boolean;
}

/** Typing in a filled field replaces the number, rather than making 100 into 100105. */
function selectAll(event: ReactFocusEvent<HTMLInputElement>): void {
  event.target.select();
}

export function SetFields({ draft, onChange, repsRef, autoFocus = false }: Props) {
  const id = useId();
  return (
    <>
      <div className="field">
        <label htmlFor={`${id}-load`}>Load</label>
        <input
          id={`${id}-load`}
          className="number"
          inputMode="decimal"
          autoComplete="off"
          autoFocus={autoFocus}
          value={draft.load}
          onFocus={selectAll}
          onChange={(e) => {
            onChange({ load: e.target.value });
          }}
          size={6}
        />
      </div>
      <div className="field">
        <label htmlFor={`${id}-unit`}>Unit</label>
        <select
          id={`${id}-unit`}
          value={draft.unit}
          onChange={(e) => {
            onChange({ unit: e.target.value === "lb" ? "lb" : "kg" });
          }}
        >
          <option value="lb">lb</option>
          <option value="kg">kg</option>
        </select>
      </div>
      <div className="field">
        <label htmlFor={`${id}-reps`}>Reps</label>
        <input
          ref={repsRef}
          id={`${id}-reps`}
          className="number"
          inputMode="numeric"
          autoComplete="off"
          value={draft.reps}
          onChange={(e) => {
            onChange({ reps: e.target.value });
          }}
          size={4}
        />
      </div>
      <div className="field">
        <label htmlFor={`${id}-type`}>Set type</label>
        <select
          id={`${id}-type`}
          value={draft.setType}
          onChange={(e) => {
            onChange({ setType: SET_TYPES.find((t) => t === e.target.value) ?? "working" });
          }}
        >
          {SET_TYPES.map((t) => (
            <option key={t} value={t}>
              {setTypeLabel(t)}
            </option>
          ))}
        </select>
      </div>
      <div className="field">
        <label htmlFor={`${id}-scale`}>Effort</label>
        <select
          id={`${id}-scale`}
          value={draft.scale}
          onChange={(e) => {
            const scale = e.target.value;
            onChange({ scale: scale === "rpe" || scale === "rir" ? scale : "none" });
          }}
        >
          <option value="none">None</option>
          <option value="rpe">RPE</option>
          <option value="rir">RIR</option>
        </select>
      </div>
      {draft.scale !== "none" && (
        <div className="field">
          <label htmlFor={`${id}-effort`}>{draft.scale === "rpe" ? "RPE" : "RIR"} value</label>
          <input
            id={`${id}-effort`}
            className="number"
            inputMode="decimal"
            autoComplete="off"
            value={draft.effort}
            onChange={(e) => {
              onChange({ effort: e.target.value });
            }}
            size={4}
          />
        </div>
      )}
    </>
  );
}
