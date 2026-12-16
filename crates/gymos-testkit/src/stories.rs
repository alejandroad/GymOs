/*!
 * Store-generic engine stories (S-9).
 *
 * Each story drives a [`TestGym`] through real commands and asserts the
 * verdicts and baselines a lifter would see. The engine's own tests run
 * them over [`FakeStore`](crate::FakeStore), and `gymos-store` runs the
 * same functions over SQLite, which proves orchestration, transactions and
 * ordering behave the same on the real store.
 *
 * Expected values are worked out by hand from DD-13 and DD-15, never copied
 * from the implementation. Each story takes a fresh, empty gym.
 */

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "stories are tests: an unexpected error or outcome is a failed test"
)]

mod archive;
mod corrections;
mod guide;
mod records;
mod runs;
mod sessions;

pub use archive::{
    a_link_to_a_deleted_session_is_no_link, a_new_summary_of_a_deleted_session_is_added_unlinked,
    a_retried_import_replays, a_snapshot_names_only_what_exists,
    an_activity_may_link_to_a_session_here, an_empty_gym_gets_everything_once,
    an_entry_must_match_the_stored_exercise, an_export_holds_a_long_history_whole,
    an_id_is_used_once_in_a_snapshot, an_import_adds_to_what_is_here,
    an_import_never_revives_what_was_deleted, an_import_never_takes_ids_from_another_session,
    an_imported_session_becomes_last_time, an_outdated_preview_is_refused,
    every_count_of_a_preview_must_still_hold, one_difference_refuses_the_whole_import,
};
pub use corrections::{
    a_deleted_session_is_gone_everywhere, a_late_retry_never_revives_a_deleted_set,
    a_set_is_only_found_in_its_own_entry, an_edit_replaces_the_whole_set_in_place,
    an_edit_to_another_mode_changes_nothing,
    deleting_the_baseline_session_leaves_nothing_to_compare,
    deleting_twice_replays_or_finds_nothing, editing_a_set_below_last_time_regresses,
    editing_a_set_to_last_times_reps_matches,
    removing_the_baseline_entry_leaves_nothing_to_compare, simultaneous_edits_never_mix,
    updating_an_exercise_keeps_its_mode_and_history,
};
pub use guide::{
    a_deload_and_a_first_time_have_nothing_to_beat, a_guide_needs_an_entry_of_the_session,
    a_guided_workout_is_told_what_to_beat, a_target_needs_a_scheme, a_top_set_has_its_own_target,
};
pub use records::{
    a_faster_run_earns_its_medal, a_first_result_holds_the_record_without_a_medal,
    a_pr_shows_on_the_set_then_on_the_board, a_ranked_list_keeps_the_medal_each_row_earned,
    an_imported_history_has_the_same_records, deleting_the_gold_promotes_the_next_one,
    rating_an_old_set_changes_no_record, the_board_counts_finished_sessions_only,
};
pub use runs::{
    a_deleted_run_stays_deleted, a_run_just_finished_started_its_elapsed_time_ago,
    editing_a_run_replaces_its_values, runs_are_listed_newest_first,
};
pub use sessions::{
    a_missing_session_cannot_be_repeated, a_refused_session_edit_changes_nothing,
    a_repeated_session_can_have_its_own_title_and_day, a_retried_repeat_starts_one_session,
    an_unfinished_session_from_the_past_is_found, editing_a_session_replaces_its_details_only,
    finishing_can_remove_what_was_not_done, moving_a_start_swaps_which_session_is_last_time,
    repeating_a_session_copies_its_exercises_and_title,
};

use gymos_domain::progression::{
    Direction, E1rm, ExerciseVerdict, ProgressionScheme, RepRange, Signal, Verdict,
};
use gymos_domain::{
    ALGORITHM_VERSION, ExerciseId, Load, SessionId, Source, TemplateId, Timestamp, TrackingMode,
    Uuid,
};
use gymos_engine::{
    BaselineRule, Command, CommandOutcome, EntryOutcome, FinishSession, SessionVerdicts,
    StartSession, Store,
};

use crate::builders::{SetBuilder, at, kg, reps, working};
use crate::gym::{SessionPlan, TestGym};

use Verdict::{Deload, InsufficientData, Matched, Progressed, Regressed};

/* ---- helpers ------------------------------------------------------------ */

const DAY: i64 = 86_400_000;

fn lift<S: Store + Clone>(gym: &TestGym<S>, label: &str) -> ExerciseId {
    gym.create_exercise(label, TrackingMode::WeightReps, None)
}

