/*!
 * Logging runs (product §3.6), over the in-memory fake. The SQLite store
 * runs the same stories in its own tests.
 */

use gymos_testkit::{TestGym, stories};

macro_rules! stories {
    ($($story:ident),* $(,)?) => {
        $(#[test]
        fn $story() {
            stories::$story(&TestGym::new());
        })*
    };
}

stories!(
    a_deleted_run_stays_deleted,
    a_run_just_finished_started_its_elapsed_time_ago,
    editing_a_run_replaces_its_values,
    runs_are_listed_newest_first,
);
