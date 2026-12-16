/*!
 * From many placings to a few honours (PROMPT-8 §5.3, as R-11 A amended it).
 *
 * 100 kg × 8 is an attempt at a dozen categories at once. Showing each one
 * would make all of them worthless, so one session's (or run's) results are
 * reduced to:
 *
 * - **Medals**, from the categories that give them: at most one per
 *   category, which is already true because a session is one effort.
 * - **Mentions**, from the others: rep maxes and volumes that beat
 *   something, in plain text with no medal. The rep maxes of one exercise
 *   become one mention: the best place, naming the highest rep count at it
 *   ("Best 8-rep max").
 *
 * Medals come first, gold before silver before bronze; a tie in colour
 * goes e1RM, then heaviest load, then the rest in kind order.
 */

use std::collections::BTreeMap;

use crate::records::category::{Attempt, AttemptSource, Award, Category};
use crate::records::rank::Medal;
use crate::records::{RecordKind, Subject};

/** One medal or mention an effort earned on its day. */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Honour {
    /** What it is about. */
    pub subject: Subject,
    /** Which record: for a rep-max mention, the highest rep count named. */
    pub kind: RecordKind,
    /** The effort that earned it. */
    pub effort: Attempt,
    /** The place it entered at, 1 to 3. */
    pub place: usize,
    /** The medal; `None` for a mention. */
    pub medal: Option<Medal>,
    /** The effort it went above: what it beat for its place. */
    pub before: Option<Attempt>,
}

impl Honour {
    /** Whether this is a mention rather than a medal. */
    pub const fn is_mention(&self) -> bool {
        self.medal.is_none()
    }
}

/**
 * The honours of every effort `belongs` picks, such as one session's or one
 * run's, ordered best first.
 */
pub fn honours(categories: &[Category], belongs: impl Fn(&AttemptSource) -> bool) -> Vec<Honour> {
    let mut found = Vec::new();
    let mut rep_maxes: BTreeMap<Subject, Honour> = BTreeMap::new();
    for category in categories {
        let award = category.award();
        if award == Award::Fact {
            continue;
        }
        for (index, effort) in category.efforts().iter().enumerate() {
            if !belongs(&effort.source) {
                continue;
            }
            let Some(placing) = category.placing(index) else {
                continue;
            };
            if !placing.beat_something() || placing.place() > 3 {
                continue;
            }
            let honour = Honour {
                subject: category.subject(),
                kind: category.kind(),
                effort: *effort,
                place: placing.place(),
                medal: category.medal(index),
                before: placing
                    .displaced()
                    .and_then(|before| category.efforts().get(before).copied()),
            };
            match category.kind() {
                RecordKind::RepMax(_) => {
                    let slot = rep_maxes.entry(category.subject()).or_insert(honour);
                    /* Best place first; at the same place, the most reps. */
                    if (honour.place, std::cmp::Reverse(honour.kind))
                        < (slot.place, std::cmp::Reverse(slot.kind))
                    {
                        *slot = honour;
                    }
                }
                RecordKind::HeaviestLoad
                | RecordKind::EstimatedOneRepMax
                | RecordKind::MaxRepsAtLoad(_)
                | RecordKind::BestSetVolume
                | RecordKind::BestSessionVolume
                | RecordKind::MaxRepsInSet
                | RecordKind::MaxRepsInSession
                | RecordKind::LeastAssistance(_)
                | RecordKind::LongestHold
                | RecordKind::FastestDistance(_)
                | RecordKind::FastestOnTreadmill(_)
                | RecordKind::LongestDistance
                | RecordKind::LongestDuration
                | RecordKind::BiggestWeek
                | RecordKind::BiggestMonth
                | RecordKind::BestValue
                | RecordKind::LongestStreakWeeks
                | RecordKind::MostSessionsInMonth => found.push(honour),
            }
        }
    }
    found.extend(rep_maxes.into_values());
    found.sort_by_key(|honour| {
        (
            honour.medal.is_none(),
            honour.medal,
            honour.place,
            family_order(honour.kind),
            honour.kind,
            honour.subject,
        )
    });
    found
}

/** Where a kind goes when colours tie: e1RM, then heaviest load, then the rest. */
const fn family_order(kind: RecordKind) -> u8 {
    match kind {
        RecordKind::EstimatedOneRepMax => 0,
        RecordKind::HeaviestLoad => 1,
        RecordKind::RepMax(_)
        | RecordKind::MaxRepsAtLoad(_)
        | RecordKind::BestSetVolume
        | RecordKind::BestSessionVolume
        | RecordKind::MaxRepsInSet
        | RecordKind::MaxRepsInSession
        | RecordKind::LeastAssistance(_)
        | RecordKind::LongestHold
        | RecordKind::FastestDistance(_)
        | RecordKind::FastestOnTreadmill(_)
        | RecordKind::LongestDistance
        | RecordKind::LongestDuration
        | RecordKind::BiggestWeek
        | RecordKind::BiggestMonth
        | RecordKind::BestValue
        | RecordKind::LongestStreakWeeks
        | RecordKind::MostSessionsInMonth => 2,
    }
}
