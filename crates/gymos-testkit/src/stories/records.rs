/*!
 * Stories about records and medals (PROMPT-8 §5.1–5.4), as a lifter sees
 * them: a PR on the set the moment it is logged, the same medal once the
 * workout is finished, on the board, and after every kind of correction.
 *
 * Expected values are worked out by hand from §5.1–5.3 (R-11 A).
 */

use gymos_domain::{
    ActivityDetails, ActivityId, ActivityKind, AttemptSource, Distance, DistanceUnit, ElapsedTime,
    Environment, ExerciseId, Medal, Quantity, RECORDS_VERSION, RecordKind, SessionId, SetId,
    Source, StandardDistance, Subject, TrackingMode,
};
use gymos_engine::{
    CommandOutcome, DeleteSession, Feat, ImportArchive, LogActivity, Medalled, RecordsBoard, Store,
};

use super::{lift, log};
use crate::builders::{kg, rpe, working};
use crate::gym::{SessionPlan, TestGym};

/* ---- helpers ------------------------------------------------------------ */

fn board<S: Store + Clone>(gym: &TestGym<S>) -> RecordsBoard {
    gym.os().records_board().expect("the board is read")
}

/** The medal and kind of each honour, best first. */
fn kinds(medals: &[Medalled]) -> Vec<(RecordKind, Option<Medal>)> {
    medals.iter().map(|m| (m.kind, m.medal)).collect()
}

fn set_of(medalled: &Medalled) -> Option<SetId> {
    match medalled.achievement.attempt.source {
        AttemptSource::Set { set, .. } => Some(set),
        AttemptSource::Session(_) | AttemptSource::Activity(_) | AttemptSource::Period(_) => None,
    }
}

fn medals_of<S: Store + Clone>(gym: &TestGym<S>, session: SessionId) -> Vec<Medalled> {
    let mut found = gym
        .os()
        .medals_of_sessions(&[session])
        .expect("the medals are read");
    found.pop().map_or_else(Vec::new, |(_, medals)| medals)
}

/** The current best's value of one bench category. */
fn best<S: Store + Clone>(gym: &TestGym<S>, exercise: ExerciseId, kind: RecordKind) -> Quantity {
    board(gym)
        .records
        .into_iter()
        .find(|r| r.subject == Subject::Exercise(exercise) && r.kind == kind)
        .expect("the category is on the board")
        .best
        .attempt
        .value
}

fn heaviest_medals<S: Store + Clone>(
    gym: &TestGym<S>,
    sessions: &[SessionId],
) -> Vec<Option<Medal>> {
    sessions
        .iter()
        .map(|&s| {
            medals_of(gym, s)
                .into_iter()
                .find(|m| m.kind == RecordKind::HeaviestLoad)
                .and_then(|m| m.medal)
        })
        .collect()
}

fn run<S: Store + Clone>(
    gym: &TestGym<S>,
    hundredths_km: u32,
    seconds: u32,
    indoor: bool,
) -> ActivityId {
    let outcome = gym
        .run(LogActivity {
            kind: ActivityKind::Run,
            started_at: None,
            elapsed: ElapsedTime::new(seconds).expect("a valid time"),
            details: ActivityDetails {
                distance: Distance::from_hundredths(hundredths_km, DistanceUnit::Kilometres).ok(),
                environment: indoor.then_some(Environment::Indoor),
                ..ActivityDetails::default()
            },
            source: Source::Manual,
        })
        .expect("the run is logged");
    let CommandOutcome::ActivityLogged(id) = outcome else {
        panic!("expected ActivityLogged, got {outcome:?}");
    };
    id
}

/* ---- stories ------------------------------------------------------------ */

