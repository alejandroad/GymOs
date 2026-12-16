/*!
 * Queries, one file per question. Each runs inside one `store.read` and
 * returns a view model built for the screen, never a stored aggregate the
 * caller could mistake for a write handle.
 */

mod activities;
mod archive;
mod entry_guide;
mod exercises;
mod last_time;
mod records;
mod session_verdicts;
mod sessions;

pub use entry_guide::{EntryGuide, NextTargets};
pub use last_time::{Baseline, BaselineRule};
pub use records::{
    Achievement, Feat, MedalCounts, Medalled, RankedRow, RecordPage, RecordSummary, RecordsBoard,
};
pub use session_verdicts::{EntryOutcome, EntryVerdict, SessionVerdicts};

pub(crate) use activities::activities_before;
pub(crate) use archive::{export_snapshot, preview_import};
pub(crate) use entry_guide::entry_guide;
pub(crate) use exercises::exercises;
pub(crate) use last_time::last_time;
pub(crate) use records::{
    medals_of_runs, medals_of_sessions, recent_medals, record_page, records_board,
};
pub(crate) use session_verdicts::session_verdicts;
pub(crate) use sessions::{session, sessions_before, unfinished_sessions};
