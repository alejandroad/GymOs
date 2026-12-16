/*!
 * Store-generic contract scenarios (kernel-architecture §6.4).
 *
 * Each scenario takes a fresh, empty store and checks one promise the
 * engine relies on. The testkit runs them against [`FakeStore`]; the SQLite
 * store runs the same functions, which proves the fake behaves like the
 * real thing.
 *
 * A broken promise fails an assertion, so these are for tests only.
 *
 * [`FakeStore`]: crate::FakeStore
 */

use gymos_domain::progression::{ProgressionScheme, RepRange};
use gymos_domain::{
    Activity, ActivityId, ActivityKind, Distance, DurationSecs, Effort, Exercise, ExerciseId,
    ImportFormat, LiftSet, Note, Rir, Session, SessionExercise, SessionExerciseId, SessionId,
    SetId, SetMetrics, SetType, Source, TemplateId, Timestamp, TrackingMode, UtcOffset, Uuid,
};
use gymos_engine::{
    CommandId, CommandOutcome, EngineError, IdGen, Missing, ReadTx, RepoError, SessionHeader,
    SessionSummary, Store, TrainingHistory, WriteTx,
};

use crate::builders::{
    SessionBuilder, SetBuilder, activity, at, exercise, kg, lb, name, reps, rpe, working,
};
use crate::seq_ids::SeqIds;

fn bench() -> Exercise {
    exercise(
        ExerciseId::from_uuid(Uuid::from_u128(1)),
        "Bench Press",
        TrackingMode::WeightReps,
    )
}

fn squat() -> Exercise {
    exercise(
        ExerciseId::from_uuid(Uuid::from_u128(2)),
        "Squat",
        TrackingMode::WeightReps,
    )
}

fn session_id(n: u128) -> SessionId {
    SessionId::from_uuid(Uuid::from_u128(0x5E55 << 16 | n))
}

fn entry_id(n: u128) -> SessionExerciseId {
    SessionExerciseId::from_uuid(Uuid::from_u128(0xE << 16 | n))
}

fn command(n: u128) -> CommandId {
    CommandId::from_uuid(Uuid::from_u128(0xC << 16 | n))
}

/** A finished session with three bench sets, from a template. */
fn bench_session(ids: &SeqIds) -> Session {
    SessionBuilder::new(session_id(1), at(1_000))
        .template(TemplateId::from_uuid(Uuid::from_u128(7)))
        .entry(entry_id(1), &bench(), vec![working(kg(100, 0), 8); 3])
        .finished_at(at(5_000))
        .build(ids)
}

fn seed<S: Store>(
    store: &S,
    exercises: &[Exercise],
    sessions: &[Session],
) -> Result<(), EngineError> {
    store.write(|tx| {
        for e in exercises {
            tx.save_exercise(e)?;
        }
        for s in sessions {
            tx.save_session(s)?;
        }
        Ok(())
    })
}

/**
 * Runs every scenario, each against a new store from `make`.
 *
 * # Errors
 *
 * The first store error.
 *
 * # Panics
 *
 * If the store breaks a promise.
 */
pub fn run_all<S: Store>(make: impl Fn() -> S) -> Result<(), EngineError> {
    missing_entities_read_as_none(&make())?;
    committed_writes_are_read_back_whole(&make())?;
    every_field_round_trips(&make())?;
    saving_an_exercise_replaces_it(&make())?;
    a_failed_write_changes_nothing(&make())?;
    a_write_sees_its_own_changes(&make())?;
    a_command_is_applied_once(&make())?;
    every_outcome_round_trips(&make())?;
    saving_a_session_replaces_it(&make())?;
    deleting_a_session_removes_it_from_every_read(&make())?;
    sessions_containing_lists_every_match(&make())?;
    an_empty_store_lists_nothing(&make())?;
    exercises_lists_every_exercise_once(&make())?;
    sessions_page_is_newest_first(&make())?;
    sessions_page_is_keyed_by_position(&make())?;
    summaries_say_what_each_session_was(&make())?;
    unfinished_sessions_are_found_anywhere(&make())?;
    activities_are_paged_by_kind_and_deleted(&make())?;
    activities_lists_every_kind(&make())?;
    deleted_is_told_apart_from_never_stored(&make())?;
    ids_belong_to_one_session_for_good(&make())?;
    training_history_reads_every_live_lift(&make())?;
    Ok(())
}