/** Double progression over 6–8 reps, adding 2.5 kg. */
fn double_progression() -> ProgressionScheme {
    let range = RepRange::new(reps(6), reps(8)).expect("valid range");
    ProgressionScheme::new(range, kg(2, 50)).expect("valid scheme")
}

fn template(n: u128) -> TemplateId {
    TemplateId::from_uuid(Uuid::from_u128(0x7E << 64 | n))
}

fn sets(load: Load, reps: &[u16]) -> Vec<SetBuilder> {
    reps.iter().map(|&n| working(load, n)).collect()
}

/** Logs a finished session with one entry and returns its ID. */
fn log<S: Store + Clone>(
    gym: &TestGym<S>,
    exercise: ExerciseId,
    sets: Vec<SetBuilder>,
) -> SessionId {
    gym.log_session(&SessionPlan::new().exercise(exercise, sets))
        .session
}

/** Logs a finished, one-hour session at an explicit time, as an importer would. */
fn log_at<S: Store + Clone>(
    gym: &TestGym<S>,
    started_at: Timestamp,
    exercise: ExerciseId,
    sets: &[SetBuilder],
) -> SessionId {
    let outcome = gym
        .run(StartSession {
            started_at: Some(started_at),
            template: None,
            title: None,
            source: Source::Manual,
            repeat: None,
        })
        .expect("start succeeds");
    let CommandOutcome::SessionStarted(session) = outcome else {
        panic!("expected SessionStarted, got {outcome:?}");
    };
    let entry = gym.add_exercise(session, exercise);
    for set in sets {
        gym.log_set(session, entry, set);
    }
    gym.run(FinishSession {
        session,
        ended_at: Some(Timestamp::new(
            started_at.unix_millis() + 3_600_000,
            started_at.offset(),
        )),
        remove_empty: false,
    })
    .expect("finish succeeds");
    session
}

fn verdicts<S: Store + Clone>(gym: &TestGym<S>, session: SessionId) -> SessionVerdicts {
    gym.os()
        .session_verdicts(session)
        .expect("verdicts are computed")
}

/** The verdict of a session's only entry. */
fn verdict_of<S: Store + Clone>(gym: &TestGym<S>, session: SessionId) -> ExerciseVerdict {
    let verdicts = verdicts(gym, session);
    let [entry] = verdicts.entries.as_slice() else {
        panic!("expected one entry, got {}", verdicts.entries.len());
    };
    match &entry.outcome {
        EntryOutcome::Verdict(verdict) => verdict.clone(),
        EntryOutcome::Unsupported(mode) => panic!("unexpected unsupported {mode:?}"),
    }
}

fn verdicts_of<S: Store + Clone>(gym: &TestGym<S>, sessions: &[SessionId]) -> Vec<Verdict> {
    sessions
        .iter()
        .map(|&s| verdict_of(gym, s).verdict)
        .collect()
}

/** The baseline session and rule of a session's first entry. */
fn baseline_of<S: Store + Clone>(
    gym: &TestGym<S>,
    session: SessionId,
) -> Option<(SessionId, BaselineRule)> {
    verdicts(gym, session)
        .entries
        .first()
        .expect("the session has an entry")
        .baseline
        .as_ref()
        .map(|b| (b.session, b.rule))
}

fn e1rm(load: Load, n: u16) -> E1rm {
    E1rm::of_set(load, reps(n), None).expect("e1RM is defined at these reps")
}

/** `kg_reps(2300)` is 2300 kg·reps in nanogram-reps. */
const fn kg_reps(whole: i128) -> i128 {
    whole * 1_000_000_000_000
}

/* ---- stories ------------------------------------------------------------ */

