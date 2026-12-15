/*! Runs through the handlers, over real SQLite: typing, showing, correcting and deleting them. */

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: an unexpected success or error is a failed test"
)]

#[path = "support/gym.rs"]
mod support;

use gymos_desktop::dto::{
    DistanceInputDto, DistanceUnitDto, EnvironmentDto, RunDto, RunValuesDto, TimestampDto,
};
use gymos_desktop::error::{ErrorCode, IpcError};
use gymos_desktop::handlers;
use support::{Os, cid, os};

const MORNING: TimestampDto = TimestampDto {
    utc_ms: 1_767_600_000_000,
    offset_min: -360,
};

/** Five kilometres in 25 minutes, with nothing else recorded. */
fn five_km() -> RunValuesDto {
    RunValuesDto {
        seconds: 1_500,
        distance: Some(DistanceInputDto::Typed {
            hundredths: 500,
            unit: DistanceUnitDto::Km,
        }),
        environment: None,
        effort: None,
        title: None,
        moving_seconds: None,
        elevation_metres: None,
        average_heart_rate: None,
        max_heart_rate: None,
        energy_kcal: None,
        note: None,
    }
}

fn runs(os: &Os) -> Vec<RunDto> {
    handlers::list_runs(os, None, 10).unwrap().runs
}

fn rejected<T: std::fmt::Debug>(result: Result<T, IpcError>) -> (ErrorCode, Option<String>) {
    let error = result.unwrap_err();
    (error.code, error.field)
}

#[test]
fn a_run_reads_back_with_its_pace_in_both_units() {
    let os = os();
    let id = handlers::log_run(&os, &cid(1), Some(MORNING), five_km()).unwrap();
    let retried = handlers::log_run(&os, &cid(1), Some(MORNING), five_km());
    assert_eq!(retried.as_ref(), Ok(&id), "a retry is the same run");

    let listed = runs(&os);
    let [run] = listed.as_slice() else {
        panic!("one run, got {listed:#?}");
    };
    assert_eq!(
        (&run.id, run.started_at, run.seconds),
        (&id, MORNING, 1_500)
    );
    let distance = run.distance.as_ref().unwrap();
    assert_eq!(distance.millimetres, 5_000_000);
    let shown =
        |text: &gymos_desktop::dto::DistanceTextDto| format!("{} at {}", text.distance, text.pace);
    /* 5 km is 3.107 mi, and 1500 s over it is 482.8 s per mile. */
    assert_eq!(shown(&distance.km), "5 at 5:00");
    assert_eq!(shown(&distance.mi), "3.11 at 8:03");
}

#[test]
fn every_detail_survives_an_edit_and_the_distance_is_not_rounded() {
    let os = os();
    let full = RunValuesDto {
        environment: Some(EnvironmentDto::Outdoor),
        effort: Some(7),
        title: Some("Tempo".to_owned()),
        moving_seconds: Some(1_450),
        elevation_metres: Some(42),
        average_heart_rate: Some(160),
        max_heart_rate: Some(181),
        energy_kcal: Some(410),
        note: Some("windy\nnegative split".to_owned()),
        ..five_km()
    };
    let id = handlers::log_run(&os, &cid(1), Some(MORNING), full.clone()).unwrap();
    let before = runs(&os).remove(0);

    /* What the form sends when only the note changed. */
    let edited = RunValuesDto {
        distance: Some(DistanceInputDto::Stored {
            millimetres: before.distance.as_ref().unwrap().millimetres,
        }),
        note: Some("calm".to_owned()),
        ..full
    };
    handlers::edit_run(&os, &cid(2), &id, MORNING, edited).unwrap();
    let expected = RunDto {
        note: Some("calm".to_owned()),
        ..before
    };
    assert_eq!(runs(&os), [expected]);
}

#[test]
fn a_rejected_run_says_what_to_fix_and_stores_nothing() {
    let os = os();
    let log = |run| rejected(handlers::log_run(&os, &cid(1), None, run));
    let invalid = |field: &str| (ErrorCode::InvalidInput, Some(field.to_owned()));
    let cases = [
        (
            RunValuesDto {
                seconds: 0,
                ..five_km()
            },
            invalid("run.seconds"),
        ),
        (
            RunValuesDto {
                distance: Some(DistanceInputDto::Typed {
                    hundredths: 100_001,
                    unit: DistanceUnitDto::Km,
                }),
                ..five_km()
            },
            invalid("run.distance"),
        ),
        (
            RunValuesDto {
                effort: Some(11),
                ..five_km()
            },
            invalid("run.perceivedEffort"),
        ),
        (
            RunValuesDto {
                max_heart_rate: Some(300),
                ..five_km()
            },
            invalid("run.maxHeartRate"),
        ),
        (
            RunValuesDto {
                moving_seconds: Some(1_501),
                ..five_km()
            },
            (ErrorCode::MovingExceedsElapsed, None),
        ),
        (
            RunValuesDto {
                average_heart_rate: Some(150),
                max_heart_rate: Some(140),
                ..five_km()
            },
            (ErrorCode::MaxHeartRateBelowAverage, None),
        ),
    ];
    for (run, expected) in cases {
        assert_eq!(log(run), expected);
    }
    assert_eq!(runs(&os), []);
}

/** One such run would stop every export: the format has four-digit years. */
#[test]
fn a_date_with_a_mistyped_year_is_refused() {
    let os = os();
    let id = handlers::log_run(&os, &cid(1), Some(MORNING), five_km()).unwrap();
    let at = |utc_ms| TimestampDto {
        utc_ms,
        offset_min: 0,
    };
    /* 20226-12-01, the first moment of the year 10000, and the year 26. */
    for utc_ms in [
        576_131_097_600_000,
        253_402_300_800_000,
        -61_316_693_640_000,
    ] {
        let expected = (ErrorCode::InvalidInput, Some("startedAt.utcMs".to_owned()));
        let logged = handlers::log_run(&os, &cid(2), Some(at(utc_ms)), five_km());
        assert_eq!(rejected(logged), expected);
        let edited = handlers::edit_run(&os, &cid(3), &id, at(utc_ms), five_km());
        assert_eq!(rejected(edited), expected);
    }
    assert_eq!(runs(&os).len(), 1);
    handlers::edit_run(&os, &cid(4), &id, at(253_402_300_799_999), five_km()).unwrap();
}

#[test]
fn a_deleted_run_is_gone() {
    let os = os();
    let id = handlers::log_run(&os, &cid(1), None, five_km()).unwrap();
    handlers::delete_run(&os, &cid(2), &id).unwrap();
    assert_eq!(runs(&os), []);
    let gone = (ErrorCode::ActivityNotFound, None);
    assert_eq!(rejected(handlers::delete_run(&os, &cid(3), &id)), gone);
    let edit = handlers::edit_run(&os, &cid(4), &id, MORNING, five_km());
    assert_eq!(rejected(edit), gone);
}

#[test]
fn runs_page_with_a_cursor() {
    let os = os();
    for n in 1..=3 {
        handlers::log_run(&os, &cid(n), None, five_km()).unwrap();
    }
    let first = handlers::list_runs(&os, None, 2).unwrap();
    let rest = handlers::list_runs(&os, first.next.clone(), 2).unwrap();
    assert_eq!((first.runs.len(), rest.runs.len(), rest.next), (2, 1, None));
    let all: Vec<RunDto> = first.runs.into_iter().chain(rest.runs).collect();
    assert_eq!(all, runs(&os));
}
