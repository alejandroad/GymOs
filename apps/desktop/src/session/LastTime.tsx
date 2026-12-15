/**
 * "Last time": what this exercise is compared with, next to where its sets
 * are logged (product §1.3). Rust picks the baseline.
 */
import { formatDay, formatEffort, formatMetrics, setTypeLabel } from "../format";
import type { GuideState } from "./useGuide";

interface Props {
  readonly state: GuideState;
  readonly exerciseName: string;
  readonly onRetry: () => void;
}

export function LastTime({ state, exerciseName, onRetry }: Props) {
  if (state.kind === "loading") {
    return <p className="last-time muted">Last time: looking…</p>;
  }
  if (state.kind === "failed") {
    return (
      <p className="last-time muted">
        Last time couldn&apos;t be read. You can still log sets.{" "}
        <button type="button" className="link" aria-label={`Read last time again for ${exerciseName}`} onClick={onRetry}>
          Read it again
        </button>
      </p>
    );
  }
  const { baseline } = state.guide;
  if (baseline === null) {
    return <p className="last-time muted">First time</p>;
  }
  return (
    <div className="last-time">
      <span className="muted">Last time, {formatDay(baseline.startedAt)}</span>
      <ol aria-label={`Last time: ${exerciseName}`}>
        {baseline.entry.sets.map((set) => (
          <li key={set.id}>
            {formatMetrics(set.metrics)}
            {set.setType !== "working" && <span className="muted"> {setTypeLabel(set.setType)}</span>}
            {set.effort !== null && <span className="muted"> {formatEffort(set.effort)}</span>}
          </li>
        ))}
      </ol>
    </div>
  );
}
