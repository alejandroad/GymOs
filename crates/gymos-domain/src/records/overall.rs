/*!
 * Records of training as a whole (PROMPT-8 §5.2): the most volume in one
 * session, the most sessions in a month, and the longest run of training
 * weeks.
 *
 * - Only finished sessions count; an unfinished one isn't a session yet.
 * - A **training week** is a week, Monday to Sunday in local time, with at
 *   least one finished session or run.
 * - The streak is a fact on the board: no medal and no warning (§5.2). A
 *   streak that could still go on (its last week is this week or last
 *   week) isn't settled.
 */

use std::collections::BTreeMap;

use crate::activity::{Activity, ActivityKind};
use crate::records::calendar::CalendarDay;
use crate::records::category::{Attempt, AttemptSource, Category, Period};
use crate::records::lifts::{LiftSession, Tally, in_date_order};
use crate::records::{Quantity, RecordKind, Subject};
use crate::time::Timestamp;

/**
 * The overall categories, ranked. `sessions` may include unfinished ones,
 * which are skipped. Runs count toward the training weeks.
 */
pub fn overall_categories(
    sessions: &[LiftSession],
    activities: &[Activity],
    now: Timestamp,
) -> Vec<Category> {
    let today = CalendarDay::of(now);
    let finished: Vec<&LiftSession> = in_date_order(sessions)
        .into_iter()
        .filter(|session| session.finished)
        .collect();

    let mut volume = Vec::new();
    let mut months: BTreeMap<_, (u32, Timestamp)> = BTreeMap::new();
    let mut weeks: BTreeMap<CalendarDay, Timestamp> = BTreeMap::new();
    for session in &finished {
        let mut tally = Tally::default();
        for set in session
            .sets
            .iter()
            .filter(|set| set.set_type.counts_by_default())
        {
            tally.add(set.load, set.reps);
        }
        if !tally.is_empty() {
            volume.push(Attempt {
                value: tally.quantity(),
                at: session.started_at,
                source: AttemptSource::Session(session.id),
                settled: true,
            });
        }
        let day = CalendarDay::of(session.started_at);
        let month = months.entry(day.month()).or_insert((0, session.started_at));
        month.0 += 1;
        month.1 = session.started_at;
        note_week(&mut weeks, day.monday(), session.started_at);
    }
    for run in activities.iter().filter(|a| a.kind() == ActivityKind::Run) {
        note_week(
            &mut weeks,
            CalendarDay::of(run.started_at()).monday(),
            run.started_at(),
        );
    }

    let month_efforts = months
        .into_iter()
        .map(|(month, (count, last))| Attempt {
            value: Quantity::Count(count),
            at: last,
            source: AttemptSource::Period(Period::Month(month)),
            settled: today.month() > month,
        })
        .collect();
    let streak_efforts = streaks(&weeks)
        .into_iter()
        .map(|(first, count, last)| Attempt {
            value: Quantity::Count(count),
            at: last,
            source: AttemptSource::Period(Period::Weeks {
                first,
                weeks: count,
            }),
            /* It could still go on if its last week is this one or the last. */
            settled: first.plus(7 * i64::from(count)) < today.monday(),
        })
        .collect();

    [
        (RecordKind::BestSessionVolume, volume),
        (RecordKind::MostSessionsInMonth, month_efforts),
        (RecordKind::LongestStreakWeeks, streak_efforts),
    ]
    .into_iter()
    .filter(|(_, efforts)| !efforts.is_empty())
    .map(|(kind, efforts)| Category::ranked(Subject::Overall, kind, efforts))
    .collect()
}

/** Keeps the latest training timestamp of each week. */
fn note_week(weeks: &mut BTreeMap<CalendarDay, Timestamp>, monday: CalendarDay, at: Timestamp) {
    weeks
        .entry(monday)
        .and_modify(|last| {
            if last.unix_millis() < at.unix_millis() {
                *last = at;
            }
        })
        .or_insert(at);
}

/** Runs of consecutive weeks: `(first Monday, weeks, last training)`. */
fn streaks(weeks: &BTreeMap<CalendarDay, Timestamp>) -> Vec<(CalendarDay, u32, Timestamp)> {
    let mut streaks: Vec<(CalendarDay, u32, Timestamp)> = Vec::new();
    for (&monday, &last) in weeks {
        match streaks.last_mut() {
            Some((first, count, latest)) if first.plus(7 * i64::from(*count)) == monday => {
                *count += 1;
                *latest = last;
            }
            Some(_) | None => streaks.push((monday, 1, last)),
        }
    }
    streaks
}
