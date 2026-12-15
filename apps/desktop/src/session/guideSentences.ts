/**
 * The words of the entry guide: why a target is what it is, and how a set
 * compares with last time. Every number comes from Rust; nothing here
 * computes one (DD-13, DD-17).
 */
import type { EffortTextDto, LoadTextDto, SetFeedbackDto, TargetDto } from "../bindings";
import { formatLoad } from "../format";

/** Keeps "6–8" on one line: a word joiner, which shows nothing. */
const NO_BREAK = "\u2060";

function load(text: LoadTextDto): string {
  return `${text.value} ${text.unit}`;
}

function effort(text: EffortTextDto): string {
  return `${text.scale.toUpperCase()} ${text.value}`;
}

/** "3", "1 and 3", "1, 2 and 3". */
function list(items: readonly string[]): string {
  const last = items.at(-1) ?? "";
  return items.length < 2 ? last : `${items.slice(0, -1).join(", ")} and ${last}`;
}

/**
 * "Last time: 8, 8, 7 at 100 kg. One more rep on set 3 completes 6–8."
 * `setsLastTime` counts every set of last time: if some of them have no
 * target, such as warm-ups, the numbers are said to count working sets.
 */
export function targetReason(target: TargetDto, setsLastTime: number): string {
  const { sets, minReps, maxReps } = target;
  if (target.kind === "step") {
    const added = [...new Set(sets.flatMap((set) => (set.added === null ? [] : [formatLoad(set.added)])))];
    const reached = sets.length === 1 ? "Last time's set" : "All sets";
    return `${reached} reached ${String(maxReps)}. Add ${added.join(" or ")} and aim for ${String(minReps)}.`;
  }
  const loads = [...new Set(sets.map((set) => formatLoad(set.lastLoad)))];
  const last =
    loads.length === 1 ? `Last time: ${sets.map((set) => String(set.lastReps)).join(", ")} at ${loads.join("")}. ` : "";
  const short = sets.filter((set) => set.moreReps).map((set) => String(set.setNumber));
  const word = setsLastTime === sets.length ? "set" : "working set";
  const where = `One more rep on ${short.length === 1 ? word : `${word}s`} ${list(short)}`;
  const range = minReps === maxReps ? `${String(maxReps)} reps on every set` : `${String(minReps)}–${NO_BREAK}${String(maxReps)}`;
  return target.completesRange
    ? `${last}${where} completes ${range}.`
    : `${last}${where}, on the way to ${String(maxReps)}.`;
}

/**
 * How a set compares, saying what changed: "Beat: +1 rep". Neutral when it
 * is below: that is information, not a failure (product §1.2.6).
 */
export function feedbackLabel({ result, reason }: SetFeedbackDto): string {
  const beat = result === "beat";
  const start = { beat: "Beat", matched: "Matched", below: "Below", incomparable: "Can't compare" }[result];
  switch (reason.kind) {
    case "reps": {
      const reps = `${String(reason.change)} rep${reason.change === 1 ? "" : "s"}`;
      return `${start}: ${beat ? `+${reps}` : `${reps} fewer`}`;
    }
    case "load":
      return reason.change === null
        ? `${start}: ${load(reason.after)}, last time ${load(reason.before)}`
        : `${start}: ${beat ? `+${load(reason.change)}` : `${load(reason.change)} less`}, same reps`;
    case "effort":
      return result === "matched"
        ? "Matched"
        : `${start}: felt ${beat ? "easier" : "harder"} (${effort(reason.before)} → ${effort(reason.after)})`;
    case "same":
      return "Matched";
    case "loadStep":
      return `${start}: new top load (${load(reason.before)} → ${load(reason.after)})`;
    case "stepTarget":
      return `${start}: reached the target of ${load(reason.load)} × ${String(reason.reps)}`;
    case "e1rm":
      if (result === "matched") {
        return "Matched: same estimated 1RM";
      }
      /* Compared exactly, so a difference can be too small for two decimals. */
      return reason.before === reason.after
        ? `${start}: estimated 1RM very slightly ${beat ? "higher" : "lower"} (${reason.after} ${reason.unit})`
        : `${start}: estimated 1RM ${reason.before} → ${reason.after} ${reason.unit}`;
    case "aboveRepCap":
      return `${start}: no estimated 1RM over 12 reps, counting reps in reserve`;
  }
}
