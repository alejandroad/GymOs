/*!
 * Stories about moving everything to another GymOs (DD-16): what an import
 * adds, what it leaves alone, and what it refuses.
 *
 * The history always comes from its own gym over the in-memory fake, and
 * the gym under test imports it.
 */

use gymos_domain::{
    Activity, ActivityDetails, ActivityId, ActivityKind, Distance, DistanceUnit, ElapsedTime,
    Exercise, ExerciseId, Session, SessionExerciseId, SessionId, SetId, Source, TrackingMode, Uuid,
};
use gymos_engine::{
    Command, CommandOutcome, DeleteActivity, DeleteSession, EngineError, ImportArchive,
    ImportCounts, ImportError, ImportItem, ImportPreview, LogActivity, Snapshot, SnapshotPlace,
    SnapshotProblem, Store, UpdateExercise, WriteTx,
};

use super::{lift, sets, verdicts};
use crate::builders::{SessionBuilder, activity, at, exercise, kg, name, working};
use crate::gym::{SessionPlan, TestGym};
use crate::seq_ids::SeqIds;

/* ---- helpers ------------------------------------------------------------ */

const fn counts(new: usize, identical: usize, deleted: usize) -> ImportCounts {
    ImportCounts {
        new,
        identical,
        deleted,
    }
}

const fn preview(
    exercises: ImportCounts,
    sessions: ImportCounts,
    activities: ImportCounts,
) -> ImportPreview {
    ImportPreview {
        exercises,
        sessions,
        activities,
        conflict: None,
    }
}

/** Everything in a gym, in a fixed order. */
fn everything<S: Store + Clone>(gym: &TestGym<S>) -> Snapshot {
    let mut all = gym.os().export_snapshot().expect("everything is read");
    all.exercises.sort_by_key(|e| e.id);
    all.sessions.sort_by_key(Session::id);
    all.activities.sort_by_key(Activity::id);
    all
}

fn preview_of<S: Store + Clone>(gym: &TestGym<S>, snapshot: &Snapshot) -> ImportPreview {
    gym.os()
        .preview_import(snapshot)
        .expect("the snapshot is valid")
}

/** Previews, then imports what the preview said. */
fn import<S: Store + Clone>(
    gym: &TestGym<S>,
    snapshot: &Snapshot,
) -> Result<CommandOutcome, EngineError> {
    gym.run(ImportArchive {
        snapshot: snapshot.clone(),
        expected: preview_of(gym, snapshot),
    })
}

/**
 * Two exercises, three sessions (the second progressed, the third is
 * unfinished), a run, and a watch summary linked to the first session.
 */
fn history() -> (TestGym, Snapshot) {
    let gym = TestGym::new();
    let bench = lift(&gym, "Bench Press");
    let squat = lift(&gym, "Squat");
    let log = |reps: &[u16]| {
        gym.log_session(
            &SessionPlan::new()
                .exercise(bench, sets(kg(100, 0), reps))
                .exercise(squat, sets(kg(140, 0), &[5])),
        )
    };
    let first = log(&[8, 8, 7]).session;
    log(&[8, 9, 7]);
    gym.log_session(
        &SessionPlan::new()
            .unfinished()
            .exercise(bench, [working(kg(60, 0), 8)]),
    );
    for (kind, details) in [
        (
            ActivityKind::Run,
            ActivityDetails {
                distance: Distance::from_hundredths(500, DistanceUnit::Kilometres).ok(),
                ..ActivityDetails::default()
            },
        ),
        (
            ActivityKind::StrengthTraining,
            ActivityDetails {
                linked_session: Some(first),
                ..ActivityDetails::default()
            },
        ),
    ] {
        gym.run(LogActivity {
            kind,
            started_at: Some(at(1_000)),
            elapsed: ElapsedTime::new(1_500).expect("a valid time"),
            details,
            source: Source::Manual,
        })
        .expect("the activity is logged");
    }
    let all = everything(&gym);
    assert_eq!(
        (
            all.exercises.len(),
            all.sessions.len(),
            all.activities.len()
        ),
        (2, 3, 2)
    );
    (gym, all)
}

fn uuid(n: u128) -> Uuid {
    Uuid::from_u128(0xA9C << 64 | n)
}