/**
 * The walking skeleton: two sessions of bench, then golden example A
 * exactly: reps ↑ on set 2 (8→9), e1RM ↑ 126.67→130.00 kg, volume ↑
 * 2300→2400 kg·reps.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn walking_skeleton_matches_golden_example_a<S: Store + Clone>(gym: &TestGym<S>) {
    let bench = lift(gym, "Bench Press");
    let k = kg(100, 0);
    let first = gym.log_session(&SessionPlan::new().exercise(bench, sets(k, &[8, 8, 7])));
    let second = gym.log_session(&SessionPlan::new().exercise(bench, sets(k, &[8, 9, 7])));

    let verdicts = verdicts(gym, second.session);
    assert_eq!(verdicts.session, second.session);
    let [entry] = verdicts.entries.as_slice() else {
        panic!("expected one entry");
    };
    assert_eq!(
        (Some(&entry.entry), entry.exercise),
        (second.entries.first(), bench)
    );
    let baseline = entry
        .baseline
        .as_ref()
        .expect("the first session is the baseline");
    assert_eq!(
        (baseline.session, baseline.rule),
        (first.session, BaselineRule::SameExercise)
    );
    assert_eq!(Some(&baseline.entry.id()), first.entries.first());

    let EntryOutcome::Verdict(v) = &entry.outcome else {
        panic!("expected a verdict");
    };
    assert_eq!(v.verdict, Progressed);
    assert!(v.is_progressive_overload());
    assert_eq!(
        (v.skipped.as_slice(), v.algorithm_version),
        (&[][..], ALGORITHM_VERSION)
    );
    let [e1rm_signal, reps_signal, volume_signal] = v.signals.as_slice() else {
        panic!("expected three signals, got {:#?}", v.signals);
    };
    assert_eq!(
        *e1rm_signal,
        Signal::E1rm {
            direction: Direction::Up,
            before: e1rm(k, 8),
            after: e1rm(k, 9),
        }
    );
    assert!((e1rm(k, 8).kilograms() - 126.666_666).abs() < 1e-3);
    assert!((e1rm(k, 9).kilograms() - 130.0).abs() < 1e-9);
    assert_eq!(
        *reps_signal,
        Signal::RepsAtLoad {
            direction: Direction::Up,
            set_index: 1,
            load: k,
            before: reps(8),
            after: reps(9),
        }
    );
    let Signal::VolumeLoad {
        direction,
        before,
        after,
    } = *volume_signal
    else {
        panic!("expected VolumeLoad, got {volume_signal:?}");
    };
    assert_eq!(
        (direction, before.nanogram_reps(), after.nanogram_reps()),
        (Direction::Up, kg_reps(2300), kg_reps(2400))
    );
    assert_eq!((verdicts.tally.progressed, verdicts.tally.total()), (1, 1));
}

/**
 * Double progression on a 6–8 scheme: reps climb to the top of the range,
 * the load steps up and reps fall back (still progress, DD-13 gap 1), then
 * a matched week and a stall.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_double_progression_cycle_reads_as_progress_until_it_stalls<S: Store + Clone>(
    gym: &TestGym<S>,
) {
    let scheme = Some(double_progression());
    let bench = gym.create_exercise("Bench Press", TrackingMode::WeightReps, scheme);
    let cycle: Vec<SessionId> = [
        (kg(100, 0), [6, 6, 6]),
        (kg(100, 0), [7, 6, 6]),
        (kg(100, 0), [8, 7, 7]),
        (kg(100, 0), [8, 8, 8]),
        /* Top of the range reached: add the increment, reps fall back. */
        (kg(102, 50), [6, 6, 6]),
        (kg(102, 50), [6, 6, 6]),
        (kg(102, 50), [6, 6, 5]),
    ]
    .iter()
    .map(|(load, r)| log(gym, bench, sets(*load, r)))
    .collect();

    assert_eq!(
        verdicts_of(gym, &cycle),
        [
            InsufficientData,
            Progressed,
            Progressed,
            Progressed,
            Progressed,
            Matched,
            Regressed
        ]
    );
    let [.., load_step_week, _, stall_week] = cycle.as_slice() else {
        panic!("seven sessions were logged");
    };
    let load_step = verdict_of(gym, *load_step_week);
    assert_eq!(
        load_step.signals.first(),
        Some(&Signal::E1rm {
            direction: Direction::Down,
            before: e1rm(kg(100, 0), 8),
            after: e1rm(kg(102, 50), 6),
        }),
        "the e1RM drop is still listed, so the explanation stays honest"
    );
    assert!(load_step.signals.contains(&Signal::LoadStep {
        before: kg(100, 0),
        after: kg(102, 50),
        reps: reps(6),
    }));
    let stall = verdict_of(gym, *stall_week);
    assert!(stall.signals.contains(&Signal::RepsAtLoad {
        direction: Direction::Down,
        set_index: 2,
        load: kg(102, 50),
        before: reps(6),
        after: reps(5),
    }));
}

