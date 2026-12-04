/**
 * Logging one weight × reps set into a session entry: load, unit, reps,
 * set type and an optional RPE or RIR.
 *
 * Each submission is one action with its own command ID; "Try again" after
 * a failure resends that same ID, so a set is never logged twice (S-7).
 */
import { type SubmitEvent, useRef, useState } from "react";

import { ErrorNotice } from "../ErrorNotice";
import { action, writes } from "../ipc";
import { EMPTY_SET, type SetDraft, type StartingLoad, toSet } from "../session/setDraft";
import { SetFields } from "../session/SetFields";
import { useAction } from "../useAction";

interface Props {
  readonly session: string;
  readonly entry: string;
  readonly exerciseName: string;
  /** The load and unit shown until the user types their own. */
  readonly start: StartingLoad;
  /** Puts the cursor in the form when it appears because the user asked for it. */
  readonly autoFocus?: boolean;
  readonly onLogged: () => void;
}

export function LogSetForm({ session, entry, exerciseName, start, autoFocus = false, onLogged }: Props) {
  const [typed, setTyped] = useState<Partial<SetDraft>>({});
  /* After logging, the entry's last set as it was before: the typed load is
   * dropped once the new set shows up there, and not before. */
  const [logged, setLogged] = useState<{ readonly previous: string | null } | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const reps = useRef<HTMLInputElement>(null);
  const runner = useAction();

  if (logged !== null && logged.previous !== start.previous) {
    setLogged(null);
    const kept = { ...typed };
    delete kept.load;
    delete kept.unit;
    setTyped(kept);
  }
  const draft: SetDraft = { ...EMPTY_SET, load: start.load, unit: start.unit, ...typed };

  function submit(event: SubmitEvent) {
    event.preventDefault();
    const set = toSet(draft);
    if (typeof set === "string") {
      setProblem(set);
      return;
    }
    setProblem(null);
    void runner.perform(
      JSON.stringify(set),
      action((commandId) => writes.logSet(commandId, session, entry, set)),
      () => {
        setTyped((t) => ({ ...t, reps: "" }));
        setLogged({ previous: start.previous });
        /* The next set usually differs only in its reps. */
        reps.current?.focus();
        onLogged();
      },
    );
  }

  return (
    <form onSubmit={submit} aria-label={`Log a set of ${exerciseName}`} className="set-form">
      <SetFields
        draft={draft}
        repsRef={reps}
        autoFocus={autoFocus}
        onChange={(changed) => {
          if (changed.load !== undefined || changed.unit !== undefined) {
            /* A typed number keeps the unit it was typed in, and the other
             * way round, even if "last time" arrives afterwards. */
            setTyped((t) => ({ ...t, load: draft.load, unit: draft.unit, ...changed }));
            setLogged(null);
            return;
          }
          setTyped((t) => ({ ...t, ...changed }));
        }}
      />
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
          onRetry="submit"
          onDismiss={() => {
            runner.dismiss();
            /* The set may have been saved before its reply was lost. */
            onLogged();
          }}
        />
      )}
    </form>
  );
}
