/*!
 * Run records (PROMPT-8 §5.2, R-5, R-6).
 *
 * - **Fastest at each standard distance.** A run counts for a distance when
 *   it is from 0.5% under to 5% over it, and ranks by its full **elapsed**
 *   time: standing still is part of a race. Nothing is scaled or split: a
 *   run stores one distance and one time, so its real distance is always
 *   shown next to the time.
 * - **Road and treadmill apart** (R-6). A treadmill's distance is the
 *   machine's estimate, so it never takes a road record. A run with no
 *   environment counts as road.
 * - **Longest distance, longest time, biggest week and biggest month**, over
 *   every run.
 *
 * A week or month is settled once it is over; until then it ranks as "so
 * far".
 */

use std::collections::BTreeMap;

use crate::activity::{Activity, ActivityKind, Environment};
use crate::records::calendar::CalendarDay;
use crate::records::category::{Attempt, AttemptSource, Category, Period};
use crate::records::{Quantity, RecordKind, StandardDistance, Subject};
use crate::time::Timestamp;
use crate::units::Distance;

/** Runs in record order: by start time in UTC, then by ID. */
fn runs_in_date_order(activities: &[Activity]) -> Vec<&Activity> {
    let mut runs: Vec<&Activity> = activities
        .iter()
        .filter(|activity| activity.kind() == ActivityKind::Run)
        .collect();
    runs.sort_by_key(|run| (run.started_at().unix_millis(), run.id()));
    runs
}

/** Whether a run took place on a treadmill (R-6). */
pub(crate) fn on_treadmill(run: &Activity) -> bool {
    match run.details().environment {
        Some(Environment::Indoor) => true,
        Some(Environment::Outdoor) | None => false,
    }
}

/**
 * Every run category, ranked. `now` decides which weeks and months are
 * over. Activities that aren't runs are ignored; a category with no effort
 * is left out.
 */
pub fn run_categories(activities: &[Activity], now: Timestamp) -> Vec<Category> {
    let runs = runs_in_date_order(activities);
    let subject = Subject::Activity(ActivityKind::Run);
    let mut lists: BTreeMap<RecordKind, Vec<Attempt>> = BTreeMap::new();
    let mut weeks: BTreeMap<CalendarDay, (u64, Timestamp)> = BTreeMap::new();
    let mut months = BTreeMap::new();
    for run in &runs {
        let effort = |value| Attempt {
            value,
            at: run.started_at(),
            source: AttemptSource::Activity(run.id()),
            settled: true,
        };
        let elapsed = Quantity::Elapsed(run.elapsed());
        lists
            .entry(RecordKind::LongestDuration)
            .or_default()
            .push(effort(elapsed));
        let Some(distance) = run.details().distance else {
            continue;
        };
        lists
            .entry(RecordKind::LongestDistance)
            .or_default()
            .push(effort(Quantity::Distance(distance)));
        for standard in StandardDistance::ALL {
            if standard.counts(distance) {
                let kind = if on_treadmill(run) {
                    RecordKind::FastestOnTreadmill(standard)
                } else {
                    RecordKind::FastestDistance(standard)
                };
                lists.entry(kind).or_default().push(effort(elapsed));
            }
        }
        let day = CalendarDay::of(run.started_at());
        let add = |slot: &mut (u64, Timestamp)| {
            slot.0 += u64::from(distance.millimetres());
            slot.1 = run.started_at();
        };
        add(weeks.entry(day.monday()).or_insert((0, run.started_at())));
        add(months.entry(day.month()).or_insert((0, run.started_at())));
    }
    let today = CalendarDay::of(now);
    let total = |millimetres: u64| {
        /* A distance holds 1000 km; more in one period is held at that. */
        let capped =
            u32::try_from(millimetres.min(u64::from(Distance::MAX_MM))).unwrap_or(u32::MAX);
        Distance::from_millimetres(capped)
            .ok()
            .map(Quantity::Distance)
    };
    let week_efforts = weeks.into_iter().filter_map(|(monday, (mm, last))| {
        Some(Attempt {
            value: total(mm)?,
            at: last,
            source: AttemptSource::Period(Period::Week(monday)),
            settled: today.monday() > monday,
        })
    });
    lists
        .entry(RecordKind::BiggestWeek)
        .or_default()
        .extend(week_efforts);
    let month_efforts = months.into_iter().filter_map(|(month, (mm, last))| {
        Some(Attempt {
            value: total(mm)?,
            at: last,
            source: AttemptSource::Period(Period::Month(month)),
            settled: today.month() > month,
        })
    });
    lists
        .entry(RecordKind::BiggestMonth)
        .or_default()
        .extend(month_efforts);
    lists
        .into_iter()
        .filter(|(_, efforts)| !efforts.is_empty())
        .map(|(kind, efforts)| Category::ranked(subject, kind, efforts))
        .collect()
}