/** A bench session whose IDs no other history uses. */
fn other_session(bench: &Exercise, n: u128) -> Session {
    SessionBuilder::new(SessionId::from_uuid(uuid(n)), at(9_000))
        .entry(
            SessionExerciseId::from_uuid(uuid(n + 1)),
            bench,
            [working(kg(90, 0), 5)],
        )
        .build(&SeqIds::with_prefix(uuid(n).as_u128() << 8))
}

fn nth<T>(items: &[T], n: usize) -> &T {
    items.get(n).expect("the history has that many")
}

/* ---- adding and repeating ----------------------------------------------- */

/**
 * An empty GymOs gets everything, with the same verdicts. Importing the
 * same archive again finds it all there and changes nothing.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn an_empty_gym_gets_everything_once<S: Store + Clone>(gym: &TestGym<S>) {
    let (source, snapshot) = history();
    assert_eq!(
        preview_of(gym, &snapshot),
        preview(counts(2, 0, 0), counts(3, 0, 0), counts(2, 0, 0))
    );
    assert_eq!(everything(gym), Snapshot::default(), "a preview only reads");

    assert_eq!(import(gym, &snapshot), Ok(CommandOutcome::ArchiveImported));
    assert_eq!(everything(gym), snapshot);
    for session in &snapshot.sessions {
        assert_eq!(verdicts(gym, session.id()), verdicts(&source, session.id()));
    }
    for (here, there) in everything(gym).activities.iter().zip(&snapshot.activities) {
        let pace = |a: &Activity| a.pace(DistanceUnit::Miles);
        assert_eq!(pace(here), pace(there));
    }

    assert_eq!(
        preview_of(gym, &snapshot),
        preview(counts(0, 2, 0), counts(0, 3, 0), counts(0, 2, 0))
    );
    assert_eq!(import(gym, &snapshot), Ok(CommandOutcome::ArchiveImported));
    assert_eq!(everything(gym), snapshot);
}

/**
 * An import adds to what is already here, in any order of the file, and an
 * entry may name an exercise that only this GymOs has.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn an_import_adds_to_what_is_here<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, mut snapshot) = history();
    let last = snapshot.sessions.pop().expect("three sessions");
    import(gym, &snapshot).expect("the first part is imported");

    let extra = other_session(nth(&snapshot.exercises, 0), 1);
    let rest = Snapshot {
        sessions: vec![
            extra.clone(),
            last.clone(),
            nth(&snapshot.sessions, 0).clone(),
        ],
        ..Snapshot::default()
    };
    assert_eq!(
        preview_of(gym, &rest),
        preview(counts(0, 0, 0), counts(2, 1, 0), counts(0, 0, 0))
    );
    import(gym, &rest).expect("the rest is imported");
    snapshot.sessions.extend([last, extra]);
    snapshot.sessions.sort_by_key(Session::id);
    assert_eq!(everything(gym), snapshot);
}

/**
 * An export holds every session of a long history, including those that
 * started at the same moment, which is where a paged read could lose one.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn an_export_holds_a_long_history_whole<S: Store + Clone>(gym: &TestGym<S>) {
    const SESSIONS: u32 = 1_100;
    let saved: Vec<Session> = (0..SESSIONS)
        .map(|n| {
            let start = at(i64::from(n / 7) * 1_000);
            SessionBuilder::new(SessionId::from_uuid(uuid(n.into())), start).build(&SeqIds::new())
        })
        .collect();
    gym.store()
        .write(|tx| {
            for session in &saved {
                tx.save_session(session)?;
            }
            Ok(())
        })
        .expect("the history is stored");
    assert_eq!(everything(gym).sessions, saved);
}

/* ---- conflicts ---------------------------------------------------------- */

/** `snapshot` conflicts at `item`, can't be imported, and changes nothing. */
fn assert_conflict<S: Store + Clone>(gym: &TestGym<S>, snapshot: &Snapshot, item: &ImportItem) {
    let before = everything(gym);
    let shown = preview_of(gym, snapshot);
    assert_eq!(shown.conflict.as_ref(), Some(item));
    let refused = Err(EngineError::Import(ImportError::Conflict(item.clone())));
    assert_eq!(import(gym, snapshot), refused);
    /* Claiming there was no conflict doesn't help. */
    let expected = ImportPreview {
        conflict: None,
        ..shown
    };
    assert_eq!(
        gym.run(ImportArchive {
            snapshot: snapshot.clone(),
            expected
        }),
        refused
    );
    assert_eq!(everything(gym), before, "nothing was written");
}