/**
 * A PR shows on the set the moment it is logged. A better set later in the
 * workout takes the badge over, because a session is one attempt. Finishing
 * keeps the same medals, and the board's spotlight shows the new gold with
 * what it beat.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_pr_shows_on_the_set_then_on_the_board<S: Store + Clone>(gym: &TestGym<S>) {
    let bench = lift(gym, "Bench Press");
    let before = log(gym, bench, vec![working(kg(100, 0), 5)]);
    let session = gym.start_session(None);
    let entry = gym.add_exercise(session, bench);
    let guide = |gym: &TestGym<S>| {
        gym.os()
            .entry_guide(session, entry)
            .expect("the guide is read")
            .medals
            .expect("the medals are read")
    };

    gym.log_set(session, entry, &working(kg(95, 0), 5));
    assert_eq!(guide(gym), [], "95 kg beats nothing: no medal is normal");

    let pr = gym.log_set(session, entry, &working(kg(102, 50), 5));
    let medals = guide(gym);
    assert_eq!(
        kinds(&medals),
        [
            (RecordKind::EstimatedOneRepMax, Some(Medal::Gold)),
            (RecordKind::HeaviestLoad, Some(Medal::Gold)),
            (RecordKind::RepMax(crate::builders::reps(5)), None),
            (RecordKind::BestSetVolume, None),
            (RecordKind::BestSessionVolume, None),
        ]
    );
    assert!(medals.iter().take(4).all(|m| set_of(m) == Some(pr)));
    let gold = medals.first().expect("a gold");
    assert!(
        !gold.achievement.attempt.settled,
        "the workout is still open"
    );
    let Some(before_e1rm) = gold.before else {
        panic!("a gold names what it beat");
    };
    assert!(matches!(before_e1rm.feat, Feat::Set { session, .. } if session == before));

    /* 105 × 3 is heavier but a lower e1RM (115.5 against 119.58 kg). */
    let heavier = gym.log_set(session, entry, &working(kg(105, 0), 3));
    let medals = guide(gym);
    let holder = |kind| medals.iter().find(|m| m.kind == kind).and_then(set_of);
    assert_eq!(holder(RecordKind::HeaviestLoad), Some(heavier));
    assert_eq!(holder(RecordKind::EstimatedOneRepMax), Some(pr));

    gym.finish(session);
    let finished = medals_of(gym, session);
    let of_bench: Vec<Medalled> = finished
        .iter()
        .filter(|m| m.subject == Subject::Exercise(bench))
        .copied()
        .collect();
    assert_eq!(
        kinds(&of_bench),
        kinds(&medals),
        "the card and the finish agree"
    );
    assert!(finished.iter().all(|m| m.achievement.attempt.settled));
    /* The workout as a whole: the most volume in one session. */
    let overall: Vec<_> = finished
        .iter()
        .filter(|m| m.subject == Subject::Overall)
        .map(|m| (m.kind, m.medal))
        .collect();
    assert_eq!(
        overall,
        [(RecordKind::BestSessionVolume, Some(Medal::Gold))]
    );

    let board = board(gym);
    assert_eq!(board.version, RECORDS_VERSION);
    assert_eq!(board.medals.gold, 3);
    let spotlight = board.spotlight.expect("a newest gold");
    assert_eq!(spotlight.medal, Some(Medal::Gold));
    assert_eq!(
        spotlight.achievement.attempt.source.session(),
        Some(session)
    );
    assert_eq!(board.exercises.len(), 1);
    let e1rm = board
        .records
        .iter()
        .find(|r| r.kind == RecordKind::EstimatedOneRepMax)
        .expect("an e1RM record");
    assert_eq!(e1rm.climb.len(), 2, "the first result, then the PR");
    assert_eq!(e1rm.best_medal, Some(Medal::Gold));
    assert_eq!(e1rm.attempts, 2);
}

