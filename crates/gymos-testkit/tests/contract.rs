/*!
 * The store contract, run against the in-memory fake. The SQLite store
 * runs the same scenarios in its own tests.
 */

use gymos_engine::EngineError;
use gymos_testkit::{FakeStore, scenarios};

#[test]
fn missing_entities_read_as_none() -> Result<(), EngineError> {
    scenarios::missing_entities_read_as_none(&FakeStore::new())
}

#[test]
fn committed_writes_are_read_back_whole() -> Result<(), EngineError> {
    scenarios::committed_writes_are_read_back_whole(&FakeStore::new())
}

#[test]
fn every_field_round_trips() -> Result<(), EngineError> {
    scenarios::every_field_round_trips(&FakeStore::new())
}

#[test]
fn saving_an_exercise_replaces_it() -> Result<(), EngineError> {
    scenarios::saving_an_exercise_replaces_it(&FakeStore::new())
}

#[test]
fn a_failed_write_changes_nothing() -> Result<(), EngineError> {
    scenarios::a_failed_write_changes_nothing(&FakeStore::new())
}

#[test]
fn a_write_sees_its_own_changes() -> Result<(), EngineError> {
    scenarios::a_write_sees_its_own_changes(&FakeStore::new())
}

#[test]
fn a_command_is_applied_once() -> Result<(), EngineError> {
    scenarios::a_command_is_applied_once(&FakeStore::new())
}

#[test]
fn every_outcome_round_trips() -> Result<(), EngineError> {
    scenarios::every_outcome_round_trips(&FakeStore::new())
}

#[test]
fn saving_a_session_replaces_it() -> Result<(), EngineError> {
    scenarios::saving_a_session_replaces_it(&FakeStore::new())
}

#[test]
fn deleting_a_session_removes_it_from_every_read() -> Result<(), EngineError> {
    scenarios::deleting_a_session_removes_it_from_every_read(&FakeStore::new())
}

#[test]
fn sessions_containing_lists_every_match() -> Result<(), EngineError> {
    scenarios::sessions_containing_lists_every_match(&FakeStore::new())
}

#[test]
fn an_empty_store_lists_nothing() -> Result<(), EngineError> {
    scenarios::an_empty_store_lists_nothing(&FakeStore::new())
}

#[test]
fn exercises_lists_every_exercise_once() -> Result<(), EngineError> {
    scenarios::exercises_lists_every_exercise_once(&FakeStore::new())
}

#[test]
fn sessions_page_is_newest_first() -> Result<(), EngineError> {
    scenarios::sessions_page_is_newest_first(&FakeStore::new())
}

#[test]
fn sessions_page_is_keyed_by_position() -> Result<(), EngineError> {
    scenarios::sessions_page_is_keyed_by_position(&FakeStore::new())
}

#[test]
fn summaries_say_what_each_session_was() -> Result<(), EngineError> {
    scenarios::summaries_say_what_each_session_was(&FakeStore::new())
}

#[test]
fn unfinished_sessions_are_found_anywhere() -> Result<(), EngineError> {
    scenarios::unfinished_sessions_are_found_anywhere(&FakeStore::new())
}

#[test]
fn activities_are_paged_by_kind_and_deleted() -> Result<(), EngineError> {
    scenarios::activities_are_paged_by_kind_and_deleted(&FakeStore::new())
}

#[test]
fn activities_lists_every_kind() -> Result<(), EngineError> {
    scenarios::activities_lists_every_kind(&FakeStore::new())
}

#[test]
fn deleted_is_told_apart_from_never_stored() -> Result<(), EngineError> {
    scenarios::deleted_is_told_apart_from_never_stored(&FakeStore::new())
}

#[test]
fn ids_belong_to_one_session_for_good() -> Result<(), EngineError> {
    scenarios::ids_belong_to_one_session_for_good(&FakeStore::new())
}

#[test]
fn training_history_reads_every_live_lift() -> Result<(), EngineError> {
    scenarios::training_history_reads_every_live_lift(&FakeStore::new())
}

#[test]
fn run_all_covers_every_scenario() -> Result<(), EngineError> {
    scenarios::run_all(FakeStore::new)
}