/**
 * A deload week reads as `Deload`, is never a baseline, and the week after
 * it compares with the last real week (DD-13 gap 2).
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_deload_week_is_skipped_and_the_block_resumes_from_before_it<S: Store + Clone>(
    gym: &TestGym<S>,
) {
    let squat = lift(gym, "Squat");
    let w1 = log(gym, squat, sets(kg(100, 0), &[5, 5, 5]));
    let w2 = log(gym, squat, sets(kg(102, 50), &[5, 5, 5]));
    let w3 = log(gym, squat, sets(kg(105, 0), &[5, 5, 5]));
    let w4 = gym
        .log_session(
            &SessionPlan::new()
                .deload()
                .exercise(squat, sets(kg(80, 0), &[5, 5, 5])),
        )
        .session;
    let w5 = log(gym, squat, sets(kg(105, 0), &[5, 5, 5]));
    let w6 = log(gym, squat, sets(kg(107, 50), &[5, 5, 5]));

    assert_eq!(
        verdicts_of(gym, &[w1, w2, w3, w4, w5, w6]),
        [
            InsufficientData,
            Progressed,
            Progressed,
            Deload,
            Matched,
            Progressed
        ]
    );
    let baseline = |s| baseline_of(gym, s).map(|(session, _)| session);
    assert_eq!(
        baseline(w4),
        Some(w3),
        "a deload is still compared, for its signals"
    );
    assert_eq!(baseline(w5), Some(w3));
    assert_eq!(baseline(w6), Some(w5));
}

/**
 * Two templates alternate; once each has history, each compares with its
 * own previous session (DD-15 rule 1).
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn rotating_templates_each_progress_against_their_own_history<S: Store + Clone>(
    gym: &TestGym<S>,
) {
    let bench = lift(gym, "Bench Press");
    let (heavy, volume) = (template(1), template(2));
    let session = |template, load, r: &[u16]| {
        gym.log_session(
            &SessionPlan::new()
                .template(template)
                .exercise(bench, sets(load, r)),
        )
        .session
    };
    let a1 = session(heavy, kg(100, 0), &[5, 5, 5]);
    let b1 = session(volume, kg(70, 0), &[10, 10, 10]);
    let a2 = session(heavy, kg(102, 50), &[5, 5, 5]);
    let b2 = session(volume, kg(70, 0), &[11, 10, 10]);
    let a3 = session(heavy, kg(105, 0), &[5, 5, 5]);
    let b3 = session(volume, kg(70, 0), &[12, 11, 10]);

    /* B1 has no earlier volume day, so it falls back to the heavy day and
     * reads as a regression (e1RM 93.33 vs 116.67 kg). From then on each
     * template compares with itself. */
    assert_eq!(
        verdicts_of(gym, &[a1, b1, a2, b2, a3, b3]),
        [
            InsufficientData,
            Regressed,
            Progressed,
            Progressed,
            Progressed,
            Progressed
        ]
    );
    assert_eq!(baseline_of(gym, b1), Some((a1, BaselineRule::SameExercise)));
    assert_eq!(
        baseline_of(gym, a2),
        Some((a1, BaselineRule::SameTemplate(heavy)))
    );
    assert_eq!(
        baseline_of(gym, b2),
        Some((b1, BaselineRule::SameTemplate(volume)))
    );
    assert_eq!(
        baseline_of(gym, b3),
        Some((b2, BaselineRule::SameTemplate(volume)))
    );
}

/**
 * A forgotten session imported later, dated between two others, becomes
 * the later one's baseline and changes its verdict (DD-15 rule 3).
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn importing_an_older_session_moves_the_baseline_of_later_ones<S: Store + Clone>(
    gym: &TestGym<S>,
) {
    let squat = lift(gym, "Squat");
    let baseline = |s| baseline_of(gym, s).map(|(session, _)| session);
    let jan_1 = log_at(gym, at(1_767_225_600_000), squat, &sets(kg(100, 0), &[5]));
    let jan_15 = log_at(
        gym,
        at(1_767_225_600_000 + 14 * DAY),
        squat,
        &sets(kg(105, 0), &[5]),
    );
    assert_eq!(
        (baseline(jan_15), verdict_of(gym, jan_15).verdict),
        (Some(jan_1), Progressed)
    );

    /* A forgotten workout from Jan 8 is imported afterwards. */
    let jan_8 = log_at(
        gym,
        at(1_767_225_600_000 + 7 * DAY),
        squat,
        &sets(kg(107, 50), &[5]),
    );
    assert_eq!(
        (baseline(jan_8), verdict_of(gym, jan_8).verdict),
        (Some(jan_1), Progressed)
    );
    assert_eq!(
        (baseline(jan_15), verdict_of(gym, jan_15).verdict),
        (Some(jan_8), Regressed)
    );
}