/**
 * A first result has no medal anywhere: its record says "First result"
 * (R-3).
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_first_result_holds_the_record_without_a_medal<S: Store + Clone>(gym: &TestGym<S>) {
    let bench = lift(gym, "Bench Press");
    let only = log(gym, bench, vec![working(kg(100, 0), 5)]);
    assert_eq!(medals_of(gym, only), []);
    let board = board(gym);
    assert_eq!(board.medals.gold, 0);
    assert_eq!(board.spotlight, None);
    for record in board
        .records
        .iter()
        .filter(|r| r.subject == Subject::Exercise(bench))
    {
        assert_eq!(record.best_medal, None, "{:?}", record.kind);
        assert_eq!(record.beat, None);
        assert_eq!(record.climb.len(), 1);
    }
}

/**
 * The board counts finished sessions only. A heavier session in progress
 * shows what it would earn now, and nothing on the board moves until it is
 * finished.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn the_board_counts_finished_sessions_only<S: Store + Clone>(gym: &TestGym<S>) {
    let bench = lift(gym, "Bench Press");
    log(gym, bench, vec![working(kg(100, 0), 1)]);
    let open = gym
        .log_session(
            &SessionPlan::new()
                .exercise(bench, [working(kg(110, 0), 1)])
                .unfinished(),
        )
        .session;
    let heavy = kg(100, 0);
    assert_eq!(
        best(gym, bench, RecordKind::HeaviestLoad),
        Quantity::Load(heavy)
    );
    assert_eq!(heaviest_medals(gym, &[open]), [Some(Medal::Gold)]);
    gym.finish(open);
    assert_eq!(
        best(gym, bench, RecordKind::HeaviestLoad),
        Quantity::Load(kg(110, 0))
    );
}

/**
 * Deleting the session that holds gold promotes the next one, and later
 * medals are recomputed.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn deleting_the_gold_promotes_the_next_one<S: Store + Clone>(gym: &TestGym<S>) {
    let bench = lift(gym, "Bench Press");
    let first = log(gym, bench, vec![working(kg(100, 0), 1)]);
    let gold = log(gym, bench, vec![working(kg(105, 0), 1)]);
    let silver = log(gym, bench, vec![working(kg(102, 50), 1)]);
    assert_eq!(
        heaviest_medals(gym, &[first, gold, silver]),
        [None, Some(Medal::Gold), Some(Medal::Silver)]
    );
    gym.run(DeleteSession { session: gold })
        .expect("the session is deleted");
    assert_eq!(
        heaviest_medals(gym, &[first, gold, silver]),
        [None, None, Some(Medal::Gold)]
    );
    assert_eq!(
        best(gym, bench, RecordKind::HeaviestLoad),
        Quantity::Load(kg(102, 50))
    );
}

/**
 * Rating an old set changes no record: records use the reps that were done
 * (R-7). 100 × 8 at RPE 8 would be a 133.3 kg e1RM for a verdict; the record
 * stays 126.67 kg, and the later 125 kg session keeps no medal.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn rating_an_old_set_changes_no_record<S: Store + Clone>(gym: &TestGym<S>) {
    let bench = lift(gym, "Bench Press");
    let logged = gym.log_session(&SessionPlan::new().exercise(bench, [working(kg(100, 0), 8)]));
    let later = log(gym, bench, vec![working(kg(110, 0), 4)]);
    let before = board(gym);
    let medals = medals_of(gym, later);
    let session = gym
        .os()
        .session(logged.session)
        .expect("the session is read");
    let set = session
        .exercises()
        .first()
        .and_then(|entry| entry.sets().first())
        .expect("the set is there")
        .id;
    let entry = *logged.entries.first().expect("one entry");
    gym.run(
        working(kg(100, 0), 8)
            .effort(rpe(16))
            .edit(logged.session, entry, set),
    )
    .expect("the set is rated");
    let after = board(gym);
    assert_eq!(after.records, before.records);
    assert_eq!(after.medals, before.medals);
    assert_eq!(medals_of(gym, later), medals);
}

/**
 * A run earns its medal on its own list: the faster 5K on the road is gold,
 * a treadmill 5K starts its own list, and the board's 5K climbs.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_faster_run_earns_its_medal<S: Store + Clone>(gym: &TestGym<S>) {
    let first = run(gym, 500, 1_500, false);
    let faster = run(gym, 502, 1_470, false);
    let treadmill = run(gym, 500, 1_320, true);
    let medals = gym
        .os()
        .medals_of_runs(&[first, faster, treadmill])
        .expect("the medals are read");
    let five_k = |m: &&Medalled| m.kind == RecordKind::FastestDistance(StandardDistance::FiveK);
    let [(_, of_first), (_, of_faster), (_, of_treadmill)] = medals.as_slice() else {
        panic!("one result per run");
    };
    assert_eq!(of_first.iter().find(five_k), None);
    assert_eq!(
        of_faster.iter().find(five_k).and_then(|m| m.medal),
        Some(Medal::Gold)
    );
    assert!(
        of_treadmill
            .iter()
            .all(|m| !matches!(m.kind, RecordKind::FastestOnTreadmill(_))),
        "a first treadmill result beats nothing"
    );
    let board = board(gym);
    let road = board
        .records
        .iter()
        .find(|r| r.kind == RecordKind::FastestDistance(StandardDistance::FiveK))
        .expect("a road 5K");
    assert_eq!(road.climb.len(), 2);
    let Feat::Run {
        distance,
        elapsed,
        treadmill,
        ..
    } = road.best.feat
    else {
        panic!("a run holds it");
    };
    assert_eq!(distance.map(Distance::millimetres), Some(5_020_000));
    assert_eq!(elapsed.seconds(), 1_470);
    assert!(!treadmill);
    let page = gym
        .os()
        .record_page(
            Subject::Activity(ActivityKind::Run),
            RecordKind::FastestDistance(StandardDistance::FiveK),
            0,
            10,
        )
        .expect("the page is read");
    assert_eq!(page.total, 2);
    let earned: Vec<_> = page.rows.iter().map(|r| (r.place, r.earned)).collect();
    assert_eq!(earned, [(1, Some(Medal::Gold)), (2, None)]);
}

/**
 * A ranked list pages in today's order, and each row keeps the medal it
 * earned on its day: 3rd today can carry a gold (R-4).
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_ranked_list_keeps_the_medal_each_row_earned<S: Store + Clone>(gym: &TestGym<S>) {
    let bench = lift(gym, "Bench Press");
    for hundredths in [10_000, 10_250, 10_500, 10_750] {
        log(
            gym,
            bench,
            vec![working(kg(hundredths / 100, hundredths % 100), 1)],
        );
    }
    let page = |offset, limit| {
        gym.os()
            .record_page(
                Subject::Exercise(bench),
                RecordKind::HeaviestLoad,
                offset,
                limit,
            )
            .expect("the page is read")
    };
    let all = page(0, 10);
    assert_eq!(all.total, 4);
    let rows: Vec<_> = all.rows.iter().map(|r| (r.place, r.earned)).collect();
    assert_eq!(
        rows,
        [
            (1, Some(Medal::Gold)),
            (2, Some(Medal::Gold)),
            (3, Some(Medal::Gold)),
            (4, None),
        ]
    );
    let second = page(2, 2);
    let places: Vec<usize> = second.rows.iter().map(|r| r.place).collect();
    assert_eq!(places, [3, 4]);
    let none = gym
        .os()
        .record_page(
            Subject::Exercise(bench),
            RecordKind::EstimatedOneRepMax,
            0,
            10,
        )
        .expect("the page is read");
    assert_eq!(none.total, 4);
    let empty = gym
        .os()
        .record_page(
            Subject::Activity(ActivityKind::Run),
            RecordKind::FastestDistance(StandardDistance::TenK),
            0,
            10,
        )
        .expect("the page is read");
    assert_eq!((empty.total, empty.summary), (0, None));
}

/**
 * Export, then import into an empty gym: the same board and the same
 * medals. The archive holds no records.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn an_imported_history_has_the_same_records<S: Store + Clone>(gym: &TestGym<S>) {
    let source = TestGym::new();
    let bench = lift(&source, "Bench Press");
    let squat = source.create_exercise("Squat", TrackingMode::WeightReps, None);
    for (load, reps) in [(100, 5), (95, 8), (105, 3), (100, 8)] {
        source.log_session(
            &SessionPlan::new()
                .exercise(bench, [working(kg(load, 0), reps)])
                .exercise(squat, [working(kg(load + 40, 0), reps)]),
        );
    }
    run(&source, 500, 1_500, false);
    run(&source, 500, 1_450, false);
    let snapshot = source.os().export_snapshot().expect("everything is read");
    let expected = gym
        .os()
        .preview_import(&snapshot)
        .expect("a valid snapshot");
    gym.run(ImportArchive { snapshot, expected })
        .expect("the import succeeds");
    let (theirs, ours) = (board(&source), board(gym));
    assert_eq!(ours.records, theirs.records);
    assert_eq!(ours.medals, theirs.medals);
    assert_eq!(ours.spotlight, theirs.spotlight);
    assert!(ours.medals.gold > 0);
}
