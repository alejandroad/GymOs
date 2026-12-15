/*!
 * # gymos-archive
 *
 * The open archive format (docs/archive/README.md): bytes in, domain values
 * out, and back.
 *
 * ## Rules for this crate
 *
 * - **No I/O.** It turns bytes into values and values into bytes. Reading
 *   and writing files is the shell's job.
 * - **The spec decides.** The format is a public promise: a change to what
 *   [`encode`] writes or [`decode`] accepts is a new [`VERSION`].
 * - **Strict.** A file is refused, never repaired: anything the domain would
 *   silently change or drop is an error.
 * - **Errors carry no data.** They say where, never what, so one can be
 *   logged without leaking what someone logged.
 *
 * Rules that need the whole file or the database (an ID used twice, an
 * entry whose exercise is missing) belong to the engine.
 */

mod civil;
mod decimal;
mod decode;
mod dto;
mod encode;
mod error;
mod path;
mod schema;
mod timestamp;

use gymos_domain::{Activity, Exercise, Session, Timestamp};

pub use decode::decode;
pub use encode::encode;
pub use error::ArchiveError;
pub use schema::schema;

/** The value of every archive's `format` field. */
pub const FORMAT: &str = "gymos-archive";

/** The version of the format this crate reads and writes. */
pub const VERSION: u32 = 1;

/** The largest archive accepted or written, in bytes: 64 MiB. */
pub const MAX_BYTES: usize = 64 * 1024 * 1024;

/** Everything one archive holds, as domain values. */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archive {
    /** When the archive was written. */
    pub exported_at: Timestamp,
    /** Every exercise. */
    pub exercises: Vec<Exercise>,
    /** Every session, with its entries and sets. */
    pub sessions: Vec<Session>,
    /** Every activity. */
    pub activities: Vec<Activity>,
}
