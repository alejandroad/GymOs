/*!
 * The engine over SQLite (S-9): the shared stories from
 * `gymos_testkit::stories`, plus what only a real transaction can show:
 * rollback across every table, panic safety, and agreement with the fake
 * on a seeded history.
 */

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test setup helpers; a panic is a failed test"
)]

#[path = "support/sqlite.rs"]
mod support;

use std::panic::{AssertUnwindSafe, catch_unwind};

use gymos_domain::{ExerciseId, Source, TrackingMode};
use gymos_engine::{
    Command, CommandOutcome, DomainError, EngineError, FinishSession, LogSet, ReadTx, Store,
    WriteTx,
};
use gymos_testkit::{
    SessionPlan, SetBuilder, TestGym, at, exercise, kg, name, reps, stories, working,
};
use support::{Shared, TABLES, TempDb, count, file_gym, memory, memory_gym};

/* ---- the shared stories ------------------------------------------------- */

/** Each story on an in-memory store and on a file. */
macro_rules! stories {
    ($($story:ident),* $(,)?) => {
        $(mod $story {
            use super::*;

            #[test]
            fn memory() {
                stories::$story(&memory_gym());
            }

            #[test]
            fn file() {
                let db = TempDb::new();
                stories::$story(&file_gym(&db));
            }
        })*
    };
}

stories!(
    walking_skeleton_matches_golden_example_a,
    a_double_progression_cycle_reads_as_progress_until_it_stalls,
    a_deload_week_is_skipped_and_the_block_resumes_from_before_it,
    rotating_templates_each_progress_against_their_own_history,
    importing_an_older_session_moves_the_baseline_of_later_ones,
    a_replayed_command_never_changes_a_verdict,
    the_exercise_list_is_ordered_by_name,
    the_history_pages_newest_first_without_gaps,
    a_deleted_session_is_gone_everywhere,
    a_late_retry_never_revives_a_deleted_set,
    a_set_is_only_found_in_its_own_entry,
    an_edit_replaces_the_whole_set_in_place,
    an_edit_to_another_mode_changes_nothing,
    deleting_the_baseline_session_leaves_nothing_to_compare,
    deleting_twice_replays_or_finds_nothing,
    editing_a_set_below_last_time_regresses,
    editing_a_set_to_last_times_reps_matches,
    removing_the_baseline_entry_leaves_nothing_to_compare,
    simultaneous_edits_never_mix,
    updating_an_exercise_keeps_its_mode_and_history,
    a_deleted_run_stays_deleted,
    a_run_just_finished_started_its_elapsed_time_ago,
    editing_a_run_replaces_its_values,
    runs_are_listed_newest_first,
    a_link_to_a_deleted_session_is_no_link,
    a_new_summary_of_a_deleted_session_is_added_unlinked,
    a_retried_import_replays,
    a_snapshot_names_only_what_exists,
    an_export_holds_a_long_history_whole,
    an_id_is_used_once_in_a_snapshot,
    every_count_of_a_preview_must_still_hold,
    an_activity_may_link_to_a_session_here,
    an_empty_gym_gets_everything_once,
    an_entry_must_match_the_stored_exercise,
    an_import_adds_to_what_is_here,
    an_import_never_revives_what_was_deleted,
    an_import_never_takes_ids_from_another_session,
    an_imported_session_becomes_last_time,
    an_outdated_preview_is_refused,
    one_difference_refuses_the_whole_import,
    a_missing_session_cannot_be_repeated,
    a_refused_session_edit_changes_nothing,
    a_repeated_session_can_have_its_own_title_and_day,
    a_retried_repeat_starts_one_session,
    an_unfinished_session_from_the_past_is_found,
    editing_a_session_replaces_its_details_only,
    finishing_can_remove_what_was_not_done,
    moving_a_start_swaps_which_session_is_last_time,
    repeating_a_session_copies_its_exercises_and_title,
    a_deload_and_a_first_time_have_nothing_to_beat,
    a_guide_needs_an_entry_of_the_session,
    a_guided_workout_is_told_what_to_beat,
    a_target_needs_a_scheme,
    a_top_set_has_its_own_target,
    a_faster_run_earns_its_medal,
    a_first_result_holds_the_record_without_a_medal,
    a_pr_shows_on_the_set_then_on_the_board,
    a_ranked_list_keeps_the_medal_each_row_earned,
    an_imported_history_has_the_same_records,
    deleting_the_gold_promotes_the_next_one,
    rating_an_old_set_changes_no_record,
    the_board_counts_finished_sessions_only,
);