/**
 * An empty store has no exercises, no sessions and no matches.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn missing_entities_read_as_none<S: Store>(store: &S) -> Result<(), EngineError> {
    store.read(|tx| {
        assert_eq!(tx.exercise(bench().id)?, None);
        assert_eq!(tx.session(session_id(1))?, None);
        assert_eq!(tx.sessions_containing(bench().id)?, []);
        Ok(())
    })
}

/**
 * What one write saved is read back exactly, every field, entry and set.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn committed_writes_are_read_back_whole<S: Store>(store: &S) -> Result<(), EngineError> {
    let session = bench_session(&SeqIds::new());
    seed(store, &[bench()], std::slice::from_ref(&session))?;
    store.read(|tx| {
        assert_eq!(tx.exercise(bench().id)?, Some(bench()));
        assert_eq!(tx.session(session.id())?, Some(session.clone()));
        Ok(())
    })
}

/** One set's measurements in every tracking mode. */
#[expect(
    clippy::expect_used,
    reason = "fixture built from known-valid literals; an invalid one is a bug in the scenario"
)]
fn every_mode_metrics() -> [(TrackingMode, SetMetrics); 8] {
    let secs = |s| DurationSecs::new(s).expect("valid duration");
    [
        (
            TrackingMode::WeightReps,
            SetMetrics::WeightReps {
                load: lb(225, 0),
                reps: reps(5),
            },
        ),
        (
            TrackingMode::BodyweightReps,
            SetMetrics::BodyweightReps { reps: reps(12) },
        ),
        (
            TrackingMode::WeightedBodyweight,
            SetMetrics::WeightedBodyweight {
                added: kg(20, 0),
                reps: reps(6),
            },
        ),
        (
            TrackingMode::AssistedBodyweight,
            SetMetrics::AssistedBodyweight {
                assistance: kg(15, 0),
                reps: reps(8),
            },
        ),
        (
            TrackingMode::Duration,
            SetMetrics::Duration {
                duration: secs(90),
                load: Some(kg(10, 0)),
            },
        ),
        (
            TrackingMode::DistanceLoad,
            SetMetrics::DistanceLoad {
                distance: Distance::from_millimetres(40_000).expect("valid distance"),
                load: kg(32, 0),
                duration: Some(secs(45)),
            },
        ),
        (
            TrackingMode::RepsOnly,
            SetMetrics::RepsOnly { reps: reps(20) },
        ),
        (
            TrackingMode::TimeReps,
            SetMetrics::TimeReps {
                reps: reps(15),
                duration: secs(60),
            },
        ),
    ]
}

/**
 * One exercise per tracking mode, each with a progression scheme, and a
 * finished, imported, titled, noted deload session that logs every set
 * type, both effort scales and a note in every mode. A store that drops any
 * field fails [`every_field_round_trips`].
 */
#[expect(
    clippy::expect_used,
    reason = "fixture built from known-valid literals; an invalid one is a bug in the scenario"
)]
fn rich_fixture() -> (Vec<Exercise>, Session) {
    let scheme = ProgressionScheme::new(
        RepRange::new(reps(6), reps(8)).expect("valid range"),
        kg(2, 50),
    )
    .expect("valid scheme");
    let rir = |r| Effort::Rir(Rir::new(r).expect("valid RIR"));
    let metrics = every_mode_metrics();
    let set_types = [
        SetType::Warmup,
        SetType::Working,
        SetType::Drop,
        SetType::Failure,
        SetType::TopSet,
        SetType::Backoff,
    ];

    let mut session = Session::start(
        session_id(1),
        at(1_000),
        Source::Import {
            format: ImportFormat::Strong,
            importer_version: 3,
        },
    );
    session.set_title(Some(name("Heavy day")));
    session.set_note(Some(
        Note::new("felt strong\nslept well").expect("valid note"),
    ));
    session.set_template(Some(TemplateId::from_uuid(Uuid::from_u128(7))));
    session.set_deload(true);
    let ids = SeqIds::with_prefix(0x5E7 << 64);
    let mut exercises = Vec::new();
    for (n, (mode, metrics)) in (1_u128..).zip(metrics) {
        let mut lift = exercise(
            ExerciseId::from_uuid(Uuid::from_u128(100 + n)),
            "Lift",
            mode,
        );
        lift.scheme = Some(scheme);
        let mut entry = SessionExercise::new(entry_id(n), &lift);
        entry.set_note(Some(Note::new("cue: brace").expect("valid note")));
        for (i, set_type) in set_types.into_iter().enumerate() {
            let effort = if i % 2 == 0 { rpe(17) } else { rir(2) };
            let set = SetBuilder::new(metrics)
                .set_type(set_type)
                .effort(effort)
                .note("set note");
            entry
                .push_set(set.build(SetId::from_uuid(ids.next_id())))
                .expect("set matches its entry's mode");
        }
        session.add_exercise(entry).expect("unique entry ID");
        exercises.push(lift);
    }
    session.finish(at(9_000)).expect("ends after it starts");
    (exercises, session)
}

