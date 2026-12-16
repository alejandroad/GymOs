/*!
 * Records and medals (PROMPT-8 §5.1–5.4), over the in-memory fake. The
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
    a_faster_run_earns_its_medal,
    a_first_result_holds_the_record_without_a_medal,
    a_pr_shows_on_the_set_then_on_the_board,
    a_ranked_list_keeps_the_medal_each_row_earned,
    an_imported_history_has_the_same_records,
    deleting_the_gold_promotes_the_next_one,
    rating_an_old_set_changes_no_record,
    the_board_counts_finished_sessions_only,
);
