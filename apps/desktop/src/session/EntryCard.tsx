/**
 * One exercise in a session, read top to bottom: last time, what to beat,
 * the sets logged so far with how each compares, and the next one.
 */
import { useRef, useState } from "react";

import type { ExerciseDto, LoggedSetDto, SessionDto, SessionEntryDto, WeightUnitDto } from "../bindings";
import { DeleteButton } from "../DeleteButton";
import { modeLabel } from "../format";
import { writes } from "../ipc";
import { LogSetForm } from "../screens/LogSetForm";
import { feedbackLabel } from "./guideSentences";
import { LastTime } from "./LastTime";
import { SchemeOffer } from "./SchemeOffer";
import { SetRow } from "./SetRow";
import { Target } from "./Target";
import { type GuideState, useGuide } from "./useGuide";

interface Props {
  readonly session: SessionDto;
  readonly entry: SessionEntryDto;
  /** `undefined` until the exercise list has been read. */
  readonly exercise: ExerciseDto | undefined;
  /** Whether the session couldn't be read again after the last write. */
  readonly stale: boolean;
  /** Whether it was added just now, so logging can start without a click. */
  readonly justAdded: boolean;
  /** Reads the session again after a write. */
  readonly onChanged: () => void;
  readonly onRemoved: () => void;
  readonly onExercisesChanged: () => void;
  /** Its last target was logged with the button: moves focus on from this card. */
  readonly onTargetsDone: (card: HTMLElement) => void;
}

/** The unit the first of these sets was logged in. */
function unitOf(sets: readonly LoggedSetDto[]): WeightUnitDto | null {
  const metrics = sets[0]?.metrics;
  return metrics?.mode === "weightReps" ? metrics.load.unit : null;
}

/** "with its 3 sets", for the remove question. */
function withSets(count: number): string {
  if (count === 0) {
    return "";
  }
  return count === 1 ? " and its set" : ` and its ${String(count)} sets`;
}

/** A write to this card's sets that the screen doesn't show yet. */
interface Change {
  readonly done: "logged" | "changed" | "deleted";
  /** The set's number, from 1. */
  readonly number: number;
  /** The session as it was then. */
  readonly session: SessionDto;
}

/** What to announce about a change, once its set has been compared. */
function announcement({ done, number }: Change, name: string, entry: SessionEntryDto, state: GuideState): string {
  const change = `${name}: set ${String(number)} ${done}.`;
  const set = done === "deleted" ? undefined : entry.sets[number - 1];
  const feedback = state.kind === "ready" ? state.guide.feedback.find((f) => f.set === set?.id) : undefined;
  return feedback === undefined ? change : `${change} ${feedbackLabel(feedback)}.`;
}

export function EntryCard({
  session,
  entry,
  exercise,
  stale,
  justAdded,
  onChanged,
  onRemoved,
  onExercisesChanged,
  onTargetsDone,
}: Props) {
  const name = exercise?.name ?? "Exercise";
  const { state, retry } = useGuide(session, entry.id);
  const card = useRef<HTMLElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  /* A finished session is mostly read, so its forms open on request. */
  const [adding, setAdding] = useState(false);
  /* Each change is announced once. The words stay as they are afterwards, so
   * reading the card again for another reason doesn't repeat them. */
  const [change, setChange] = useState<Change | null>(null);
  const [said, setSaid] = useState("");
  const compared = state.kind === "failed" || (state.kind === "ready" && state.current);
  if (change !== null && change.session !== session && compared) {
    setSaid(announcement(change, name, entry, state));
    setChange(null);
  }
  const changed = (done: Change["done"], number: number) => {
    setSaid("");
    setChange({ done, number, session });
    onChanged();
  };
  const inProgress = session.endedAt === null;
  const guide = state.kind === "ready" ? state.guide : null;

  return (
    <section ref={card} aria-label={name} className="card entry">
      <header>
        <h2 ref={heading} tabIndex={-1}>
          {name}
        </h2>
        <DeleteButton
          text="Remove"
          label={`Remove ${name}`}
          question={`Remove ${name}${withSets(entry.sets.length)} from this session?`}
          target={entry.id}
          send={(commandId) => writes.removeExercise(commandId, session.id, entry.id)}
          onDeleted={onRemoved}
          onUnsure={onChanged}
        />
      </header>
      <LastTime state={state} exerciseName={name} onRetry={retry} />
      {inProgress && guide !== null && <Target guide={guide} exerciseName={name} />}
      {inProgress && !session.deload && guide?.hasScheme === false && exercise?.mode === "weightReps" && (
        <SchemeOffer
          exercise={exercise}
          unit={unitOf(entry.sets) ?? unitOf(guide.baseline?.entry.sets ?? [])}
          onSaved={() => {
            onExercisesChanged();
            heading.current?.focus();
            onChanged();
          }}
        />
      )}
      {entry.sets.length === 0 ? (
        <p className="muted">No sets yet.</p>
      ) : (
        <ol aria-label={`Sets of ${name}`} className="sets">
          {entry.sets.map((set, index) => (
            <SetRow
              key={set.id}
              session={session.id}
              entry={entry.id}
              set={set}
              number={index + 1}
              exerciseName={name}
              feedback={guide?.feedback.find((f) => f.set === set.id) ?? null}
              onEdited={() => {
                changed("changed", index + 1);
              }}
              onUnsure={onChanged}
              onDeleted={() => {
                heading.current?.focus();
                changed("deleted", index + 1);
              }}
            />
          ))}
        </ol>
      )}
      <p role="status" className="visually-hidden">
        {said}
      </p>
      {stale && change !== null && (
        <p className="notice">
          Set {change.number} was {change.done}, but the screen couldn&apos;t be updated.{" "}
          <button type="button" className="link" onClick={onChanged}>
            Update it
          </button>
        </p>
      )}
      {entry.mode !== "weightReps" ? (
        <p className="muted">Logging {modeLabel(entry.mode).toLowerCase()} sets isn&apos;t available yet.</p>
      ) : inProgress || adding ? (
        <LogSetForm
          session={session.id}
          entry={entry}
          exerciseName={name}
          state={state}
          targets={inProgress}
          autoFocus={justAdded || adding}
          onLogged={() => {
            changed("logged", entry.sets.length + 1);
          }}
          onUnsure={onChanged}
          onTargetsDone={() => {
            if (card.current !== null) {
              onTargetsDone(card.current);
            }
          }}
        />
      ) : (
        <button
          type="button"
          className="quiet"
          onClick={() => {
            setAdding(true);
          }}
        >
          Add a set
        </button>
      )}
    </section>
  );
}