/**
 * Every field of every type the engine stores survives a write and a read:
 * schemes, all tracking modes and set types, both effort scales, notes,
 * titles, templates, deload marks and import provenance.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn every_field_round_trips<S: Store>(store: &S) -> Result<(), EngineError> {
    let (exercises, session) = rich_fixture();
    seed(store, &exercises, std::slice::from_ref(&session))?;
    store.read(|tx| {
        for e in &exercises {
            assert_eq!(tx.exercise(e.id)?.as_ref(), Some(e));
        }
        assert_eq!(tx.session(session.id())?, Some(session.clone()));
        Ok(())
    })
}

/**
 * Saving an exercise again replaces it, so a renamed exercise or a changed
 * scheme is what the next read sees (D-2).
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn saving_an_exercise_replaces_it<S: Store>(store: &S) -> Result<(), EngineError> {
    let (exercises, _) = rich_fixture();
    let Some(first) = exercises.first() else {
        return Ok(());
    };
    seed(store, std::slice::from_ref(first), &[])?;
    let mut changed = first.clone();
    changed.name = name("Renamed");
    changed.scheme = None;
    seed(store, std::slice::from_ref(&changed), &[])?;
    store.read(|tx| {
        assert_eq!(tx.exercise(first.id)?, Some(changed.clone()));
        Ok(())
    })
}

/**
 * A write whose closure fails leaves no trace: not its saves, not its
 * applied mark. The closure's error comes back unchanged.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn a_failed_write_changes_nothing<S: Store>(store: &S) -> Result<(), EngineError> {
    let ids = SeqIds::new();
    let before = bench_session(&ids);
    seed(store, &[bench()], std::slice::from_ref(&before))?;

    let failure = EngineError::NotFound(Missing::Session(session_id(99)));
    let result: Result<(), EngineError> = store.write(|tx| {
        assert_eq!(tx.begin_command(command(1))?, None);
        tx.save_exercise(&squat())?;
        let mut changed = before.clone();
        changed.set_deload(true);
        tx.save_session(&changed)?;
        tx.finish_command(command(1), CommandOutcome::DeloadSet)?;
        Err(failure.clone())
    });
    assert_eq!(result, Err(failure));

    store.read(|tx| {
        assert_eq!(tx.exercise(squat().id)?, None);
        assert_eq!(tx.session(before.id())?, Some(before.clone()));
        Ok(())
    })?;
    store.write(|tx| {
        assert_eq!(
            tx.begin_command(command(1))?,
            None,
            "the command record was rolled back"
        );
        Ok(())
    })
}

/**
 * Inside a write, reads see the writes made earlier in the same closure.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn a_write_sees_its_own_changes<S: Store>(store: &S) -> Result<(), EngineError> {
    let session = bench_session(&SeqIds::new());
    store.write(|tx| {
        tx.save_exercise(&bench())?;
        tx.save_session(&session)?;
        assert_eq!(tx.exercise(bench().id)?, Some(bench()));
        assert_eq!(tx.session(session.id())?, Some(session.clone()));
        assert_eq!(
            tx.sessions_containing(bench().id)?,
            [SessionHeader::of(&session)]
        );
        Ok(())
    })
}

/**
 * `begin_command` returns `None` for a command never finished, and the
 * outcome it was finished with ever after, within one write and across
 * writes (S-7).
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn a_command_is_applied_once<S: Store>(store: &S) -> Result<(), EngineError> {
    let started = CommandOutcome::SessionStarted(session_id(1));
    store.write(|tx| {
        assert_eq!(tx.begin_command(command(1))?, None);
        tx.finish_command(command(1), started)?;
        assert_eq!(tx.begin_command(command(1))?, Some(started));
        Ok(())
    })?;
    store.write(|tx| {
        assert_eq!(tx.begin_command(command(1))?, Some(started));
        assert_eq!(tx.begin_command(command(2))?, None);
        Ok(())
    })
}

/**
 * Every kind of [`CommandOutcome`], with its ID, is returned exactly as it
 * was recorded.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn every_outcome_round_trips<S: Store>(store: &S) -> Result<(), EngineError> {
    let outcomes = [
        CommandOutcome::ExerciseCreated(bench().id),
        CommandOutcome::SessionStarted(session_id(1)),
        CommandOutcome::ExerciseAdded(entry_id(1)),
        CommandOutcome::SetLogged(SetId::from_uuid(Uuid::from_u128(0x5E7))),
        CommandOutcome::SessionFinished,
        CommandOutcome::DeloadSet,
        CommandOutcome::SetEdited,
        CommandOutcome::SetDeleted,
        CommandOutcome::ExerciseRemoved,
        CommandOutcome::SessionDeleted,
        CommandOutcome::SessionEdited,
        CommandOutcome::ExerciseUpdated,
        CommandOutcome::ActivityLogged(ActivityId::from_uuid(Uuid::from_u128(0xAC))),
        CommandOutcome::ActivityEdited,
        CommandOutcome::ActivityDeleted,
        CommandOutcome::ArchiveImported,
    ];
    store.write(|tx| {
        for (n, outcome) in (1..).zip(outcomes) {
            tx.finish_command(command(n), outcome)?;
        }
        Ok(())
    })?;
    store.write(|tx| {
        for (n, outcome) in (1..).zip(outcomes) {
            assert_eq!(tx.begin_command(command(n))?, Some(outcome));
        }
        Ok(())
    })
}

/**
 * Saving a session again replaces the stored aggregate entirely: entries
 * and sets that are gone from the new value are gone from the store.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn saving_a_session_replaces_it<S: Store>(store: &S) -> Result<(), EngineError> {
    let ids = SeqIds::new();
    let first = SessionBuilder::new(session_id(1), at(1_000))
        .entry(entry_id(1), &bench(), vec![working(kg(100, 0), 8); 3])
        .entry(entry_id(2), &squat(), [working(kg(140, 0), 5)])
        .build(&ids);
    let second = SessionBuilder::new(session_id(1), at(1_000))
        .entry(entry_id(1), &bench(), [working(kg(102, 50), 6)])
        .deload()
        .finished_at(at(9_000))
        .build(&ids);
    seed(store, &[bench(), squat()], &[first])?;
    seed(store, &[], std::slice::from_ref(&second))?;
    store.read(|tx| {
        assert_eq!(tx.session(session_id(1))?, Some(second.clone()));
        assert_eq!(tx.sessions_containing(squat().id)?, []);
        Ok(())
    })
}

/**
 * A deleted session is missing from every read, and only that session is.
 * Deleting one that isn't stored changes nothing, and a deletion in a failed
 * write is rolled back.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn deleting_a_session_removes_it_from_every_read<S: Store>(
    store: &S,
) -> Result<(), EngineError> {
    let ids = SeqIds::new();
    let gone = bench_session(&ids);
    let kept = SessionBuilder::new(session_id(2), at(10_000))
        .entry(entry_id(2), &bench(), [working(kg(90, 0), 5)])
        .build(&ids);
    seed(store, &[bench()], &[gone.clone(), kept.clone()])?;

    let failed = store.write(|tx| -> Result<(), EngineError> {
        tx.delete_session(gone.id())?;
        assert_eq!(tx.session(gone.id())?, None, "a write sees its own changes");
        Err(RepoError::Backend("the write fails".to_owned()).into())
    });
    assert!(failed.is_err());
    store.read(|tx| {
        assert_eq!(tx.session(gone.id())?, Some(gone.clone()), "rolled back");
        Ok(())
    })?;

    store.write(|tx| {
        tx.delete_session(gone.id())?;
        tx.delete_session(gone.id())?;
        Ok(tx.delete_session(session_id(404))?)
    })?;
    store.read(|tx| {
        let left = [SessionHeader::of(&kept)];
        assert_eq!(tx.session(gone.id())?, None);
        assert_eq!(tx.sessions_containing(bench().id)?, left);
        assert_eq!(tx.sessions_page(None, 10)?, left);
        assert_eq!(tx.session(kept.id())?, Some(kept.clone()));
        Ok(())
    })
}

/**
 * `sessions_containing` lists every session with the exercise, finished or
 * not and deload or not, once each, and nothing else.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn sessions_containing_lists_every_match<S: Store>(store: &S) -> Result<(), EngineError> {
    let ids = SeqIds::new();
    let finished = bench_session(&ids);
    let squat_only = SessionBuilder::new(session_id(2), at(10_000))
        .entry(entry_id(2), &squat(), [working(kg(140, 0), 5)])
        .finished_at(at(11_000))
        .build(&ids);
    let twice_unfinished_deload = SessionBuilder::new(session_id(3), at(20_000))
        .entry(entry_id(3), &bench(), [working(kg(80, 0), 8)])
        .entry(entry_id(4), &bench(), [working(kg(60, 0), 12)])
        .deload()
        .build(&ids);
    seed(
        store,
        &[bench(), squat()],
        &[
            finished.clone(),
            squat_only.clone(),
            twice_unfinished_deload.clone(),
        ],
    )?;
    store.read(|tx| {
        let mut benches = tx.sessions_containing(bench().id)?;
        benches.sort_by_key(|h| h.id);
        assert_eq!(
            benches,
            [
                SessionHeader::of(&finished),
                SessionHeader::of(&twice_unfinished_deload)
            ]
        );
        assert_eq!(
            tx.sessions_containing(squat().id)?,
            [SessionHeader::of(&squat_only)]
        );
        let unknown = ExerciseId::from_uuid(Uuid::from_u128(404));
        assert_eq!(tx.sessions_containing(unknown)?, []);
        Ok(())
    })
}

/**
 * An empty store lists no exercises and no sessions.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn an_empty_store_lists_nothing<S: Store>(store: &S) -> Result<(), EngineError> {
    store.read(|tx| {
        assert_eq!(tx.exercises()?, []);
        assert_eq!(tx.sessions_page(None, u16::MAX)?, []);
        assert_eq!(tx.session_summaries(None, u16::MAX)?, []);
        assert_eq!(tx.unfinished_sessions()?, []);
        Ok(())
    })
}

/**
 * `exercises` lists every saved exercise exactly once, as last saved: an
 * exercise saved twice appears once, with its new name.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn exercises_lists_every_exercise_once<S: Store>(store: &S) -> Result<(), EngineError> {
    let (mut exercises, session) = rich_fixture();
    exercises.push(bench());
    exercises.push(squat());
    seed(store, &exercises, std::slice::from_ref(&session))?;
    let mut renamed = bench();
    renamed.name = name("Bench Press (paused)");
    seed(store, std::slice::from_ref(&renamed), &[])?;

    let mut expected: Vec<Exercise> = exercises
        .into_iter()
        .map(|e| {
            if e.id == renamed.id {
                renamed.clone()
            } else {
                e
            }
        })
        .collect();
    expected.sort_by_key(|e| e.id);
    store.read(|tx| {
        let mut listed = tx.exercises()?;
        listed.sort_by_key(|e| e.id);
        assert_eq!(listed, expected);
        Ok(())
    })
}

/** A session at `utc_ms` with a local offset of `offset_min` minutes. */
#[expect(
    clippy::expect_used,
    reason = "fixture built from known-valid literals; an invalid one is a bug in the scenario"
)]
fn local(utc_ms: i64, offset_min: i16) -> Timestamp {
    Timestamp::new(
        utc_ms,
        UtcOffset::from_minutes(offset_min).expect("valid offset"),
    )
}

