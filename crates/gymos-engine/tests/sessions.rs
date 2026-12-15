/*!
 * Starting, finishing and correcting whole sessions (PROMPT-7 §6), over the in-memory fake. The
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
    a_missing_session_cannot_be_repeated,
    a_refused_session_edit_changes_nothing,
    a_repeated_session_can_have_its_own_title_and_day,
    a_retried_repeat_starts_one_session,
    an_unfinished_session_from_the_past_is_found,
    editing_a_session_replaces_its_details_only,
    finishing_can_remove_what_was_not_done,
    moving_a_start_swaps_which_session_is_last_time,
    repeating_a_session_copies_its_exercises_and_title,
);
