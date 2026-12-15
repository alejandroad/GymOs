/*!
 * Shared helpers for the shell's integration tests, included by each test
 * file with `#[path]`: an engine over in-memory SQLite with the testkit's
 * deterministic clock and IDs, and the handler calls tests make most.
 */

#![expect(
    clippy::unwrap_used,
    reason = "test setup helpers: an unexpected error is a failed test"
)]
#![allow(
    dead_code,
    reason = "each test file uses a different subset of these helpers, so #[expect] would be unfulfilled in some"
)]

use gymos_desktop::dto::{
    LoadDto, NewExerciseDto, NewSessionDto, NewSetDto, SetMetricsDto, SetTypeDto, TrackingModeDto,
    WeightUnitDto,
};
use gymos_desktop::handlers;
use gymos_domain::{Timestamp, UtcOffset, Uuid};
use gymos_engine::GymOs;
use gymos_store::SqliteStore;
use gymos_testkit::{SeqIds, SteppingClock, TestGym, TestPorts};

/** The engine the handler tests drive: real SQLite, fake clock and IDs. */
pub(crate) type Os = GymOs<TestPorts<SqliteStore>>;

/** 2027-01-01 00:00 UTC, the shell's clock: after everything these tests log. */
pub(crate) const NOW: Timestamp = Timestamp::new(1_798_761_600_000, UtcOffset::UTC);

/** A fresh engine over an empty in-memory database. */
pub(crate) fn os() -> Os {
    GymOs::new(
        SqliteStore::in_memory().unwrap(),
        SteppingClock::new(TestGym::START, SteppingClock::HOUR),
        SeqIds::new(),
    )
}

/** The `n`-th command ID a test uses, as the UI would send it. */
pub(crate) fn cid(n: u128) -> String {
    Uuid::from_u128(0xC0DE << 64 | n).to_string()
}

/** `kg(100)` is 100 kg, as a DTO. */
pub(crate) const fn kg(whole: u32) -> LoadDto {
    LoadDto {
        hundredths: whole * 100,
        unit: WeightUnitDto::Kg,
    }
}

/** A working set of `reps` at `load`, with no effort or note. */
pub(crate) const fn working(load: LoadDto, reps: u32) -> NewSetDto {
    NewSetDto {
        set_type: SetTypeDto::Working,
        metrics: SetMetricsDto::WeightReps { load, reps },
        effort: None,
        note: None,
    }
}

/**
 * Drives the handlers through a whole session, as the UI does: start, add
 * the exercise, log each set, finish. Returns the session and entry IDs.
 * Command IDs start at `first_command`.
 */
pub(crate) fn log_session(
    os: &Os,
    first_command: u128,
    exercise: &str,
    sets: &[NewSetDto],
) -> (String, String) {
    let mut next = first_command;
    let mut command = || {
        next += 1;
        cid(next)
    };
    let session = handlers::start_session(os, NOW, &command(), &NewSessionDto::default()).unwrap();
    let entry = handlers::add_exercise(os, &command(), &session, exercise).unwrap();
    for set in sets {
        handlers::log_set(os, &command(), &session, &entry, set.clone()).unwrap();
    }
    handlers::finish_session(os, NOW, &command(), &session, None).unwrap();
    (session, entry)
}

/** Creates a weight × reps exercise with no scheme and returns its ID. */
pub(crate) fn bench(os: &Os, command: u128) -> String {
    handlers::create_exercise(
        os,
        &cid(command),
        NewExerciseDto {
            name: "Bench Press".to_owned(),
            mode: TrackingModeDto::WeightReps,
            scheme: None,
        },
    )
    .unwrap()
}