/**
 * Five sessions, newest first. IDs deliberately don't follow time (only
 * ties are broken by ID), two sessions share a start time (the larger ID is
 * newer, DD-15), local offsets disagree with UTC order, and the mix covers
 * finished, unfinished, deload, template, empty and multi-entry sessions.
 */
fn history(ids: &SeqIds) -> [Session; 5] {
    let one = |n, at| SessionBuilder::new(session_id(n), at);
    [
        /* Newest: 9 s UTC, though its local clock reads earlier than 5 s. */
        one(10, local(9_000, -600))
            .entry(entry_id(11), &bench(), [working(kg(100, 0), 5)])
            .finished_at(local(9_500, -600))
            .build(ids),
        /* A tie at 5 s: session 30 has the larger ID, so it is newer. */
        one(30, local(5_000, 0))
            .entry(entry_id(31), &bench(), [working(kg(90, 0), 5)])
            .entry(entry_id(32), &squat(), [working(kg(120, 0), 5)])
            .entry(entry_id(33), &bench(), [working(kg(60, 0), 10)])
            .build(ids),
        one(20, local(5_000, 600))
            .template(TemplateId::from_uuid(Uuid::from_u128(7)))
            .deload()
            .finished_at(local(6_000, 600))
            .build(ids),
        one(40, local(3_000, 840))
            .entry(entry_id(41), &squat(), [working(kg(140, 0), 3)])
            .finished_at(local(4_000, 840))
            .build(ids),
        /* Oldest, and empty. */
        one(50, local(1_000, 0))
            .finished_at(local(2_000, 0))
            .build(ids),
    ]
}