/**
 * One item that differs from the stored one refuses the whole import, even
 * what is new in it. The error names the first such item.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn one_difference_refuses_the_whole_import<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, snapshot) = history();
    import(gym, &snapshot).expect("an empty gym takes everything");
    let mut with_news = snapshot.clone();
    with_news
        .sessions
        .insert(0, other_session(nth(&snapshot.exercises, 0), 1));

    /* One rep more in the first set of the second session. */
    let mut edited = with_news.clone();
    let session = edited.sessions.get_mut(2).expect("a logged session");
    let entry = session.exercises_mut().first_mut().expect("an entry");
    let set = entry.sets().first().expect("a set").id;
    entry
        .replace_set(working(kg(100, 0), 9).build(set))
        .expect("the same mode");
    session.set_title(Some(name("Push day")));
    let conflict = ImportItem::Session {
        id: session.id(),
        started_at: session.started_at(),
        title: Some(name("Push day")),
    };
    assert_conflict(gym, &edited, &conflict);

    let mut run = with_news.clone();
    let activity = run.activities.first_mut().expect("the run");
    activity
        .set_details(ActivityDetails {
            title: Some(name("Tempo run")),
            ..ActivityDetails::default()
        })
        .expect("a title always fits");
    let conflict = ImportItem::Activity {
        id: activity.id(),
        kind: ActivityKind::Run,
        started_at: activity.started_at(),
        title: Some(name("Tempo run")),
    };
    assert_conflict(gym, &run, &conflict);

    /* Renamed here since the export. */
    let bench = nth(&snapshot.exercises, 0);
    gym.run(UpdateExercise {
        exercise: bench.id,
        name: name("Paused Bench Press"),
        scheme: None,
    })
    .expect("the exercise is renamed");
    let conflict = ImportItem::Exercise {
        id: bench.id,
        name: bench.name.clone(),
    };
    assert_conflict(gym, &edited, &conflict);
}

/**
 * A new session can't take an entry or a set from another session, whether
 * that one is live or deleted.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn an_import_never_takes_ids_from_another_session<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, snapshot) = history();
    import(gym, &snapshot).expect("an empty gym takes everything");
    let bench = nth(&snapshot.exercises, 0);
    let owner = nth(&snapshot.sessions, 0);
    let entry = nth(owner.exercises(), 0);
    let set = nth(entry.sets(), 0).id;
    let build = |n, entry: SessionExerciseId, set: SetId| {
        let mut thief = SessionBuilder::new(SessionId::from_uuid(uuid(n)), at(9_000))
            .entry(entry, bench, [])
            .build(&SeqIds::new());
        thief
            .entry_mut(entry)
            .expect("just added")
            .push_set(working(kg(90, 0), 5).build(set))
            .expect("the same mode");
        thief
    };
    let thieves = [
        build(1, entry.id(), SetId::from_uuid(uuid(2))),
        build(3, SessionExerciseId::from_uuid(uuid(4)), set),
    ];
    let refused = || {
        for thief in &thieves {
            let only = Snapshot {
                sessions: vec![thief.clone()],
                ..Snapshot::default()
            };
            let conflict = ImportItem::Session {
                id: thief.id(),
                started_at: thief.started_at(),
                title: None,
            };
            assert_conflict(gym, &only, &conflict);
        }
    };
    refused();
    gym.run(DeleteSession {
        session: owner.id(),
    })
    .expect("the owner is deleted");
    refused();
}

/* ---- deletions ---------------------------------------------------------- */

