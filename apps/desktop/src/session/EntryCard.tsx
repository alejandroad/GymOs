/**
 * One exercise in a session: what happened last time, the sets logged so
 * far, and the form for the next one.
 */
import { useRef, useState } from "react";

import type { SessionDto, SessionEntryDto } from "../bindings";
import { DeleteButton } from "../DeleteButton";
import { modeLabel } from "../format";
import { writes } from "../ipc";
import { LogSetForm } from "../screens/LogSetForm";
import { LastTime, useLastTime } from "./LastTime";
import { startingLoad } from "./setDraft";
import { SetRow } from "./SetRow";

interface Props {
  readonly session: SessionDto;
  readonly entry: SessionEntryDto;
  readonly name: string;
  /** Whether it was added just now, so logging can start without a click. */
  readonly justAdded: boolean;
  /** Reads the session again after a write. */
  readonly onChanged: () => void;
  readonly onRemoved: () => void;
}

/** "with its 3 sets", for the remove question. */
function withSets(count: number): string {
  if (count === 0) {
    return "";
  }
  return count === 1 ? " and its set" : ` and its ${String(count)} sets`;
}

export function EntryCard({ session, entry, name, justAdded, onChanged, onRemoved }: Props) {
  const lastTime = useLastTime(session, entry.id);
  const heading = useRef<HTMLHeadingElement>(null);
  /* A finished session is mostly read, so its forms open on request. */
  const [adding, setAdding] = useState(false);
  const logging = session.endedAt === null || adding;

  return (
    <section aria-label={name} className="card entry">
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
      <LastTime lastTime={lastTime} exerciseName={name} />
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
              onEdited={onChanged}
              onDeleted={() => {
                heading.current?.focus();
                onChanged();
              }}
            />
          ))}
        </ol>
      )}
      {entry.mode !== "weightReps" ? (
        <p className="muted">Logging {modeLabel(entry.mode).toLowerCase()} sets isn&apos;t available yet.</p>
      ) : logging ? (
        <LogSetForm
          session={session.id}
          entry={entry.id}
          exerciseName={name}
          start={startingLoad(entry.sets, lastTime.kind === "ready" ? lastTime.baseline : null)}
          autoFocus={justAdded || adding}
          onLogged={onChanged}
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