/** The page cursor that resumes after `session`. */
#[expect(
    clippy::unnecessary_wraps,
    reason = "every caller passes it straight to `sessions_page`, which takes an Option"
)]
fn after(session: &Session) -> Option<(Timestamp, SessionId)> {
    Some((session.started_at(), session.id()))
}

/**
 * `sessions_page` lists every session once, newest first by start time
 * (UTC, ignoring offsets), then by ID, both descending; unfinished,
 * deload and multi-entry sessions included; never more than `limit`.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn sessions_page_is_newest_first<S: Store>(store: &S) -> Result<(), EngineError> {
    let sessions = history(&SeqIds::new());
    /* Saved out of order, so insertion order can't pass for the right one. */
    let mut shuffled = sessions.clone();
    shuffled.rotate_left(2);
    seed(store, &[bench(), squat()], &shuffled)?;
    let headers: Vec<SessionHeader> = sessions.iter().map(SessionHeader::of).collect();
    let first_two: Vec<SessionHeader> = headers.iter().take(2).copied().collect();
    store.read(|tx| {
        assert_eq!(tx.sessions_page(None, u16::MAX)?, headers);
        assert_eq!(tx.sessions_page(None, 5)?, headers);
        assert_eq!(tx.sessions_page(None, 2)?, first_two);
        assert_eq!(tx.sessions_page(None, 0)?, []);
        Ok(())
    })
}

/**
 * Paging resumes strictly after the cursor's position: chained pages cover
 * every session exactly once, a cursor on one of two sessions with the
 * same start time continues with the other (smaller ID), the cursor's
 * offset is ignored, and a cursor that names no stored session still pages
 * by position.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn sessions_page_is_keyed_by_position<S: Store>(store: &S) -> Result<(), EngineError> {
    let sessions = history(&SeqIds::new());
    seed(store, &[bench(), squat()], &sessions)?;
    let [newest, tie_newer, tie_older, older, oldest] = &sessions;
    let headers = |page: &[&Session]| -> Vec<SessionHeader> {
        page.iter().map(|s| SessionHeader::of(s)).collect()
    };
    store.read(|tx| {
        /* Chained pages of two cover everything once. */
        assert_eq!(tx.sessions_page(None, 2)?, headers(&[newest, tie_newer]));
        assert_eq!(
            tx.sessions_page(after(tie_newer), 2)?,
            headers(&[tie_older, older])
        );
        assert_eq!(tx.sessions_page(after(older), 2)?, headers(&[oldest]));
        assert_eq!(tx.sessions_page(after(oldest), 2)?, []);

        /* The tie: the next one is the same start time with the smaller ID. */
        assert_eq!(tx.sessions_page(after(newest), 1)?, headers(&[tie_newer]));
        assert_eq!(
            tx.sessions_page(after(tie_newer), 1)?,
            headers(&[tie_older])
        );

        /* The cursor's offset plays no part. */
        let shifted = Some((local(5_000, -720), tie_newer.id()));
        assert_eq!(tx.sessions_page(shifted, 1)?, headers(&[tie_older]));

        /* A position between the tied pair that names no stored session. */
        let between = Some((local(5_000, 0), session_id(25)));
        assert!(tie_older.id() < session_id(25) && session_id(25) < tie_newer.id());
        assert_eq!(
            tx.sessions_page(between, 10)?,
            headers(&[tie_older, older, oldest])
        );

        /* Cursors before everything and after everything. */
        let before_all = Some((local(0, 0), session_id(0)));
        assert_eq!(tx.sessions_page(before_all, 10)?, []);
        let after_all = Some((local(i64::MAX, 0), session_id(0)));
        assert_eq!(
            tx.sessions_page(after_all, 10)?,
            headers(&[newest, tie_newer, tie_older, older, oldest])
        );
        Ok(())
    })
}

