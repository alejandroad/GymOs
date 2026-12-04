/*!
 * The real implementations of the engine's clock and ID ports (DD-03,
 * kernel-architecture §5.6).
 *
 * These are the only places in the workspace that read the system clock,
 * the OS time zone or the OS random source. `clippy.toml` disallows those
 * calls everywhere, and each adapter opts out once with a greppable
 * `#[expect(clippy::disallowed_methods)]`.
 */

mod clock;
mod ids;

pub use clock::SystemClock;
pub use ids::UuidV7;