/**
 * What was deleted here is skipped and stays deleted, even if the archive
 * holds another version of it. The rest is imported.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn an_import_never_revives_what_was_deleted<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, snapshot) = history();
    import(gym, &snapshot).expect("an empty gym takes everything");
    let session = nth(&snapshot.sessions, 1).id();
    let activity = nth(&snapshot.activities, 0).id();
    gym.run(DeleteSession { session }).expect("deleted");
    gym.run(DeleteActivity { activity }).expect("deleted");
    let before = everything(gym);

    let mut archive = snapshot.clone();
    archive
        .sessions
        .push(other_session(nth(&snapshot.exercises, 0), 1));
    archive
        .sessions
        .get_mut(1)
        .expect("the deleted session")
        .set_title(Some(name("Edited elsewhere")));
    assert_eq!(
        preview_of(gym, &archive),
        preview(counts(0, 2, 0), counts(1, 2, 1), counts(0, 1, 1))
    );
    import(gym, &archive).expect("the new session is imported");
    let after = everything(gym);
    assert_eq!(after.activities, before.activities);
    assert_eq!(after.sessions.len(), before.sessions.len() + 1);
    assert!(after.sessions.iter().all(|s| s.id() != session));
}

/**
 * Deleting a session leaves the watch summary that linked to it. The
 * export leaves out that link, so an empty GymOs can import it, and here
 * both the new and the older archive still match what is stored.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_link_to_a_deleted_session_is_no_link<S: Store + Clone>(gym: &TestGym<S>) {
    let (source, older) = history();
    let linked = nth(&older.activities, 1).details().linked_session;
    let session = linked.expect("the summary links to a session");
    source
        .run(DeleteSession { session })
        .expect("the session is deleted");
    let newer = everything(&source);
    let summary = nth(&newer.activities, 1);
    assert_eq!(summary.details().linked_session, None);
    assert_eq!(
        preview_of(&source, &newer),
        preview(counts(0, 2, 0), counts(0, 2, 0), counts(0, 2, 0))
    );
    assert_eq!(
        preview_of(&source, &older),
        preview(counts(0, 2, 0), counts(0, 2, 1), counts(0, 2, 0))
    );
    import(gym, &newer).expect("an empty gym takes it");
    assert_eq!(everything(gym), newer);
}

/**
 * A new summary that links to a session deleted here is added without the
 * link, and then counts as identical.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_new_summary_of_a_deleted_session_is_added_unlinked<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, mut snapshot) = history();
    let summary = snapshot.activities.pop().expect("the linked summary");
    import(gym, &snapshot).expect("an empty gym takes it");
    let session = summary.details().linked_session.expect("a link");
    gym.run(DeleteSession { session }).expect("deleted");

    snapshot.activities.push(summary);
    assert_eq!(
        preview_of(gym, &snapshot).activities,
        counts(1, 1, 0),
        "the summary is new"
    );
    import(gym, &snapshot).expect("the summary is added");
    assert_eq!(preview_of(gym, &snapshot).activities, counts(0, 2, 0));
    let stored = everything(gym);
    assert_eq!(nth(&stored.activities, 1).details().linked_session, None);
}

/* ---- retries and stale previews ----------------------------------------- */