/**
 * A summary has the session's title, the exercise of every entry in order
 * (one done twice is there twice) and the number of live sets, and
 * summaries page like `sessions_page`. A deleted session has none.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn summaries_say_what_each_session_was<S: Store>(store: &S) -> Result<(), EngineError> {
    let mut sessions = history(&SeqIds::new());
    let [newest, tie_newer, tie_older, older, oldest] = &mut sessions;
    newest.set_title(Some(name("Push day")));
    seed(
        store,
        &[bench(), squat()],
        &[
            older.clone(),
            newest.clone(),
            oldest.clone(),
            tie_newer.clone(),
            tie_older.clone(),
        ],
    )?;
    let summary = |session: &Session, title, exercises: &[ExerciseId], sets| SessionSummary {
        header: SessionHeader::of(session),
        title,
        exercises: exercises.to_vec(),
        sets,
    };
    let (bench, squat) = (bench().id, squat().id);
    let expected = [
        summary(newest, Some(name("Push day")), &[bench], 1),
        summary(tie_newer, None, &[bench, squat, bench], 3),
        summary(tie_older, None, &[], 0),
        summary(older, None, &[squat], 1),
        summary(oldest, None, &[], 0),
    ];
    store.read(|tx| {
        assert_eq!(tx.session_summaries(None, 10)?, expected);
        assert_eq!(
            Some(tx.session_summaries(None, 2)?.as_slice()),
            expected.get(..2)
        );
        let rest = tx.session_summaries(after(tie_newer), 2)?;
        assert_eq!(Some(rest.as_slice()), expected.get(2..4));
        assert_eq!(tx.session_summaries(after(oldest), 10)?, []);
        assert_eq!(tx.session_summaries(None, 0)?, []);
        Ok(())
    })?;

    /* A removed set, a removed entry and a deleted session are not counted. */
    if let Some(entry) = newest.entry_mut(entry_id(11)) {
        let set = entry.sets().first().map(|set| set.id);
        assert!(set.and_then(|set| entry.remove_set(set)).is_some());
    }
    assert!(tie_newer.remove_exercise(entry_id(32)).is_some());
    store.write(|tx| {
        tx.save_session(newest)?;
        tx.save_session(tie_newer)?;
        tx.delete_session(older.id())?;
        assert_eq!(
            tx.session_summaries(None, 3)?,
            [
                summary(newest, Some(name("Push day")), &[bench], 0),
                summary(tie_newer, None, &[bench, bench], 2),
                summary(tie_older, None, &[], 0),
            ],
            "a write sees its own changes"
        );
        assert_eq!(tx.session_summaries(None, 10)?.len(), 4);
        Ok(())
    })
}

