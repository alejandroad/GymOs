/**
 * Logging one weight × reps set into a session entry: with one button if it
 * hit its target (W-5), or typed into the form for anything else.
 *
 * Each submission is one action with its own command ID; "Try again" after
 * a failure resends that same ID, so a set is never logged twice (S-7).
 */
import { type SubmitEvent, useEffect, useRef, useState } from "react";

import type { NewSetDto, SessionEntryDto, SetTypeDto } from "../bindings";
import { ErrorNotice } from "../ErrorNotice";
import { formatMetrics, setTypeLabel } from "../format";
import { action, writes } from "../ipc";
import { noRepeat } from "../noRepeat";
import { EMPTY_SET, type SetDraft, startingLoad, toSet } from "../session/setDraft";
import { SetFields } from "../session/SetFields";
import type { GuideState } from "../session/useGuide";
import { useAction } from "../useAction";

interface Props {
  readonly session: string;
  readonly entry: SessionEntryDto;
  readonly exerciseName: string;
  readonly state: GuideState;
  /** Whether to offer the next target. Not in a finished session: it is done. */
  readonly targets: boolean;
  /** Puts the cursor in the form when it appears because the user asked for it. */
  readonly autoFocus?: boolean;
  readonly onLogged: () => void;
  /** A failure was dismissed: the set may have been saved anyway. */
  readonly onUnsure: () => void;
  /** The last target was logged with its button, so focus has to go on. */
  readonly onTargetsDone: () => void;
}

/** The next target for a set of this type, as the set it would log. */
function nextSet(state: GuideState, setType: SetTypeDto): NewSetDto | null {
  if (state.kind !== "ready" || (setType !== "topSet" && setType !== "working" && setType !== "failure")) {
    return null;
  }
  const next = state.guide.next[setType];
  return next && { setType, metrics: { mode: "weightReps", load: next.load, reps: next.reps }, effort: null, note: null };
}

/** How long a press counts as part of the one before it. */
const SETTLE_MS = 500;

/** The target button's text, and its full name for a screen reader. */
interface ButtonLabel {
  readonly text: string;
  readonly name: string;
}

/**
 * What stays in the form for the next set. Its type and rating don't: a
 * warm-up, a top set or an RPE is said each time, so that nothing is
 * recorded that the user didn't say about this set.
 */
function nextDraft(typed: Partial<SetDraft>): Partial<SetDraft> {
  const kept = { ...typed };
  delete kept.setType;
  delete kept.effort;
  return kept;
}

