/** A session's entries and sets, as logged. */
import type { SessionDto } from "./bindings";
import { formatEffort, formatMetrics, setTypeLabel } from "./format";

interface Props {
  readonly session: SessionDto;
  readonly names: ReadonlyMap<string, string>;
}

export function SessionDetails({ session, names }: Props) {
  if (session.entries.length === 0) {
    return <p className="muted">No exercises logged.</p>;
  }
  return (
    <>
      {session.entries.map((entry) => {
        const name = names.get(entry.exercise) ?? "Exercise";
        return (
          <section key={entry.id} aria-label={name} className="entry">
            <h3>{name}</h3>
            {entry.sets.length === 0 ? (
              <p className="muted">No sets yet.</p>
            ) : (
              <ol aria-label={`Sets of ${name}`}>
                {entry.sets.map((set) => (
                  <li key={set.id}>
                    {formatMetrics(set.metrics)}
                    {set.setType !== "working" && <span className="muted"> · {setTypeLabel(set.setType)}</span>}
                    {set.effort !== null && <span className="muted"> · {formatEffort(set.effort)}</span>}
                    {set.note !== null && <span className="muted"> · {set.note}</span>}
                  </li>
                ))}
              </ol>
            )}
          </section>
        );
      })}
    </>
  );
}