/**
 * `unfinished_sessions` finds every session without an end, newest first,
 * also one older than finished ones. Finishing or deleting one removes it.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn unfinished_sessions_are_found_anywhere<S: Store>(store: &S) -> Result<(), EngineError> {
    let ids = SeqIds::new();
    let mut sessions = history(&ids).to_vec();
    let ancient = SessionBuilder::new(session_id(60), local(500, 0))
        .deload()
        .entry(entry_id(61), &squat(), [working(kg(140, 0), 3)])
        .build(&ids);
    sessions.push(ancient.clone());
    seed(store, &[bench(), squat()], &sessions)?;
    let found = |store: &S| {
        store.read(|tx| {
            let unfinished = tx.unfinished_sessions()?;
            Ok(unfinished.iter().map(|s| s.header.id).collect::<Vec<_>>())
        })
    };
    assert_eq!(found(store)?, [session_id(30), session_id(60)]);
    store.read(|tx| {
        let unfinished = tx.unfinished_sessions()?;
        assert_eq!(unfinished.last(), Some(&SessionSummary::of(&ancient)));
        Ok(())
    })?;

    store.write(|tx| tx.delete_session(session_id(30)).map_err(Into::into))?;
    assert_eq!(found(store)?, [session_id(60)]);
    let mut done = ancient;
    done.finish(local(800, 0))?;
    store.write(|tx| tx.save_session(&done).map_err(Into::into))?;
    assert_eq!(found(store)?, []);
    Ok(())
}

/**
 * Activities page newest first within their kind, with ties broken by ID,
 * strictly after the cursor. A deleted one is missing from every read.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn activities_are_paged_by_kind_and_deleted<S: Store>(store: &S) -> Result<(), EngineError> {
    let activity =
        |n, kind, started| activity(ActivityId::from_uuid(Uuid::from_u128(n)), kind, at(started));
    let run = |n, started| activity(n, ActivityKind::Run, started);
    let (old, tie, tied, new) = (run(4, 1_000), run(1, 2_000), run(2, 2_000), run(3, 3_000));
    let ride = activity(9, ActivityKind::Ride, 2_000);
    store.write(|tx| {
        for a in [&tied, &new, &ride, &old, &tie] {
            tx.save_activity(a)?;
        }
        Ok(())
    })?;
    store.read(|tx| {
        let page = |before, limit| tx.activities_page(ActivityKind::Run, before, limit);
        assert_eq!(
            page(None, 10)?,
            [new.clone(), tied.clone(), tie.clone(), old.clone()]
        );
        let cursor = Some((tied.started_at(), tied.id()));
        assert_eq!(page(cursor, 10)?, [tie.clone(), old.clone()]);
        assert_eq!(page(cursor, 1)?, std::slice::from_ref(&tie));
        assert_eq!(page(None, 0)?, []);
        assert_eq!(tx.activity(ride.id())?, Some(ride.clone()));
        Ok(())
    })?;
    store.write(|tx| {
        tx.delete_activity(tied.id())?;
        tx.delete_activity(tied.id())?;
        assert_eq!(
            tx.activity(tied.id())?,
            None,
            "a write sees its own changes"
        );
        Ok(())
    })?;
    store.read(|tx| {
        assert_eq!(tx.activity(tied.id())?, None);
        assert_eq!(
            tx.activities_page(ActivityKind::Run, None, 10)?,
            [new, tie, old]
        );
        Ok(())
    })
}

/**
 * `activities` lists every live activity, whatever its kind.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn activities_lists_every_kind<S: Store>(store: &S) -> Result<(), EngineError> {
    let of = |n, kind| activity(ActivityId::from_uuid(Uuid::from_u128(n)), kind, at(1_000));
    let (run, yoga, gone) = (
        of(3, ActivityKind::Run),
        of(1, ActivityKind::Yoga),
        of(2, ActivityKind::Golf),
    );
    store.read(|tx| {
        assert_eq!(tx.activities()?, []);
        Ok(())
    })?;
    store.write(|tx| {
        for a in [&run, &yoga, &gone] {
            tx.save_activity(a)?;
        }
        tx.delete_activity(gone.id())?;
        Ok(())
    })?;
    store.read(|tx| {
        let mut all = tx.activities()?;
        all.sort_by_key(Activity::id);
        assert_eq!(all, [yoga, run]);
        Ok(())
    })
}

/**
 * A deleted session or activity is remembered as deleted, which one that
 * was never stored is not. Deleting something never stored leaves no trace.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn deleted_is_told_apart_from_never_stored<S: Store>(store: &S) -> Result<(), EngineError> {
    let session = bench_session(&SeqIds::new());
    let run = activity(
        ActivityId::from_uuid(Uuid::from_u128(0xAC)),
        ActivityKind::Run,
        at(1_000),
    );
    let deleted = |expected| {
        store.read(|tx| {
            assert_eq!(tx.session_was_deleted(session.id())?, expected);
            assert_eq!(tx.activity_was_deleted(run.id())?, expected);
            Ok(())
        })
    };
    let delete = || {
        store.write(|tx| {
            tx.delete_session(session.id())?;
            tx.delete_activity(run.id())?;
            assert_eq!(tx.session(session.id())?, None);
            Ok(())
        })
    };
    let save = || {
        store.write(|tx| {
            tx.save_exercise(&bench())?;
            tx.save_session(&session)?;
            tx.save_activity(&run)?;
            assert!(!tx.session_was_deleted(session.id())?, "just saved");
            Ok(())
        })
    };
    deleted(false)?;
    delete()?;
    deleted(false)?;
    save()?;
    deleted(false)?;
    delete()?;
    deleted(true)?;
    save()?;
    deleted(false)
}

/**
 * An entry or set ID keeps naming its session after the set, the entry or
 * the whole session is deleted.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn ids_belong_to_one_session_for_good<S: Store>(store: &S) -> Result<(), EngineError> {
    let session = bench_session(&SeqIds::new());
    let sets: Vec<SetId> = session
        .exercises()
        .iter()
        .flat_map(SessionExercise::sets)
        .map(|set| set.id)
        .collect();
    assert_eq!(sets.len(), 3);
    let owned_by = |owner: Option<SessionId>| {
        store.read(|tx| {
            assert_eq!(tx.entry_owner(entry_id(1))?, owner);
            for &set in &sets {
                assert_eq!(tx.set_owner(set)?, owner);
            }
            assert_eq!(tx.entry_owner(entry_id(404))?, None);
            assert_eq!(tx.set_owner(SetId::from_uuid(Uuid::from_u128(404)))?, None);
            Ok(())
        })
    };
    owned_by(None)?;
    seed(store, &[bench()], std::slice::from_ref(&session))?;
    owned_by(Some(session.id()))?;

    let mut emptied = session.clone();
    emptied.remove_exercise(entry_id(1));
    seed(store, &[], &[emptied])?;
    owned_by(Some(session.id()))?;
    store.write(|tx| Ok(tx.delete_session(session.id())?))?;
    owned_by(Some(session.id()))
}

/** A one-minute hold. */
#[expect(
    clippy::expect_used,
    reason = "fixture built from a known-valid literal; an invalid one is a bug in the scenario"
)]
fn one_minute() -> DurationSecs {
    DurationSecs::new(60).expect("valid duration")
}