export function LogSetForm({
  session,
  entry,
  exerciseName,
  state,
  targets,
  autoFocus = false,
  onLogged,
  onUnsure,
  onTargetsDone,
}: Props) {
  const [typed, setTyped] = useState<Partial<SetDraft>>({});
  /* After logging, the entry's last set as it was before: the typed load is
   * dropped once the new set shows up there, and not before. */
  const [logged, setLogged] = useState<{ readonly previous: string | null; readonly lost: boolean } | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const reps = useRef<HTMLInputElement>(null);
  const runner = useAction();
  const targetRunner = useAction();
  const busy = runner.busy || targetRunner.busy;

  const setType = typed.setType ?? EMPTY_SET.setType;
  const next = targets ? nextSet(state, setType) : null;
  const start = startingLoad(
    entry.sets,
    state.kind === "ready" ? state.guide.baseline : null,
    next?.metrics.mode === "weightReps" ? next.metrics : null,
  );
  if (logged !== null && logged.previous !== start.previous) {
    setLogged(null);
    const kept = { ...typed };
    delete kept.load;
    delete kept.unit;
    if (logged.lost) {
      /* The set was saved after all: its reps must not be logged again. */
      delete kept.reps;
    }
    setTyped(kept);
  }
  const draft: SetDraft = { ...EMPTY_SET, load: start.load, unit: start.unit, ...typed };

  /* The button logs what it shows, so after a press it waits until the new
   * set is in the entry and the guide was read with it. */
  const [awaited, setAwaited] = useState<string | null>(null);
  if (awaited !== null && entry.sets.some((set) => set.id === awaited)) {
    setAwaited(null);
  }
  /* For a moment after a set, a second press of Enter is a bounce, not
   * another set. What was pressed stays on the button meanwhile, so focus
   * isn't dropped when there is no next target. */
  const [settling, setSettling] = useState<{ readonly target: ButtonLabel | null } | null>(null);
  useEffect(() => {
    if (settling === null) {
      return;
    }
    const timer = setTimeout(() => {
      setSettling(null);
    }, SETTLE_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [settling]);
  const settled = !busy && awaited === null && settling === null;
  const ready = settled && state.kind === "ready" && state.current;
  /* The form holds another set: the button would log its target and leave
   * what was typed behind. */
  const typedAnother =
    (typed.reps ?? "").trim() !== "" ||
    (draft.scale !== "none" && draft.effort.trim() !== "") ||
    (typed.load !== undefined && (draft.load.trim() !== start.load || draft.unit !== start.unit));

  /* After a press, focus stays on the button while there is a next target.
   * Once there is none the button goes away, and focus with it. */
  const pressed = useRef(false);
  const button = useRef<HTMLButtonElement>(null);
  const done = next === null;
  const failed = settled && state.kind === "failed";
  useEffect(() => {
    if (!pressed.current || !(ready || failed)) {
      return;
    }
    pressed.current = false;
    if (failed) {
      reps.current?.focus();
    } else if (done) {
      onTargetsDone();
    } else if (document.activeElement === document.body) {
      /* It was retried, and the notice with "Try again" is gone. */
      button.current?.focus();
    }
  }, [ready, failed, done, onTargetsDone]);

  function logTarget(set: NewSetDto, target: ButtonLabel | null) {
    if (!ready || typedAnother) {
      return;
    }
    void targetRunner.perform(
      /* With the set's number: two identical sets in a row are two sets. */
      `target ${String(entry.sets.length + 1)} ${JSON.stringify(set)}`,
      action((commandId) => writes.logSet(commandId, session, entry.id, set)),
      (saved) => {
        pressed.current = true;
        setAwaited(saved);
        setSettling({ target });
        setLogged({ previous: start.previous, lost: false });
        setTyped(nextDraft);
        onLogged();
      },
    );
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (settling !== null && draft.reps.trim() === "") {
      /* The bounce of the Enter that just logged a set. Sets typed quickly
       * one after another have reps, and all count. */
      return;
    }
    const set = toSet(draft);
    if (typeof set === "string") {
      setProblem(set);
      return;
    }
    setProblem(null);
    void runner.perform(
      JSON.stringify(set),
      action((commandId) => writes.logSet(commandId, session, entry.id, set)),
      () => {
        setTyped((t) => ({ ...nextDraft(t), reps: "" }));
        setSettling({ target: null });
        setLogged({ previous: start.previous, lost: false });
        /* The next set usually differs only in its reps. */
        reps.current?.focus();
        onLogged();
      },
    );
  }

  const text = next && `Log ${formatMetrics(next.metrics)}${setType === "working" ? "" : `, ${setTypeLabel(setType)}`}`;
  const target =
    text === null ? null : { text, name: `${text}, set ${String(entry.sets.length + 1)} of ${exerciseName}` };
  const shown = target ?? settling?.target ?? null;
  const primary = shown !== null && !typedAnother;
  return (
    <>
      {shown !== null && (
        <button
          ref={button}
          type="button"
          className={`${primary ? "primary" : "secondary"} log-target`}
          data-log-target
          aria-label={shown.name}
          /* Not `disabled`, which would drop keyboard focus between sets. */
          aria-disabled={!ready || typedAnother}
          onKeyDown={noRepeat}
          onClick={(e) => {
            /* The second click of a double-click is not a second set. */
            if (e.detail < 2 && next !== null) {
              logTarget(next, target);
            }
          }}
        >
          {shown.text}
        </button>
      )}
      {targetRunner.failure !== null && (
        <ErrorNotice
          error={targetRunner.failure.error}
          busy={targetRunner.busy}
          onRetry={targetRunner.retry}
          onDismiss={() => {
            targetRunner.dismiss();
            button.current?.focus();
            /* The set may have been saved before its reply was lost. */
            onUnsure();
          }}
        />
      )}
      <form onSubmit={submit} aria-label={`Log a set of ${exerciseName}`} className="set-form">
        <SetFields
          draft={draft}
          repsRef={reps}
          autoFocus={autoFocus}
          onChange={(changed) => {
            setProblem(null);
            if (changed.load !== undefined || changed.unit !== undefined) {
              /* A typed number keeps the unit it was typed in, and the other
               * way round, even if the guide arrives afterwards. */
              setTyped((t) => ({ ...t, load: draft.load, unit: draft.unit, ...changed }));
              setLogged(null);
              return;
            }
            setTyped((t) => ({ ...t, ...changed }));
          }}
        />
        <button type="submit" className={primary ? "secondary" : undefined} disabled={busy}>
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
              reps.current?.focus();
              setLogged({ previous: start.previous, lost: true });
              onUnsure();
            }}
          />
        )}
      </form>
    </>
  );
}
