/*!
 * Correcting what was logged (PROMPT-5 §6), over the in-memory fake. The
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
);
