/*!
 * What guides the logging of a set (DD-17), over the in-memory fake. The
 * SQLite store runs the same stories in its own tests.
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
    a_deload_and_a_first_time_have_nothing_to_beat,
    a_guide_needs_an_entry_of_the_session,
    a_guided_workout_is_told_what_to_beat,
    a_target_needs_a_scheme,
    a_top_set_has_its_own_target,
);