/**
 * Replaying a command changes nothing and returns the first outcome again
 * (S-7), so verdicts stay as they were after the first application.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_replayed_command_never_changes_a_verdict<S: Store + Clone>(gym: &TestGym<S>) {
    let squat = lift(gym, "Squat");
    log(gym, squat, sets(kg(100, 0), &[5]));
    let today = gym.log_session(&SessionPlan::new().exercise(squat, sets(kg(100, 0), &[5])));
    let before = verdicts(gym, today.session);

    let entry = *today.entries.first().expect("one entry was logged");
    let extra = Command::new(
        gym.command_id(),
        working(kg(100, 0), 5).log_into(today.session, entry),
    );
    let first = gym.os().execute(extra.clone()).expect("the set is logged");
    assert!(matches!(first, CommandOutcome::SetLogged(_)), "{first:?}");
    let after_first = verdicts(gym, today.session);
    assert_ne!(after_first, before, "the extra set is a new working set");
    assert_eq!(gym.os().execute(extra).expect("the replay succeeds"), first);
    assert_eq!(verdicts(gym, today.session), after_first);
}

/**
 * The exercise list reads like a picker: by name ignoring case, then by
 * the exact name, then by ID (creation order, since IDs are time-ordered).
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn the_exercise_list_is_ordered_by_name<S: Store + Clone>(gym: &TestGym<S>) {
    assert_eq!(
        gym.os().exercises().expect("an empty list is read"),
        [],
        "a new store has no exercises"
    );
    let squat = lift(gym, "squat");
    let first_row = lift(gym, "Row");
    let lower_bench = lift(gym, "bench press");
    let deadlift = lift(gym, "Deadlift");
    let second_row = lift(gym, "Row");
    let bench = lift(gym, "Bench Press");

    let listed = gym.os().exercises().expect("the list is read");
    let ids: Vec<ExerciseId> = listed.iter().map(|e| e.id).collect();
    assert_eq!(
        ids,
        [bench, lower_bench, deadlift, first_row, second_row, squat]
    );
    let names: Vec<&str> = listed.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Bench Press",
            "bench press",
            "Deadlift",
            "Row",
            "Row",
            "squat"
        ]
    );
}

/** Every session ID in the history, newest first, read `limit` at a time. */
fn history_ids<S: Store + Clone>(gym: &TestGym<S>, limit: u16) -> Vec<SessionId> {
    let mut ids = Vec::new();
    let mut cursor = None;
    loop {
        let page = gym
            .os()
            .sessions_before(cursor, limit)
            .expect("a page is read");
        ids.extend(page.iter().map(|s| s.header.id));
        match page.last() {
            Some(last) if page.len() == usize::from(limit) => {
                cursor = Some((last.header.started_at, last.header.id));
            }
            Some(_) | None => return ids,
        }
    }
}

/**
 * The history pages newest first, whatever the page size, with no gaps or
 * repeats: unfinished and deload sessions included, a tie in start time
 * broken by the later-created (larger) ID, and an older session imported
 * afterwards slotted in by its date. Logging a new session doesn't shift
 * a page that was already read.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn the_history_pages_newest_first_without_gaps<S: Store + Clone>(gym: &TestGym<S>) {
    let bench = lift(gym, "Bench Press");
    assert_eq!(history_ids(gym, 10), [], "a new store has no history");
    let plan = || SessionPlan::new().exercise(bench, sets(kg(100, 0), &[5]));
    let monday = gym.log_session(&plan()).session;
    let unfinished = gym.log_session(&plan().unfinished()).session;
    let deload = gym.log_session(&plan().deload()).session;
    /* Two imports at the same instant, a day before the rest. */
    let day_before = Timestamp::new(TestGym::START.unix_millis() - DAY, TestGym::START.offset());
    let tie_first = log_at(gym, day_before, bench, &sets(kg(90, 0), &[5]));
    let tie_second = log_at(gym, day_before, bench, &sets(kg(90, 0), &[5]));
    assert!(tie_first < tie_second, "IDs grow in creation order");

    let newest_first = [deload, unfinished, monday, tie_second, tie_first];
    for limit in [1, 2, 3, 5, 50] {
        assert_eq!(history_ids(gym, limit), newest_first, "pages of {limit}");
    }
    assert_eq!(
        gym.os().sessions_before(None, 0).expect("a page is read"),
        [],
        "a limit of zero reads nothing"
    );

    /* Read the first page, log a new session, then read on. */
    let first_page = gym.os().sessions_before(None, 2).expect("a page is read");
    let last = first_page.last().expect("the page is full");
    gym.log_session(&plan());
    let next = gym
        .os()
        .sessions_before(Some((last.header.started_at, last.header.id)), 2)
        .expect("a page is read");
    let next: Vec<SessionId> = next.iter().map(|s| s.header.id).collect();
    assert_eq!(next, [monday, tie_second]);
}
