/*!
 * Exporting and importing everything (DD-16), over the in-memory fake. The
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
    a_link_to_a_deleted_session_is_no_link,
    a_new_summary_of_a_deleted_session_is_added_unlinked,
    a_retried_import_replays,
    a_snapshot_names_only_what_exists,
    an_export_holds_a_long_history_whole,
    an_id_is_used_once_in_a_snapshot,
    every_count_of_a_preview_must_still_hold,
    an_activity_may_link_to_a_session_here,
    an_empty_gym_gets_everything_once,
    an_entry_must_match_the_stored_exercise,
    an_import_adds_to_what_is_here,
    an_import_never_revives_what_was_deleted,
    an_import_never_takes_ids_from_another_session,
    an_imported_session_becomes_last_time,
    an_outdated_preview_is_refused,
    one_difference_refuses_the_whole_import,
);
