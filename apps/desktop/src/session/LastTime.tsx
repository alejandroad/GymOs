/**
 * "Last time": what this exercise will be compared with, next to where its
 * sets are logged (product §1.3). Rust picks the baseline; nothing is
 * computed here, and a failed read never blocks logging.
 */
import { useEffect, useState } from "react";

import type { BaselineDto, SessionDto } from "../bindings";
import { formatDay, formatEffort, formatMetrics, setTypeLabel } from "../format";
import { reads } from "../ipc";

export type LastTimeState =
  | { readonly kind: "loading" }
  | { readonly kind: "failed" }
  | { readonly kind: "ready"; readonly baseline: BaselineDto | null };

/**
 * Reads the baseline of one entry. It is read again whenever the session
 * is, because removing an entry can change which one it matches (DD-15).
 */
export function useLastTime(session: SessionDto, entry: string): LastTimeState {
  const [state, setState] = useState<LastTimeState>({ kind: "loading" });
  useEffect(() => {
    const stale = new AbortController();
    void reads.lastTime(session.id, entry).then((result) => {
      if (!stale.signal.aborted) {
        setState(result.ok ? { kind: "ready", baseline: result.value } : { kind: "failed" });
      }
    });
    return () => {
      stale.abort();
    };
  }, [session, entry]);
  return state;
}

interface Props {
  readonly lastTime: LastTimeState;
  readonly exerciseName: string;
}

export function LastTime({ lastTime, exerciseName }: Props) {
  if (lastTime.kind === "loading") {
    return <p className="last-time muted">Last time: looking…</p>;
  }
  if (lastTime.kind === "failed") {
    return <p className="last-time muted">Last time couldn&apos;t be read. You can still log sets.</p>;
  }
  const { baseline } = lastTime;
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