/* ---- rollback under a real transaction ---------------------------------- */

fn row_counts(db: &TempDb) -> Vec<(&'static str, i64)> {
    let conn = db.raw();
    TABLES.iter().map(|&t| (t, count(&conn, t))).collect()
}

#[test]
fn a_command_that_fails_after_begin_command_leaves_no_row_anywhere() {
    let db = TempDb::new();
    let gym = file_gym(&db);
    let bench = gym.create_exercise("Bench Press", TrackingMode::WeightReps, None);
    let session = gym.start_session(None);
    let entry = gym.add_exercise(session, bench);
    gym.log_set(session, entry, &working(kg(100, 0), 8));
    let before = row_counts(&db);

    /* The session started at the clock's first reading; ending at 0 is
     * before that, so the domain refuses after the command was begun and
     * the session loaded. */
    let id = gym.command_id();
    let too_early = FinishSession {
        session,
        ended_at: Some(at(0)),
        remove_empty: false,
    };
    assert!(matches!(
        gym.os().execute(Command::new(id, too_early)),
        Err(EngineError::Domain(DomainError::Session(_)))
    ));
    /* A set in the wrong mode fails after the session is loaded, too. */
    let plank = LogSet {
        metrics: gymos_domain::SetMetrics::RepsOnly { reps: reps(10) },
        ..working(kg(100, 0), 8).log_into(session, entry)
    };
    assert!(gym.os().execute(Command::new(id, plank)).is_err());
    assert_eq!(
        row_counts(&db),
        before,
        "no table changed, applied_commands included"
    );

    /* Nothing of the failed attempts was recorded, so the ID is still free. */
    let fixed = working(kg(100, 0), 8).log_into(session, entry);
    let outcome = gym.os().execute(Command::new(id, fixed)).unwrap();
    assert!(matches!(outcome, CommandOutcome::SetLogged(_)));
}

#[test]
fn a_failed_first_command_writes_nothing_at_all() {
    let db = TempDb::new();
    let gym = file_gym(&db);
    let missing = gymos_domain::SessionId::from_uuid(gymos_domain::Uuid::from_u128(404));
    let result = gym.run(FinishSession {
        session: missing,
        ended_at: None,
        remove_empty: false,
    });
    assert!(matches!(result, Err(EngineError::NotFound(_))));
    assert!(
        row_counts(&db).iter().all(|&(_, n)| n == 0),
        "{:?}",
        row_counts(&db)
    );
}

/* ---- panic safety ------------------------------------------------------- */

#[test]
fn a_panic_inside_write_rolls_back_and_the_store_stays_usable() {
    let store = memory();
    let bench = exercise(
        ExerciseId::from_uuid(gymos_domain::Uuid::from_u128(1)),
        "Bench Press",
        TrackingMode::WeightReps,
    );

    let panicked = catch_unwind(AssertUnwindSafe(|| {
        store.write(|tx| -> Result<(), EngineError> {
            tx.save_exercise(&bench)?;
            panic!("a bug inside a command");
        })
    }));
    assert!(panicked.is_err());

    /* The save was rolled back, and the next transactions work. */
    store
        .read(|tx| {
            assert_eq!(tx.exercise(bench.id)?, None);
            Ok(())
        })
        .unwrap();
    store.write(|tx| Ok(tx.save_exercise(&bench)?)).unwrap();
    store
        .read(|tx| {
            assert_eq!(tx.exercise(bench.id)?, Some(bench.clone()));
            Ok(())
        })
        .unwrap();
}

