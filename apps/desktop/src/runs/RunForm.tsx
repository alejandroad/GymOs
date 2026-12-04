/**
 * Logging a run, or correcting one. Distance and time are enough; the rest
 * is optional and mostly tucked away.
 */
import { type SubmitEvent, useId, useRef, useState } from "react";

import type { DistanceUnitDto, RunDto } from "../bindings";
import { ErrorNotice } from "../ErrorNotice";
import { action, type Outcome } from "../ipc";
import { useAction } from "../useAction";
import { emptyRun, type RunDraft, runDraft, type RunToSave, toRun } from "./runDraft";

interface FieldProps {
  readonly label: string;
  readonly value: string;
  readonly onChange: (value: string) => void;
  readonly placeholder?: string;
  readonly inputMode?: "numeric" | "decimal" | "text";
  readonly size?: number;
}

function Field({ label, value, onChange, placeholder, inputMode = "numeric", size = 6 }: FieldProps) {
  return (
    <label className="field">
      {label}
      <input
        className="number"
        inputMode={inputMode}
        autoComplete="off"
        placeholder={placeholder}
        size={size}
        value={value}
        onChange={(e) => {
          onChange(e.target.value);
        }}
      />
    </label>
  );
}

const EFFORTS = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"];

interface Props<T> {
  /** The form's accessible name and heading. */
  readonly title: string;
  readonly submitLabel: string;
  /** The run being corrected, or `null` for a new one. */
  readonly run: RunDto | null;
  readonly unit: DistanceUnitDto;
  readonly send: (commandId: string, run: RunToSave) => Promise<Outcome<T>>;
  readonly onSaved: () => void;
  /** `unsure` if a save failed: it may still have been applied. */
  readonly onCancel?: (unsure: boolean) => void;
}

export function RunForm<T>({ title, submitLabel, run, unit, send, onSaved, onCancel }: Props<T>) {
  const id = useId();
  const [draft, setDraft] = useState<RunDraft>(run === null ? emptyRun(unit) : runDraft(run, unit));
  /* Choosing another unit for the list changes the form's too, unless a
   * distance is already typed: its number must not change meaning. */
  const [followed, setFollowed] = useState(unit);
  if (followed !== unit) {
    setFollowed(unit);
    if (run === null && draft.distance === "") {
      setDraft({ ...draft, unit });
    }
  }
  const [problem, setProblem] = useState<string | null>(null);
  const distance = useRef<HTMLInputElement>(null);
  const runner = useAction();
  const change = (changed: Partial<RunDraft>) => {
    setDraft((d) => ({ ...d, ...changed }));
  };

  const cancel = () => {
    onCancel?.(runner.failure !== null);
  };

  function submit(event: SubmitEvent) {
    event.preventDefault();
    const toSave = toRun(draft, run);
    if (typeof toSave === "string") {
      setProblem(toSave);
      return;
    }
    setProblem(null);
    void runner.perform(
      `${run?.id ?? "new"} ${JSON.stringify(toSave)}`,
      action((commandId) => send(commandId, toSave)),
      () => {
        if (run === null) {
          setDraft(emptyRun(draft.unit));
          distance.current?.focus();
        }
        onSaved();
      },
    );
  }

  return (
    <form
      onSubmit={submit}
      aria-label={title}
      className="card stacked"
      onKeyDown={(e) => {
        if (e.key === "Escape" && !runner.busy) {
          cancel();
        }
      }}
    >
      <h2>{title}</h2>
      <div className="set-form">
        <div className="field">
          <label htmlFor={`${id}-distance`}>Distance</label>
          <input
            ref={distance}
            id={`${id}-distance`}
            className="number"
            inputMode="decimal"
            autoComplete="off"
            placeholder="3.1"
            size={6}
            autoFocus={run !== null}
            value={draft.distance}
            onChange={(e) => {
              change({ distance: e.target.value });
            }}
          />
        </div>
        <label className="field">
          Unit
          <select
            value={draft.unit}
            onChange={(e) => {
              change({ unit: e.target.value === "km" ? "km" : "mi" });
            }}
          >
            <option value="mi">mi</option>
            <option value="km">km</option>
          </select>
        </label>
        <Field
          label="Time"
          placeholder="25:30"
          inputMode="text"
          size={8}
          value={draft.time}
          onChange={(time) => {
            change({ time });
          }}
        />
        <label className="field">
          Effort
          <select
            value={draft.effort}
            onChange={(e) => {
              change({ effort: e.target.value });
            }}
          >
            <option value="">None</option>
            {EFFORTS.map((n) => (
              <option key={n} value={n}>
                {n} of 10
              </option>
            ))}
          </select>
        </label>
        <label className="field">
          Where
          <select
            value={draft.environment}
            onChange={(e) => {
              const where = e.target.value;
              change({ environment: where === "indoor" || where === "outdoor" ? where : "" });
            }}
          >
            <option value="">Not set</option>
            <option value="outdoor">Outside</option>
            <option value="indoor">Treadmill</option>
          </select>
        </label>
        <label className="field">
          Started{run === null && " (empty if you just finished)"}
          <input
            type="datetime-local"
            value={draft.started}
            onChange={(e) => {
              change({ started: e.target.value });
            }}
          />
        </label>
      </div>
      <details>
        <summary>More details</summary>
        <div className="set-form">
          <label className="field wide">
            Title
            <input
              value={draft.title}
              maxLength={100}
              onChange={(e) => {
                change({ title: e.target.value });
              }}
            />
          </label>
          <Field
            label="Moving time"
            placeholder="24:50"
            inputMode="text"
            size={8}
            value={draft.moving}
            onChange={(moving) => {
              change({ moving });
            }}
          />
          <Field
            label="Average heart rate"
            value={draft.averageHeartRate}
            onChange={(averageHeartRate) => {
              change({ averageHeartRate });
            }}
          />
          <Field
            label="Maximum heart rate"
            value={draft.maxHeartRate}
            onChange={(maxHeartRate) => {
              change({ maxHeartRate });
            }}
          />
          <Field
            label="Elevation gain (m)"
            value={draft.elevation}
            onChange={(elevation) => {
              change({ elevation });
            }}
          />
          <Field
            label="Calories (kcal)"
            value={draft.energy}
            onChange={(energy) => {
              change({ energy });
            }}
          />
          <label className="field wide">
            Note
            <textarea
              rows={2}
              value={draft.note}
              onChange={(e) => {
                change({ note: e.target.value });
              }}
            />
          </label>
        </div>
      </details>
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
