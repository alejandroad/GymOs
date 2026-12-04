/**
 * A delete button that asks first, in the page (C-5). The question names
 * what would be deleted, focus starts on Cancel, and Escape cancels.
 */
import { useEffect, useId, useRef, useState } from "react";

import { ErrorNotice } from "./ErrorNotice";
import { action, type Outcome } from "./ipc";
import { useAction } from "./useAction";
import { useReturnFocus } from "./useReturnFocus";

interface Props {
  /** The button's accessible name, such as "Delete set 2 of Bench Press". */
  readonly label: string;
  /** The button's visible text. */
  readonly text: string;
  /** What would be deleted, as a question. */
  readonly question: string;
  /** The ID of what would be deleted, so a retry never hits another target. */
  readonly target: string;
  readonly send: (commandId: string) => Promise<Outcome<null>>;
  /** Called once it is deleted. Moves focus, because this button goes away. */
  readonly onDeleted: () => void;
  /** Called when a failed delete is cancelled: it may still have been applied. */
  readonly onUnsure: () => void;
}

export function DeleteButton({ label, text, question, target, send, onDeleted, onUnsure }: Props) {
  const id = useId();
  const [asking, setAsking] = useState(false);
  const trigger = useReturnFocus<HTMLButtonElement>(asking);
  const runner = useAction();

  /* Both buttons are disabled while deleting, which drops keyboard focus. */
  const confirm = useRef<HTMLButtonElement>(null);
  const { failure } = runner;
  useEffect(() => {
    if (failure !== null) {
      confirm.current?.focus();
    }
  }, [failure]);

  function cancel() {
    setAsking(false);
    if (failure !== null) {
      runner.dismiss();
      onUnsure();
    }
  }

  return (
    <>
      <button
        ref={trigger}
        type="button"
        className="quiet danger"
        aria-label={label}
        aria-expanded={asking}
        onClick={() => {
          setAsking(true);
        }}
      >
        {text}
      </button>
      {asking && (
        <div
          role="alertdialog"
          aria-labelledby={`${id}-question`}
          className="confirm"
          onKeyDown={(e) => {
            if (e.key === "Escape" && !runner.busy) {
              cancel();
            }
          }}
        >
          <p id={`${id}-question`}>{question}</p>
          {runner.failure !== null && <ErrorNotice error={runner.failure.error} />}
          <button type="button" className="secondary" autoFocus disabled={runner.busy} onClick={cancel}>
            Cancel
          </button>
          <button
            ref={confirm}
            type="button"
            className="destructive"
            disabled={runner.busy}
            onClick={() => {
              void runner.perform(`delete ${target}`, action(send), onDeleted);
            }}
          >
            {runner.failure === null ? "Delete" : "Try again"}
          </button>
        </div>
      )}
    </>
  );
}