/**
 * A retry of an applied import replays: it writes nothing, so it can't
 * bring back what was deleted in between.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_retried_import_replays<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, snapshot) = history();
    let expected = preview_of(gym, &snapshot);
    let command = Command::new(
        gym.command_id(),
        ImportArchive {
            snapshot: snapshot.clone(),
            expected,
        },
    );
    let applied = Ok(CommandOutcome::ArchiveImported);
    assert_eq!(gym.os().execute(command.clone()), applied);
    assert_eq!(gym.os().execute(command.clone()), applied);
    assert_eq!(everything(gym), snapshot);

    let session = nth(&snapshot.sessions, 0).id();
    gym.run(DeleteSession { session }).expect("deleted");
    let before = everything(gym);
    assert_eq!(gym.os().execute(command), applied);
    assert_eq!(everything(gym), before);
}

/**
 * If what is stored changes after the preview so that something else would
 * happen, the import is refused. A change that doesn't affect it is fine.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn an_outdated_preview_is_refused<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, snapshot) = history();
    let mut part = snapshot.clone();
    part.sessions.truncate(1);
    import(gym, &part).expect("an empty gym takes it");

    let expected = preview_of(gym, &snapshot);
    let late = || {
        gym.run(ImportArchive {
            snapshot: snapshot.clone(),
            expected: expected.clone(),
        })
    };
    let session = nth(&snapshot.sessions, 0).id();
    gym.run(DeleteSession { session }).expect("deleted");
    let before = everything(gym);
    assert_eq!(
        late(),
        Err(EngineError::Import(ImportError::PreviewChanged))
    );
    assert_eq!(everything(gym), before, "nothing was written");

    let expected = preview_of(gym, &snapshot);
    gym.run(ImportArchive {
        snapshot: Snapshot {
            sessions: vec![other_session(nth(&snapshot.exercises, 0), 1)],
            ..Snapshot::default()
        },
        expected: preview(counts(0, 0, 0), counts(1, 0, 0), counts(0, 0, 0)),
    })
    .expect("an unrelated session is added");
    assert_eq!(
        gym.run(ImportArchive { snapshot, expected }),
        Ok(CommandOutcome::ArchiveImported)
    );
}

/**
 * The counts of every kind are compared, not only those of sessions.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn every_count_of_a_preview_must_still_hold<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, snapshot) = history();
    let real = preview_of(gym, &snapshot);
    let off = counts(1, 1, 0);
    for expected in [
        ImportPreview {
            exercises: off,
            ..real.clone()
        },
        ImportPreview {
            sessions: off,
            ..real.clone()
        },
        ImportPreview {
            activities: off,
            ..real.clone()
        },
    ] {
        assert_eq!(
            gym.run(ImportArchive {
                snapshot: snapshot.clone(),
                expected
            }),
            Err(EngineError::Import(ImportError::PreviewChanged))
        );
    }
    assert_eq!(everything(gym), Snapshot::default(), "nothing was written");
}

/**
 * An activity may link to a session that only this GymOs has.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn an_activity_may_link_to_a_session_here<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, mut snapshot) = history();
    let summary = snapshot.activities.pop().expect("the linked summary");
    import(gym, &snapshot).expect("an empty gym takes it");
    let alone = Snapshot {
        activities: vec![summary.clone()],
        ..Snapshot::default()
    };
    import(gym, &alone).expect("the session is here");
    assert_eq!(nth(&everything(gym).activities, 1), &summary);
}

/* ---- snapshots that don't fit together ---------------------------------- */

/** The preview and the import both refuse `bad`, and an empty gym stays empty. */
fn assert_invalid<S: Store + Clone>(
    gym: &TestGym<S>,
    bad: &Snapshot,
    place: SnapshotPlace,
    problem: SnapshotProblem,
) {
    let error = Err(EngineError::Import(ImportError::Invalid { place, problem }));
    assert_eq!(gym.os().preview_import(bad).map(drop), error);
    let import = gym.run(ImportArchive {
        snapshot: bad.clone(),
        expected: ImportPreview::default(),
    });
    assert_eq!(import.map(drop), error);
    assert_eq!(everything(gym), Snapshot::default(), "nothing was written");
}

/** `good` with one change. */
fn with(good: &Snapshot, change: impl FnOnce(&mut Snapshot)) -> Snapshot {
    let mut bad = good.clone();
    change(&mut bad);
    bad
}

