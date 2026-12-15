/** What to beat this time, set by set, and why (DD-17). */
import type { EntryGuideDto } from "../bindings";
import { formatLoad, setTypeLabel } from "../format";
import { targetReason } from "./guideSentences";

interface Props {
  readonly guide: EntryGuideDto;
  readonly exerciseName: string;
}

export function Target({ guide, exerciseName }: Props) {
  const { target, baseline } = guide;
  if (target === null) {
    return null;
  }
  return (
    <div className="last-time target">
      <span className="muted">Target</span>
      <ol aria-label={`Target: ${exerciseName}`}>
        {target.sets.map((set) => (
          <li key={set.setNumber}>
            {formatLoad(set.load)} × {set.reps}
            {set.setType !== "working" && <span className="muted"> {setTypeLabel(set.setType)}</span>}
          </li>
        ))}
      </ol>
      <p className="muted small">
        {targetReason(target, baseline?.entry.sets.length ?? 0)} <span>(Target rules version {target.version})</span>
      </p>
    </div>
  );
}
