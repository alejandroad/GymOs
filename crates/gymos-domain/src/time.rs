/*!
 * Points in time.
 *
 * A [`Timestamp`] stores the UTC instant **and** the local offset the user
 * was in, so "Monday's session" stays Monday even after travelling. The
 * domain never reads the clock; timestamps arrive from the engine's `Clock`
 * port or from stored data.
 */

use thiserror::Error;

/** Why a time value was rejected. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TimeError {
    /** A UTC offset outside ±18 hours, the range real time zones use. */
    #[error("UTC offset must be within ±18 hours, got {0} minutes")]
    OffsetOutOfRange(i16),
}

/** A local offset from UTC, in whole minutes (for example `-360` for UTC−6). */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UtcOffset(i16);

impl UtcOffset {
    /** UTC itself. */
    pub const UTC: Self = Self(0);
    /** The most negative offset accepted: UTC−18:00. */
    pub const MIN_MINUTES: i16 = -18 * 60;
    /** The most positive offset accepted: UTC+18:00. */
    pub const MAX_MINUTES: i16 = 18 * 60;

    /**
     * Builds an offset from minutes east of UTC.
     *
     * # Errors
     *
     * [`TimeError::OffsetOutOfRange`] outside ±18 hours.
     */
    pub const fn from_minutes(minutes: i16) -> Result<Self, TimeError> {
        if minutes < Self::MIN_MINUTES || minutes > Self::MAX_MINUTES {
            return Err(TimeError::OffsetOutOfRange(minutes));
        }
        Ok(Self(minutes))
    }

    /** Minutes east of UTC. */
    pub const fn minutes(self) -> i16 {
        self.0
    }
}

/**
 * A UTC instant plus the local offset it was recorded in.
 *
 * Equality compares both parts. To order events in time, compare
 * [`Timestamp::unix_millis`], which ignores the offset.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Timestamp {
    unix_millis: i64,
    offset: UtcOffset,
}

impl Timestamp {
    /** 0000-01-01T00:00:00.000Z, in milliseconds since the Unix epoch. */
    const YEAR_0_MILLIS: i64 = -62_167_219_200_000;
    /** 9999-12-31T23:59:59.999Z. */
    const END_OF_YEAR_9999_MILLIS: i64 = 253_402_300_799_999;

    /**
     * Builds a timestamp from milliseconds since the Unix epoch (UTC) and
     * the local offset in effect at that moment.
     */
    pub const fn new(unix_millis: i64, offset: UtcOffset) -> Self {
        Self {
            unix_millis,
            offset,
        }
    }

    /** Milliseconds since the Unix epoch, in UTC. */
    pub const fn unix_millis(self) -> i64 {
        self.unix_millis
    }

    /** The local offset the user was in. */
    pub const fn offset(self) -> UtcOffset {
        self.offset
    }

    /**
     * Whether the year has four digits (0000 to 9999), both in UTC and on
     * the user's clock. RFC 3339, and so the archive format, can't write
     * any other year, so nothing the user enters should have one.
     */
    pub const fn has_four_digit_year(self) -> bool {
        const fn within(millis: i64) -> bool {
            Timestamp::YEAR_0_MILLIS <= millis && millis <= Timestamp::END_OF_YEAR_9999_MILLIS
        }
        /* UTC first: after that, adding the offset can't overflow. The cast
         * only widens; `i64::from` isn't const. */
        within(self.unix_millis) && within(self.unix_millis + self.offset.minutes() as i64 * 60_000)
    }

    /** True if `self` happened strictly before `other`, regardless of offset. */
    pub const fn is_before(self, other: Self) -> bool {
        self.unix_millis < other.unix_millis
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_offsets_within_eighteen_hours() {
        assert_eq!(UtcOffset::from_minutes(-360).unwrap().minutes(), -360);
        assert!(UtcOffset::from_minutes(UtcOffset::MAX_MINUTES).is_ok());
        assert!(UtcOffset::from_minutes(UtcOffset::MIN_MINUTES).is_ok());
    }

    #[test]
    fn rejects_offsets_beyond_eighteen_hours() {
        assert_eq!(
            UtcOffset::from_minutes(18 * 60 + 1),
            Err(TimeError::OffsetOutOfRange(1081))
        );
    }

    #[test]
    fn a_year_has_four_digits_in_utc_and_on_the_users_clock() {
        let at =
            |millis, minutes| Timestamp::new(millis, UtcOffset::from_minutes(minutes).unwrap());
        let (first, last) = (-62_167_219_200_000, 253_402_300_799_999);
        for (millis, offset, expected) in [
            (0, 0, true),
            (first, 0, true),
            (first, 1, true),
            (first, -1, false),
            (first - 1, 0, false),
            (first - 1, 1, false),
            (last, 0, true),
            (last, -1, true),
            (last, 1, false),
            (last + 1, 0, false),
            (last + 1, -1, false),
            (i64::MIN, -1_080, false),
            (i64::MAX, 1_080, false),
        ] {
            assert_eq!(
                at(millis, offset).has_four_digit_year(),
                expected,
                "{millis} at {offset}"
            );
        }
    }

    #[test]
    fn orders_by_instant_not_by_offset() {
        let earlier = Timestamp::new(1_000, UtcOffset::from_minutes(600).unwrap());
        let later = Timestamp::new(2_000, UtcOffset::from_minutes(-600).unwrap());
        assert!(earlier.is_before(later));
        assert!(!later.is_before(earlier));
    }
}
