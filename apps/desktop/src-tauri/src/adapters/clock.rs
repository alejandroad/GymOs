/*!
 * `SystemClock`: the current instant, with the local UTC offset at that
 * instant (T-5, DD-04: "Monday's session stays Monday").
 */

use std::sync::atomic::{AtomicI64, Ordering};

use gymos_domain::{Timestamp, UtcOffset};
use gymos_engine::Clock;

/**
 * The system clock, with the OS time zone's offset (read with `jiff`,
 * which handles Windows and macOS time zones and is safe in a
 * multi-threaded process).
 *
 * Readings never go backwards within one process: if the wall clock is set
 * back (an NTP correction, a manual change), the clock repeats its latest
 * reading until real time catches up. Otherwise a session started just
 * before the change could not be finished: the domain refuses an end
 * before the start.
 */
#[derive(Debug)]
pub struct SystemClock {
    latest_millis: AtomicI64,
}

impl SystemClock {
    /** A clock that has not been read yet. */
    pub const fn new() -> Self {
        Self {
            latest_millis: AtomicI64::new(i64::MIN),
        }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        #[expect(
            clippy::disallowed_methods,
            reason = "SystemClock is the one real clock (T-5); everything else reads the Clock port"
        )]
        let now = jiff::ZonedDateTime::now();
        let reading = from_zoned(&now);
        let previous = self
            .latest_millis
            .fetch_max(reading.unix_millis(), Ordering::Relaxed);
        if previous > reading.unix_millis() {
            Timestamp::new(previous, reading.offset())
        } else {
            reading
        }
    }
}

/**
 * The domain's view of a zoned time: UTC milliseconds plus the offset in
 * whole minutes.
 *
 * Every offset in use today is a whole number of minutes; a historical
 * offset with seconds (local mean time) is truncated toward zero. An offset
 * beyond ±18 hours can't come from a real time zone; it falls back to UTC
 * rather than failing, because the clock can't fail.
 */
fn from_zoned(zoned: &jiff::ZonedDateTime) -> Timestamp {
    let millis = zoned.timestamp().as_millisecond();
    let minutes = zoned.offset().seconds() / 60;
    let offset = i16::try_from(minutes)
        .ok()
        .and_then(|m| UtcOffset::from_minutes(m).ok())
        .unwrap_or_else(|| {
            log::warn!("the OS reported a UTC offset of {minutes} minutes; using UTC");
            UtcOffset::UTC
        });
    Timestamp::new(millis, offset)
}

#[cfg(test)]
mod tests {
    use jiff::tz::{Offset, TimeZone};

    use super::*;

    fn zoned(millis: i64, offset_seconds: i32) -> jiff::ZonedDateTime {
        let offset = Offset::from_seconds(offset_seconds).unwrap();
        jiff::Timestamp::from_millisecond(millis)
            .unwrap()
            .to_zoned_datetime(TimeZone::fixed(offset))
    }

    #[test]
    fn keeps_the_utc_instant_and_the_offset_in_minutes() {
        /* 2026-11-23 07:30 in UTC−6 (Chicago in winter) is 13:30 UTC. */
        let t = from_zoned(&zoned(1_795_440_600_000, -6 * 3_600));
        assert_eq!(
            (t.unix_millis(), t.offset().minutes()),
            (1_795_440_600_000, -360)
        );
        /* Half- and quarter-hour zones: India, Nepal. */
        assert_eq!(from_zoned(&zoned(0, 19_800)).offset().minutes(), 330);
        assert_eq!(from_zoned(&zoned(0, 20_700)).offset().minutes(), 345);
    }

    #[test]
    fn truncates_seconds_and_falls_back_to_utc_beyond_eighteen_hours() {
        /* Amsterdam's local mean time was +00:19:32. */
        assert_eq!(from_zoned(&zoned(0, 1_172)).offset().minutes(), 19);
        assert_eq!(from_zoned(&zoned(0, -1_172)).offset().minutes(), -19);
        let far = from_zoned(&zoned(0, 25 * 3_600));
        assert_eq!(far.offset(), UtcOffset::UTC);
    }
}