/**
 * A snapshot that uses an ID twice for the same kind of thing is refused,
 * even for two sets of one entry, which the domain allows.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn an_id_is_used_once_in_a_snapshot<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, good) = history();
    let refused = |bad: &Snapshot, place| {
        assert_invalid(gym, bad, place, SnapshotProblem::DuplicateId);
    };
    let bench = nth(&good.exercises, 0);
    refused(
        &with(&good, |s| s.exercises.push(bench.clone())),
        SnapshotPlace::Exercise(2),
    );
    refused(
        &with(&good, |s| s.sessions.push(nth(&good.sessions, 0).clone())),
        SnapshotPlace::Session(3),
    );
    refused(
        &with(&good, |s| {
            s.activities.push(nth(&good.activities, 1).clone());
        }),
        SnapshotPlace::Activity(2),
    );
    let taken = nth(nth(&good.sessions, 0).exercises(), 1).id();
    let entry_twice = SessionBuilder::new(SessionId::from_uuid(uuid(1)), at(9_000))
        .entry(taken, bench, [])
        .build(&SeqIds::new());
    refused(
        &with(&good, |s| s.sessions.push(entry_twice)),
        SnapshotPlace::Entry {
            session: 3,
            entry: 0,
        },
    );
    let set_in_two_sessions = with(&good, |s| {
        let taken = nth(nth(nth(&good.sessions, 0).exercises(), 0).sets(), 0);
        let mut session = other_session(bench, 1);
        let entry = session.exercises_mut().first_mut().expect("an entry");
        entry.push_set(taken.clone()).expect("the same mode");
        s.sessions.push(session);
    });
    refused(
        &set_in_two_sessions,
        SnapshotPlace::Set {
            session: 3,
            entry: 0,
            set: 1,
        },
    );
    let set_twice = with(&good, |s| {
        let entry = s
            .sessions
            .get_mut(1)
            .and_then(|s| s.exercises_mut().first_mut())
            .expect("an entry");
        let again = nth(entry.sets(), 0).clone();
        entry.push_set(again).expect("the same mode");
    });
    refused(
        &set_twice,
        SnapshotPlace::Set {
            session: 1,
            entry: 0,
            set: 3,
        },
    );
}

/**
 * A snapshot that names an exercise or a session nobody knows, or logs an
 * exercise in another mode than its own, is refused.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_snapshot_names_only_what_exists<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, good) = history();
    let bench = nth(&good.exercises, 0).id;
    let entry = SnapshotPlace::Entry {
        session: 0,
        entry: 0,
    };
    assert_invalid(
        gym,
        &with(&good, |s| s.exercises.retain(|e| e.id != bench)),
        entry,
        SnapshotProblem::MissingExercise,
    );
    assert_invalid(
        gym,
        &with(&good, |s| {
            s.exercises.retain(|e| e.id != bench);
            let timed = exercise(bench, "Bench Press", TrackingMode::Duration);
            s.exercises.push(timed);
        }),
        entry,
        SnapshotProblem::ModeMismatch,
    );
    /* Even an entry with no sets to contradict it. */
    let timed = exercise(bench, "Bench Press", TrackingMode::Duration);
    let empty = SessionBuilder::new(SessionId::from_uuid(uuid(1)), at(9_000))
        .entry(SessionExerciseId::from_uuid(uuid(2)), &timed, [])
        .build(&SeqIds::new());
    assert_invalid(
        gym,
        &with(&good, |s| s.sessions.push(empty)),
        SnapshotPlace::Entry {
            session: 3,
            entry: 0,
        },
        SnapshotProblem::ModeMismatch,
    );
    let mut summary = activity(
        ActivityId::from_uuid(uuid(1)),
        ActivityKind::StrengthTraining,
        at(1_000),
    );
    summary
        .set_details(ActivityDetails {
            linked_session: Some(SessionId::from_uuid(uuid(404))),
            ..ActivityDetails::default()
        })
        .expect("strength training may link");
    assert_invalid(
        gym,
        &with(&good, |s| s.activities.push(summary)),
        SnapshotPlace::Activity(2),
        SnapshotProblem::MissingSession,
    );
}

/**
 * An entry that names an exercise only this GymOs has must use its mode.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn an_entry_must_match_the_stored_exercise<S: Store + Clone>(gym: &TestGym<S>) {
    let id = ExerciseId::from_uuid(uuid(50));
    let stored = exercise(id, "Plank", TrackingMode::Duration);
    gym.store()
        .write(|tx| Ok(tx.save_exercise(&stored)?))
        .expect("the exercise is stored");
    let before = everything(gym);
    let snapshot = Snapshot {
        sessions: vec![other_session(
            &exercise(id, "Plank", TrackingMode::WeightReps),
            1,
        )],
        ..Snapshot::default()
    };
    let refused = EngineError::Import(ImportError::Invalid {
        place: SnapshotPlace::Entry {
            session: 0,
            entry: 0,
        },
        problem: SnapshotProblem::ModeMismatch,
    });
    assert_eq!(
        gym.os().preview_import(&snapshot).map(drop),
        Err(refused.clone())
    );
    assert_eq!(
        gym.run(ImportArchive {
            snapshot,
            expected: ImportPreview::default()
        })
        .map(drop),
        Err(refused)
    );
    assert_eq!(everything(gym), before);
}

/**
 * Imported sessions are history like any other: the next session is
 * compared with them.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn an_imported_session_becomes_last_time<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, mut snapshot) = history();
    let later = snapshot.sessions.remove(1);
    import(gym, &snapshot).expect("an empty gym takes it");
    let rest = Snapshot {
        sessions: vec![later.clone()],
        ..Snapshot::default()
    };
    import(gym, &rest).expect("the later session is added");
    assert_eq!(
        verdicts(gym, later.id()).tally.progressed,
        1,
        "bench, 8 → 9 reps"
    );
}