/** The weight × reps sets of `session` the history must return, in order. */
fn lifts_of(session: &Session, only: Option<ExerciseId>) -> Vec<(SessionId, LiftSet)> {
    session
        .exercises()
        .iter()
        .filter(|entry| only.is_none_or(|id| id == entry.exercise()))
        .flat_map(|entry| {
            entry
                .sets()
                .iter()
                .filter_map(move |set| match set.metrics {
                    SetMetrics::WeightReps { load, reps } => Some((
                        session.id(),
                        LiftSet {
                            exercise: entry.exercise(),
                            set: set.id,
                            set_type: set.set_type,
                            load,
                            reps,
                        },
                    )),
                    SetMetrics::BodyweightReps { .. }
                    | SetMetrics::WeightedBodyweight { .. }
                    | SetMetrics::AssistedBodyweight { .. }
                    | SetMetrics::Duration { .. }
                    | SetMetrics::DistanceLoad { .. }
                    | SetMetrics::RepsOnly { .. }
                    | SetMetrics::TimeReps { .. } => None,
                })
        })
        .collect()
}

/**
 * `training_history` returns every live session and every live weight ×
 * reps set of every type, grouped by session in ID order, then in entry and
 * set order; with an exercise, only the sessions containing it and only its
 * sets. Deleted sessions and sets are gone, and so are other modes' sets.
 *
 * # Errors
 *
 * Any store error.
 *
 * # Panics
 *
 * If the store breaks the promise.
 */
pub fn training_history_reads_every_live_lift<S: Store>(store: &S) -> Result<(), EngineError> {
    let ids = SeqIds::new();
    let plank = exercise(
        ExerciseId::from_uuid(Uuid::from_u128(3)),
        "Plank",
        TrackingMode::Duration,
    );
    let finished = bench_session(&ids);
    let mixed = SessionBuilder::new(session_id(2), at(10_000))
        .entry(
            entry_id(2),
            &squat(),
            [
                working(kg(60, 0), 5).set_type(SetType::Warmup),
                working(kg(140, 0), 5),
            ],
        )
        .entry(entry_id(3), &bench(), [working(lb(225, 0), 5)])
        .entry(
            entry_id(4),
            &plank,
            [SetBuilder::new(SetMetrics::Duration {
                duration: one_minute(),
                load: None,
            })],
        )
        .build(&ids);
    let gone = SessionBuilder::new(session_id(3), at(20_000))
        .entry(entry_id(5), &bench(), [working(kg(200, 0), 1)])
        .finished_at(at(21_000))
        .build(&ids);
    seed(
        store,
        &[bench(), squat(), plank.clone()],
        &[finished.clone(), mixed.clone(), gone.clone()],
    )?;
    /* Delete a session, and one set of another by saving it without it. */
    let mut trimmed = finished.clone();
    let entry = trimmed
        .entry_mut(entry_id(1))
        .ok_or(EngineError::NotFound(Missing::Entry {
            session: finished.id(),
            entry: entry_id(1),
        }))?;
    let dropped = entry.sets().last().map(|set| set.id);
    entry.remove_set(dropped.unwrap_or(SetId::from_uuid(Uuid::nil())));
    store.write(|tx| {
        tx.delete_session(gone.id())?;
        Ok(tx.save_session(&trimmed)?)
    })?;

    store.read(|tx| {
        let TrainingHistory { mut sessions, sets } = tx.training_history(None)?;
        sessions.sort_by_key(|h| h.id);
        assert_eq!(
            sessions,
            [SessionHeader::of(&trimmed), SessionHeader::of(&mixed)]
        );
        let mut expected = lifts_of(&trimmed, None);
        expected.extend(lifts_of(&mixed, None));
        assert_eq!(sets, expected);
        assert_eq!(
            sets.len(),
            5,
            "two bench sets, a warm-up, a squat, a bench in lb"
        );

        let TrainingHistory { mut sessions, sets } = tx.training_history(Some(bench().id))?;
        sessions.sort_by_key(|h| h.id);
        assert_eq!(
            sessions,
            [SessionHeader::of(&trimmed), SessionHeader::of(&mixed)]
        );
        let mut expected = lifts_of(&trimmed, Some(bench().id));
        expected.extend(lifts_of(&mixed, Some(bench().id)));
        assert_eq!(sets, expected);

        let squats = tx.training_history(Some(squat().id))?;
        assert_eq!(squats.sessions, [SessionHeader::of(&mixed)]);
        assert_eq!(squats.sets, lifts_of(&mixed, Some(squat().id)));
        let planks = tx.training_history(Some(plank.id))?;
        assert_eq!(planks.sets, []);
        assert_eq!(planks.sessions.len(), 1);
        Ok(())
    })
}
