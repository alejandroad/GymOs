/** Runs: log one, and every run so far, newest first (product §3.6). */
import { useRef, useState } from "react";

import type { DistanceUnitDto, RunCursorDto, RunDto } from "../bindings";
import { DeleteButton } from "../DeleteButton";
import { ErrorNotice } from "../ErrorNotice";
import { formatDay, formatDuration, formatWhen } from "../format";
import { type Outcome, reads, writes } from "../ipc";
import { RunForm } from "../runs/RunForm";
import { useDistanceUnit } from "../runs/useDistanceUnit";
import { type Page, usePages } from "../usePages";
import { useReturnFocus } from "../useReturnFocus";

async function readRuns(cursor: RunCursorDto | null, limit: number): Promise<Outcome<Page<RunDto, RunCursorDto>>> {
  const page = await reads.listRuns(cursor, limit);
  return page.ok ? { ok: true, value: { items: page.value.runs, next: page.value.next } } : page;
}

/** The optional details worth a glance: "Treadmill", "Effort 7 of 10", "151 bpm". */
function glance(run: RunDto): string[] {
  const details: string[] = [];
  if (run.environment === "indoor") {
    details.push("Treadmill");
  }
  if (run.effort !== null) {
    details.push(`Effort ${String(run.effort)} of 10`);
  }
  if (run.averageHeartRate !== null) {
    details.push(`${String(run.averageHeartRate)} bpm`);
  }
  if (run.elevationMetres !== null) {
    details.push(`${String(run.elevationMetres)} m climbed`);
  }
  return details;
}

interface RowProps {
  readonly run: RunDto;
  readonly unit: DistanceUnitDto;
  readonly onEdited: () => void;
  readonly onDeleted: () => void;
}

function Row({ run, unit, onEdited, onDeleted }: RowProps) {
  const [editing, setEditing] = useState(false);
  const editButton = useReturnFocus<HTMLButtonElement>(editing);
  const close = () => {
    setEditing(false);
  };
  const label = `run from ${formatWhen(run.startedAt)}`;
  const shown = run.distance?.[unit];

  if (editing) {
    return (
      <li className="editing">
        <RunForm
          title="Edit run"
          submitLabel="Save"
          run={run}
          unit={unit}
          send={(commandId, { startedAt, values }) =>
            writes.editRun(commandId, run.id, startedAt ?? run.startedAt, values)
          }
          onSaved={() => {
            close();
            onEdited();
          }}
          onCancel={(unsure) => {
            close();
            if (unsure) {
              onEdited();
            }
          }}
        />
      </li>
    );
  }
  return (
    <li className="run">
      <div className="run-when">
        <span>{formatDay(run.startedAt)}</span>
        {run.title !== null && <strong>{run.title}</strong>}
      </div>
      <div className="run-numbers">
        {shown !== undefined && (
          <span className="metrics">
            {shown.distance} {unit}
          </span>
        )}
        <span className="metrics">{formatDuration(run.seconds)}</span>
        {shown !== undefined && (
          <span className="muted">
            {shown.pace} /{unit}
          </span>
        )}
      </div>
      <span className="muted details">
        {glance(run).map((detail) => (
          <span key={detail}>{detail}</span>
        ))}
        {run.note !== null && <span className="note">{run.note}</span>}
      </span>
      <button
        ref={editButton}
        type="button"
        className="quiet"
        aria-label={`Edit ${label}`}
        onClick={() => {
          setEditing(true);
        }}
      >
        Edit
      </button>
      <DeleteButton
        text="Delete"
        label={`Delete ${label}`}
        question={`Delete the ${label}${shown === undefined ? "" : `, ${shown.distance} ${unit}`}?`}
        target={run.id}
        send={(commandId) => writes.deleteRun(commandId, run.id)}
        onDeleted={onDeleted}
        onUnsure={onEdited}
      />
    </li>
  );
}

export function Runs() {
  const heading = useRef<HTMLHeadingElement>(null);
  const [unit, setUnit] = useDistanceUnit();
  const { items, loaded, loading, error, hasMore, more, retry, reload } = usePages(readRuns);
  return (
    <main>
      <header className="title-row">
        <h1 ref={heading} tabIndex={-1}>
          Runs
        </h1>
        <label className="inline muted">
          Show in
          <select
            value={unit}
            onChange={(e) => {
              setUnit(e.target.value === "km" ? "km" : "mi");
            }}
          >
            <option value="mi">miles</option>
            <option value="km">kilometres</option>
          </select>
        </label>
      </header>
      <RunForm
        title="Log a run"
        submitLabel="Log run"
        run={null}
        unit={unit}
        send={(commandId, { startedAt, values }) => writes.logRun(commandId, startedAt, values)}
        onSaved={reload}
      />
      {error !== null && <ErrorNotice error={error} busy={loading} onRetry={retry} />}
      {loaded && items.length === 0 && <p className="muted">No runs yet.</p>}
      <ul aria-label="Runs" className="list">
        {items.map((run) => (
          <Row
            key={run.id}
            run={run}
            unit={unit}
            onEdited={reload}
            onDeleted={() => {
              heading.current?.focus();
              reload();
            }}
          />
        ))}
      </ul>
      {hasMore && (
        <button type="button" className="secondary" disabled={loading} onClick={more}>
          Show older runs
        </button>
      )}
    </main>
  );
}
