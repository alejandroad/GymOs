/**
 * Finding an exercise by what the user typed. Case and accents don't
 * matter, and neither does the order of the words, so "bench" finds "Bench
 * Press" before a duplicate of it is created.
 */
import type { ExerciseDto } from "../bindings";

/** `text` without case, accents or extra spaces. */
function fold(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().trim().replace(/\s+/g, " ");
}

/** How well a name matches: 0 is best, `null` is not at all. */
function rank(name: string, query: string): number | null {
  if (name === query) {
    return 0;
  }
  if (name.startsWith(query)) {
    return 1;
  }
  const words = name.split(" ");
  const typed = query.split(" ");
  if (typed.every((part) => words.some((word) => word.startsWith(part)))) {
    return 2;
  }
  return typed.every((part) => name.includes(part)) ? 3 : null;
}

export interface Found {
  /** The exercises that match, best first; all of them if nothing is typed. */
  readonly matches: readonly ExerciseDto[];
  /** Whether one has exactly this name, so creating another makes no sense. */
  readonly exact: boolean;
}

/** `exercises` in the order Rust lists them, by name; ties keep that order. */
export function findExercises(exercises: readonly ExerciseDto[], typed: string): Found {
  const query = fold(typed);
  if (query === "") {
    return { matches: exercises, exact: false };
  }
  const ranked = exercises.flatMap((exercise) => {
    const at = rank(fold(exercise.name), query);
    return at === null ? [] : [{ exercise, at }];
  });
  ranked.sort((a, b) => a.at - b.at);
  return { matches: ranked.map((r) => r.exercise), exact: ranked[0]?.at === 0 };
}
