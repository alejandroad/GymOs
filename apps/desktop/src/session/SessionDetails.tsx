/** What a session is called, when it happened and its note, with a form to correct them. */
import { type SubmitEvent, useState } from "react";

import type { SessionDto } from "../bindings";
import { ErrorNotice } from "../ErrorNotice";
import { formatWhen } from "../format";
import { action, writes } from "../ipc";
import { useAction } from "../useAction";
import { useReturnFocus } from "../useReturnFocus";
import { type SessionDraft, sessionDraft, toChanges } from "./sessionDraft";

interface Props {
  readonly session: SessionDto;
  /** Reads the session again after a change. */
  readonly onChanged: () => void;
}

interface FormProps {
  readonly session: SessionDto;
  readonly onSaved: () => void;
  /** `unsure` if a save failed: it may still have been applied. */
  readonly onCancel: (unsure: boolean) => void;
}

function DetailsForm({ session: current, onSaved, onCancel }: FormProps) {
  /* As it was when the form opened. Finishing it meanwhile isn't a change made here. */
  const [session] = useState(current);
  const [draft, setDraft] = useState(() => sessionDraft(session));
  const [problem, setProblem] = useState<string | null>(null);
  const runner = useAction();
  const change = (changed: Partial<SessionDraft>) => {
    setDraft((d) => ({ ...d, ...changed }));
  };
  const cancel = () => {
    onCancel(runner.failure !== null);
  };

  function submit(event: SubmitEvent) {
    event.preventDefault();
    const changes = toChanges(draft, session);
    if (typeof changes === "string") {
      setProblem(changes);
      return;
    }
    setProblem(null);
    void runner.perform(
      JSON.stringify(changes),
      action((commandId) => writes.editSession(commandId, session.id, changes)),
      onSaved,
    );
  }

  return (
    <form
      onSubmit={submit}
      aria-label="Edit session details"
      className="card set-form"
      onKeyDown={(e) => {
        if (e.key === "Escape" && !runner.busy) {
          cancel();
        }
      }}
    >
      <label className="field wide">
        Title
        <input
          value={draft.title}
          maxLength={100}
          autoFocus
          onChange={(e) => {
            change({ title: e.target.value });
          }}
        />
      </label>
      <label className="field">
        Started
        <input
          type="datetime-local"
          value={draft.started}
          onChange={(e) => {
            change({ started: e.target.value });
          }}
        />
      </label>
      {session.endedAt !== null && (
        <label className="field">
          Ended
          <input
            type="datetime-local"
            value={draft.ended}
            onChange={(e) => {
              change({ ended: e.target.value });
            }}
          />
        </label>
      )}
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
      {problem !== null && (
        <p role="alert" className="error">
          {problem}
        </p>
      )}
      {runner.failure !== null && (
        <ErrorNotice error={runner.failure.error} busy={runner.busy} onRetry="submit" onDismiss={runner.dismiss} />
      )}
      <button type="submit" disabled={runner.busy}>
        Save
      </button>
      <button type="button" className="secondary" disabled={runner.busy} onClick={cancel}>
        Cancel
      </button>
    </form>
  );
}

export function SessionDetails({ session, onChanged }: Props) {
  const [editing, setEditing] = useState(false);
  const editButton = useReturnFocus<HTMLButtonElement>(editing);
  if (editing) {
    return (
      <DetailsForm
        session={session}
        onSaved={() => {
          setEditing(false);
          onChanged();
        }}
        onCancel={(unsure) => {
          setEditing(false);
          if (unsure) {
            onChanged();
          }
        }}
      />
    );
  }
  return (
    <>
      <p className="muted details-row">
        <span>
          Started {formatWhen(session.startedAt)}
          {session.endedAt !== null && <> · finished {formatWhen(session.endedAt)}</>}
        </span>
        <button
          ref={editButton}
          type="button"
          className="quiet"
          onClick={() => {
            setEditing(true);
          }}
        >
          Edit details
        </button>
      </p>
      {session.note !== null && <p className="note">{session.note}</p>}
    </>
  );
}
