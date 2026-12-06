/*! Stories about logging runs (product §3.6): what is stored, when it happened, and corrections. */

use gymos_domain::{
    Activity, ActivityDetails, ActivityError, ActivityId, ActivityKind, Distance, DistanceUnit,
    ElapsedTime, Pace, Source, Timestamp, Uuid,
};
use gymos_engine::{
    Command, CommandOutcome, DeleteActivity, DomainError, EditActivity, EngineError, LogActivity,
    Missing, Store,
};

use crate::builders::at;
use crate::gym::TestGym;

/* ---- helpers ------------------------------------------------------------ */

fn secs(s: u32) -> ElapsedTime {
    ElapsedTime::new(s).expect("a valid time")
}

/** Only a distance, in hundredths of a kilometre. */
fn km(hundredths: u32) -> ActivityDetails {
    ActivityDetails {
        distance: Distance::from_hundredths(hundredths, DistanceUnit::Kilometres).ok(),
        ..ActivityDetails::default()
    }
}

fn five_km(started_at: Option<Timestamp>) -> LogActivity {
    LogActivity {
        kind: ActivityKind::Run,
        started_at,
        elapsed: secs(1_500),
        details: km(500),
        source: Source::Manual,
    }
}

fn log<S: Store + Clone>(gym: &TestGym<S>, command: LogActivity) -> ActivityId {
    let outcome = gym.run(command).expect("the activity is logged");
    let CommandOutcome::ActivityLogged(id) = outcome else {
        panic!("expected ActivityLogged, got {outcome:?}");
    };
    id
}

/** Every run, newest first. */
fn runs<S: Store + Clone>(gym: &TestGym<S>) -> Vec<Activity> {
    gym.os()
        .activities_before(ActivityKind::Run, None, u16::MAX)
        .expect("the runs are read")
}

fn ids(activities: &[Activity]) -> Vec<ActivityId> {
    activities.iter().map(Activity::id).collect()
}

/* ---- stories ------------------------------------------------------------ */

/**
 * A run logged without a start time just ended, so it started its elapsed
 * time ago. A retry returns the same run and adds nothing.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_run_just_finished_started_its_elapsed_time_ago<S: Store + Clone>(gym: &TestGym<S>) {
    let command = Command::new(gym.command_id(), five_km(None));
    let first = gym.os().execute(command.clone());
    assert_eq!(gym.os().execute(command), first, "a retry");

    let logged = runs(gym);
    let [run] = logged.as_slice() else {
        panic!("expected one run, got {logged:?}");
    };
    /* The clock's first reading is TestGym::START; 25 minutes earlier. */
    let start = TestGym::START;
    assert_eq!(
        run.started_at(),
        Timestamp::new(start.unix_millis() - 1_500_000, start.offset())
    );
    assert_eq!(
        run.pace(DistanceUnit::Kilometres).map(Pace::seconds),
        Some(300)
    );
    assert_eq!(first, Ok(CommandOutcome::ActivityLogged(run.id())));
}

/**
 * Runs page newest first by when they happened, not by when they were
 * logged, and other kinds of activity are not among them.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn runs_are_listed_newest_first<S: Store + Clone>(gym: &TestGym<S>) {
    let middle = log(gym, five_km(Some(at(2_000))));
    let oldest = log(gym, five_km(Some(at(1_000))));
    let newest = log(gym, five_km(Some(at(3_000))));
    log(
        gym,
        LogActivity {
            kind: ActivityKind::Ride,
            ..five_km(Some(at(2_500)))
        },
    );
    assert_eq!(ids(&runs(gym)), [newest, middle, oldest]);

    let page = |cursor| {
        gym.os()
            .activities_before(ActivityKind::Run, cursor, 2)
            .expect("the page is read")
    };
    let first = page(None);
    assert_eq!(ids(&first), [newest, middle]);
    let cursor = first.last().map(|run| (run.started_at(), run.id()));
    assert_eq!(ids(&page(cursor)), [oldest]);
}

/**
 * An edit replaces the time and every detail, clearing what it leaves out,
 * and keeps the run's ID, kind and source. A refused edit changes nothing.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn editing_a_run_replaces_its_values<S: Store + Clone>(gym: &TestGym<S>) {
    let mut noted = five_km(Some(at(1_000)));
    noted.details.note = gymos_domain::Note::new("windy").ok();
    let id = log(gym, noted);
    let edit = EditActivity {
        activity: id,
        started_at: at(5_000),
        elapsed: secs(3_000),
        details: km(1_000),
    };
    assert_eq!(gym.run(edit.clone()), Ok(CommandOutcome::ActivityEdited));
    let expected = Activity::new(
        id,
        ActivityKind::Run,
        at(5_000),
        secs(3_000),
        km(1_000),
        Source::Manual,
    )
    .expect("a valid run");
    assert_eq!(runs(gym), std::slice::from_ref(&expected));

    let refused = gym.run(EditActivity {
        details: ActivityDetails {
            moving: Some(secs(3_001)),
            ..km(1_000)
        },
        ..edit.clone()
    });
    assert_eq!(
        refused,
        Err(EngineError::Domain(DomainError::Activity(
            ActivityError::MovingExceedsElapsed
        )))
    );
    let nowhere = ActivityId::from_uuid(Uuid::from_u128(404));
    assert_eq!(
        gym.run(EditActivity {
            activity: nowhere,
            ..edit
        }),
        Err(EngineError::NotFound(Missing::Activity(nowhere)))
    );
    assert_eq!(runs(gym), [expected]);
}

/**
 * A deleted run is gone, and neither a late retry of the command that
 * logged it nor an edit brings it back.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_deleted_run_stays_deleted<S: Store + Clone>(gym: &TestGym<S>) {
    let command = Command::new(gym.command_id(), five_km(Some(at(1_000))));
    let logged = gym.os().execute(command.clone()).expect("it is logged");
    let CommandOutcome::ActivityLogged(activity) = logged else {
        panic!("expected ActivityLogged, got {logged:?}");
    };
    let delete = Command::new(gym.command_id(), DeleteActivity { activity });
    for _ in 0..2 {
        assert_eq!(
            gym.os().execute(delete.clone()),
            Ok(CommandOutcome::ActivityDeleted)
        );
        assert_eq!(runs(gym), []);
    }
    let missing = Err(EngineError::NotFound(Missing::Activity(activity)));
    assert_eq!(gym.run(DeleteActivity { activity }), missing);
    assert_eq!(
        gym.run(EditActivity {
            activity,
            started_at: at(1_000),
            elapsed: secs(60),
            details: km(100),
        }),
        missing
    );
    assert_eq!(gym.os().execute(command), Ok(logged));
    assert_eq!(runs(gym), []);
}
