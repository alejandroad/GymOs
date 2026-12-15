/** One logged set, with its corrections: edit in place, or delete. */
import { type SubmitEvent, useState } from "react";

import type { LoggedSetDto, SetFeedbackDto } from "../bindings";
import { DeleteButton } from "../DeleteButton";
import { ErrorNotice } from "../ErrorNotice";
import { formatEffort, formatMetrics, setTypeLabel } from "../format";
import { action, writes } from "../ipc";
import { useAction } from "../useAction";
import { useReturnFocus } from "../useReturnFocus";
import { feedbackLabel } from "./guideSentences";
import { type SetDraft, toDraft, toSet } from "./setDraft";
import { SetFields } from "./SetFields";

interface EditProps {
  readonly session: string;
  readonly entry: string;
  readonly set: LoggedSetDto;
  readonly label: string;
  readonly initial: SetDraft;
  readonly onSaved: () => void;
  /** `unsure` if a save failed: it may still have been applied. */
  readonly onCancel: (unsure: boolean) => void;
}

function EditSetForm({ session, entry, set, label, initial, onSaved, onCancel }: EditProps) {
  const [draft, setDraft] = useState(initial);
  const [problem, setProblem] = useState<string | null>(null);
  const runner = useAction();
  const change = (changed: Partial<SetDraft>) => {
    setDraft((d) => ({ ...d, ...changed }));
  };

  const cancel = () => {
    onCancel(runner.failure !== null);
  };

  function submit(event: SubmitEvent) {
    event.preventDefault();
    const values = toSet(draft);
    if (typeof values === "string") {
      setProblem(values);
      return;
    }
    setProblem(null);
    void runner.perform(
      `edit ${set.id} ${JSON.stringify(values)}`,
      action((commandId) => writes.editSet(commandId, session, entry, set.id, values)),
      onSaved,
    );
  }

  return (
    <form
      onSubmit={submit}
      aria-label={`Edit ${label}`}
      className="set-form"
      onKeyDown={(e) => {
        if (e.key === "Escape" && !runner.busy) {
          cancel();
        }
      }}
    >
      <SetFields draft={draft} onChange={change} autoFocus />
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
      <button type="submit" disabled={runner.busy}>
        Save
      </button>
      <button type="button" className="secondary" disabled={runner.busy} onClick={cancel}>
        Cancel
      </button>
      {problem !== null && (
        <p role="alert" className="error">
          {problem}
        </p>
      )}
      {runner.failure !== null && (
        <ErrorNotice error={runner.failure.error} busy={runner.busy} onRetry="submit" onDismiss={runner.dismiss} />
      )}
    </form>
  );
}

interface Props {
  readonly session: string;
  readonly entry: string;
  readonly set: LoggedSetDto;
  /** Its place in the entry, from 1. */
  readonly number: number;
  readonly exerciseName: string;
  /** How it compares with last time, if it can be said. */
  readonly feedback: SetFeedbackDto | null;
  readonly onEdited: () => void;
  /** A correction failed and was given up: it may have been applied. */
  readonly onUnsure: () => void;
  readonly onDeleted: () => void;
}

export function SetRow({ session, entry, set, number, exerciseName, feedback, onEdited, onUnsure, onDeleted }: Props) {
  const [editing, setEditing] = useState(false);
  const editButton = useReturnFocus<HTMLButtonElement>(editing);
  const draft = toDraft(set);
  const label = `set ${String(number)} of ${exerciseName}`;

  if (editing && draft !== null) {
    return (
      <li>
        <EditSetForm
          session={session}
          entry={entry}
          set={set}
          label={label}
          initial={draft}
          onSaved={() => {
            setEditing(false);
            onEdited();
          }}
          onCancel={(unsure) => {
            setEditing(false);
            if (unsure) {
              onUnsure();
            }
          }}
        />
      </li>
    );
  }
  return (
    <li className="set-row">
      <span className="metrics">{formatMetrics(set.metrics)}</span>
      <span className="muted details">
        {set.setType !== "working" && <span className="badge">{setTypeLabel(set.setType)}</span>}
        {set.effort !== null && <span>{formatEffort(set.effort)}</span>}
        {feedback !== null && <span className={`feedback feedback-${feedback.result}`}>{feedbackLabel(feedback)}</span>}
        {set.note !== null && <span className="note">{set.note}</span>}
      </span>
      {draft !== null && (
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
      )}
      <DeleteButton
        text="Delete"
        label={`Delete ${label}`}
        question={`Delete ${label}, ${formatMetrics(set.metrics)}?`}
        target={set.id}
        send={(commandId) => writes.deleteSet(commandId, session, entry, set.id)}
        onDeleted={onDeleted}
        onUnsure={onUnsure}
      />
    </li>
  );
}