#[test]
fn a_panic_inside_read_leaves_the_store_usable() {
    let store = memory();
    let panicked = catch_unwind(AssertUnwindSafe(|| {
        store.read(|_| -> Result<(), EngineError> { panic!("a bug inside a query") })
    }));
    assert!(panicked.is_err());
    let bench = ExerciseId::from_uuid(gymos_domain::Uuid::from_u128(1));
    assert_eq!(store.read(|tx| Ok(tx.exercise(bench)?)).unwrap(), None);
}

/* ---- agreement with the fake -------------------------------------------- */

/**
 * A mixed history: several exercises, an exercise logged twice in one
 * session, a deload, an unfinished session, templates and an import.
 */
fn seed_history<S: Store + Clone>(gym: &TestGym<S>) -> Vec<ExerciseId> {
    let bench = gym.create_exercise("Bench Press", TrackingMode::WeightReps, None);
    let squat = gym.create_exercise("Squat", TrackingMode::WeightReps, None);
    let pull_up = gym.create_exercise("Pull-up", TrackingMode::BodyweightReps, None);
    let sets = |n: u16| vec![working(kg(100, 0), n); 3];
    let pulls =
        || vec![SetBuilder::new(gymos_domain::SetMetrics::BodyweightReps { reps: reps(8) }); 2];
    let template = gymos_domain::TemplateId::from_uuid(gymos_domain::Uuid::from_u128(7));
    gym.log_session(
        &SessionPlan::new()
            .exercise(bench, sets(5))
            .exercise(squat, sets(5)),
    );
    gym.log_session(
        &SessionPlan::new()
            .template(template)
            .exercise(bench, sets(6))
            .exercise(bench, sets(4)),
    );
    gym.log_session(
        &SessionPlan::new()
            .deload()
            .exercise(squat, sets(3))
            .exercise(pull_up, pulls()),
    );
    gym.log_session(&SessionPlan::new().unfinished().exercise(pull_up, pulls()));
    let imported = gym
        .run(gymos_engine::StartSession {
            started_at: Some(at(1_700_000_000_000)),
            template: None,
            title: Some(name("Imported")),
            source: Source::Import {
                format: gymos_domain::ImportFormat::Hevy,
                importer_version: 2,
            },
            repeat: None,
        })
        .unwrap();
    let CommandOutcome::SessionStarted(imported) = imported else {
        panic!("expected SessionStarted, got {imported:?}");
    };
    let entry = gym.add_exercise(imported, bench);
    gym.log_set(imported, entry, &working(kg(90, 0), 5));
    vec![bench, squat, pull_up]
}

#[test]
fn sessions_containing_matches_the_fake_on_a_seeded_history() {
    let fake = TestGym::new();
    let sqlite = memory_gym();
    let exercises = seed_history(&fake);
    assert_eq!(seed_history(&sqlite), exercises, "IDs are deterministic");

    for exercise in exercises {
        let mut expected = fake
            .store()
            .read(|tx| Ok(tx.sessions_containing(exercise)?))
            .unwrap();
        let mut actual = sqlite
            .store()
            .read(|tx| Ok(tx.sessions_containing(exercise)?))
            .unwrap();
        assert_ne!(actual, [], "every seeded exercise was logged");
        expected.sort_by_key(|h| h.id);
        actual.sort_by_key(|h| h.id);
        assert_eq!(actual, expected, "{exercise}");
        for header in &actual {
            assert_eq!(
                sqlite
                    .store()
                    .read(|tx| Ok(tx.session(header.id)?))
                    .unwrap(),
                fake.store().read(|tx| Ok(tx.session(header.id)?)).unwrap(),
            );
            assert_eq!(
                sqlite.os().session_verdicts(header.id),
                fake.os().session_verdicts(header.id),
            );
        }
    }
}

#[test]
fn shared_handles_see_the_same_database() {
    let gym = memory_gym();
    let bench = gym.create_exercise("Bench Press", TrackingMode::WeightReps, None);
    let handle: &Shared = gym.store();
    assert!(handle.read(|tx| Ok(tx.exercise(bench)?)).unwrap().is_some());
}
