/**
 * What a workout was, in a list: its exercises and how many sets. The data
 * comes with the list, so a row reads nothing itself.
 */
import type { SessionSummaryDto } from "../bindings";
import { counted } from "../format";

/** What to call a session that may have no title. */
export function sessionTitle(title: string | null): string {
  return title ?? "Untitled session";
}

interface Props {
  readonly summary: SessionSummaryDto;
  /** Exercise names by ID; empty until the exercise list has been read. */
  readonly names: ReadonlyMap<string, string>;
}

export function WorkoutSummary({ summary, names }: Props) {
  /* An exercise done twice is named once. */
  const exercises = [...new Set(summary.exercises)].flatMap((id) => names.get(id) ?? []);
  return (
    <span className="muted small workout">
      {counted(summary.sets, "set")}
      {exercises.length > 0 && ` · ${exercises.join(", ")}`}
    </span>
  );
}
