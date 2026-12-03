/**
 * The words of the verdict panel (PROMPT-4 §6.4): the one place a signal
 * becomes a sentence.
 *
 * Every number in a sentence comes from Rust, already formatted. Nothing
 * here computes a difference, a total or an estimate (product §1.2.7,
 * DD-13): if a sentence needed a new number, Rust would send it.
 */
import type {
  BaselineDto,
  EffortTextDto,
  LoadTextDto,
  SignalDto,
  SkippedDto,
  TallyDto,
  VerdictDto,
} from "../bindings";
import { formatWhen } from "../format";

function load(text: LoadTextDto): string {
  return `${text.value} ${text.unit}`;
}

function effort(text: EffortTextDto): string {
  return `${text.scale.toUpperCase()} ${text.value}`;
}

/**
 * One sentence per signal: "More reps at 100 kg on working set 2 (8 → 9)".
 * `setNumber` skips warm-up, drop and back-off sets, unlike the session's
 * own list, so sentences say "working set".
 */
export function signalSentence(signal: SignalDto): string {
  const up = signal.direction === "up";
  switch (signal.kind) {
    case "e1rm":
      return `Estimated 1RM ${up ? "up" : "down"}: ${signal.before} → ${signal.after} ${signal.unit}`;
    case "loadStep":
      return `Load step: ${load(signal.before)} → ${load(signal.after)}, with ${signal.reps} reps at the new load`;
    case "loadAtReps":
      return `${up ? "More" : "Less"} load for ${signal.reps} reps on working set ${String(signal.setNumber)} (${load(signal.before)} → ${load(signal.after)})`;
    case "repsAtLoad":
      return `${up ? "More" : "Fewer"} reps at ${load(signal.load)} on working set ${String(signal.setNumber)} (${signal.before} → ${signal.after})`;
    case "workingSets":
      return `${up ? "More" : "Fewer"} working sets (${signal.before} → ${signal.after})`;
    case "volumeLoad":
      return `Volume ${up ? "up" : "down"}: ${signal.before} → ${signal.after} kg·reps`;
    case "effort":
      return `Working set ${String(signal.setNumber)} felt ${up ? "easier" : "harder"} (${effort(signal.before)} → ${effort(signal.after)})`;
  }
}

const SKIPPED: Record<SkippedDto, string> = {
  e1rmAboveRepCap: "Estimated 1RM not compared: one side's sets were all above 12 reps.",
};

/** Why a rule wasn't evaluated, so the explanation stays honest. */
export function skippedNote(skipped: SkippedDto): string {
  return SKIPPED[skipped];
}

/** The verdict as a short label. */
export function verdictLabel(verdict: VerdictDto): string {
  switch (verdict) {
    case "progressed":
      return "Progressed";
    case "matched":
      return "Matched";
    case "regressed":
      return "Regressed";
    case "insufficientData":
      return "Nothing to compare yet";
    case "deload":
      return "Deload";
  }
}

/** What this entry was compared with. */
export function baselineNote(baseline: BaselineDto | null): string {
  if (baseline === null) {
    return "No earlier finished session with this exercise to compare with.";
  }
  const how =
    baseline.rule.kind === "sameTemplate" ? "the last session from this template" : "the last session with this exercise";
  return `Compared with ${how}, on ${formatWhen(baseline.startedAt)}.`;
}

/** The session's counts, as given: "1 progressed · 2 matched". */
export function tallySummary(tally: TallyDto): string {
  const parts: [number, string][] = [
    [tally.progressed, "progressed"],
    [tally.matched, "matched"],
    [tally.regressed, "regressed"],
    [tally.insufficient, "with nothing to compare"],
    [tally.deload, "in a deload"],
  ];
  const shown = parts.filter(([count]) => count > 0).map(([count, label]) => `${String(count)} ${label}`);
  return shown.length === 0 ? "No exercises with a verdict." : shown.join(" · ");
}
