/*! `UuidV7`: fresh, time-ordered IDs. */

use gymos_domain::Uuid;
use gymos_engine::IdGen;

/**
 * UUID version 7 IDs: a millisecond timestamp followed by random bits.
 *
 * They sort by creation time, and `uuid` guarantees that every ID this
 * process generates sorts after the previous one, even within one
 * millisecond and across threads (its shared v7 context keeps a counter).
 * "Last time" breaks a tie in `started_at` by the larger `SessionId`
 * (DD-15), so the later-created session must have the larger ID.
 */
#[derive(Debug, Clone, Copy, Default)]
pub struct UuidV7;

impl IdGen for UuidV7 {
    fn next_id(&self) -> Uuid {
        #[expect(
            clippy::disallowed_methods,
            reason = "UuidV7 is the one real ID source (DD-03); everything else reads the IdGen port"
        )]
        Uuid::now_v7()
    }
}
