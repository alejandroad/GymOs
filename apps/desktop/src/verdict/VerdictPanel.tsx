/**
 * "Did I progress?" for one session: each exercise's verdict, every signal
 * as a sentence, what it was compared with, and the rules version.
 */
import { useEffect, useRef } from "react";

import type { EntryVerdictDto, SessionVerdictsDto } from "../bindings";
import { modeLabel } from "../format";
import { baselineNote, signalSentence, skippedNote, tallySummary, verdictLabel } from "./sentences";

interface Props {
  readonly verdicts: SessionVerdictsDto;
  /** Exercise names by ID, from the exercise list. */
  readonly names: ReadonlyMap<string, string>;
  /** Moves focus to the panel when it appears, after finishing a session. */
  readonly focus?: boolean;
}

function Entry({ entry, name }: { readonly entry: EntryVerdictDto; readonly name: string }) {
  const { outcome } = entry;
  if (outcome.kind === "unsupported") {
    return (
      <article className="verdict">
        <h3>{name}</h3>
        <p className="muted">
          Verdicts for {modeLabel(outcome.mode).toLowerCase()} exercises aren't available yet.
        </p>
      </article>
    );
  }
  return (
    <article className="verdict">
      <h3>
        {name} <span className={`badge badge-${outcome.verdict}`}>{verdictLabel(outcome.verdict)}</span>
      </h3>
      {outcome.signals.length > 0 && (
        <ul aria-label={`Changes in ${name}`}>
          {outcome.signals.map((signal, i) => (
            <li key={i}>{signalSentence(signal)}</li>
          ))}
        </ul>
      )}
      {outcome.skipped.map((skipped) => (
        <p key={skipped} className="muted">
          {skippedNote(skipped)}
        </p>
      ))}
      <p className="muted">{baselineNote(entry.baseline)}</p>
      <p className="muted small">Rules version {outcome.algorithmVersion}</p>
    </article>
  );
}

export function VerdictPanel({ verdicts, names, focus = false }: Props) {
  const title = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (focus) {
      title.current?.focus();
    }
  }, [focus]);
  return (
    <section aria-labelledby="verdict-title" className="card verdicts">
      <h2 id="verdict-title" ref={title} tabIndex={-1}>Did you progress?</h2>
      <p>{tallySummary(verdicts.tally)}</p>
      {verdicts.entries.map((entry) => (
        <Entry key={entry.entry} entry={entry} name={names.get(entry.exercise) ?? "Exercise"} />
      ))}
    </section>
  );
}
