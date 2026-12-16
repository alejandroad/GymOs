/*!
 * Local calendar days, weeks and months for the period records
 * (PROMPT-8 §5.2).
 *
 * A day is the one on the wall clock where the training was logged: the
 * timestamp plus the offset stored with it. So 23:30 on Sunday and 00:30 on
 * Monday fall in different weeks, whatever their UTC instants. Weeks start
 * on Monday.
 */

use crate::time::Timestamp;

const MILLIS_PER_DAY: i64 = 86_400_000;
const MILLIS_PER_MINUTE: i64 = 60_000;
/** 1970-01-01, day 0, was a Thursday: three days after a Monday. */
const DAYS_FROM_MONDAY_AT_EPOCH: i64 = 3;

/** A calendar day in the time zone where something was logged. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CalendarDay(i64);

impl CalendarDay {
    /** The local day of a timestamp, by its own stored offset. */
    pub const fn of(at: Timestamp) -> Self {
        let local = at.unix_millis() + at.offset().minutes() as i64 * MILLIS_PER_MINUTE;
        Self(local.div_euclid(MILLIS_PER_DAY))
    }

    /** Days since 1970-01-01. */
    pub const fn days_since_epoch(self) -> i64 {
        self.0
    }

    /** The Monday of this day's week. */
    #[must_use]
    pub const fn monday(self) -> Self {
        Self(self.0 - (self.0 + DAYS_FROM_MONDAY_AT_EPOCH).rem_euclid(7))
    }

    /** The day `days` later (or earlier, if negative). */
    #[must_use]
    pub const fn plus(self, days: i64) -> Self {
        Self(self.0 + days)
    }

    /**
     * The proleptic Gregorian `(year, month, day)`, month and day from 1.
     * Howard Hinnant's `civil_from_days`.
     */
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "month and day are in 1..=12 and 1..=31; a year from an i64 day count fits i64"
    )]
    pub const fn civil(self) -> (i64, u8, u8) {
        let z = self.0 + 719_468;
        let era = z.div_euclid(146_097);
        let day_of_era = z - era * 146_097;
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
        let month = if shifted_month < 10 {
            shifted_month + 3
        } else {
            shifted_month - 9
        };
        let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
        (year, month as u8, day as u8)
    }

    /** The calendar month this day is in. */
    pub const fn month(self) -> CalendarMonth {
        let (year, month, _) = self.civil();
        CalendarMonth { year, month }
    }
}

/** A calendar month. Ordered by time. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CalendarMonth {
    /** The year. */
    pub year: i64,
    /** The month, 1 to 12. */
    pub month: u8,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::UtcOffset;

    fn at(unix_millis: i64, offset_minutes: i16) -> Timestamp {
        Timestamp::new(
            unix_millis,
            UtcOffset::from_minutes(offset_minutes).unwrap(),
        )
    }

    #[test]
    fn the_epoch_is_a_thursday_in_its_monday_week() {
        let day = CalendarDay::of(at(0, 0));
        assert_eq!(day.civil(), (1970, 1, 1));
        assert_eq!(day.monday().civil(), (1969, 12, 29));
    }

    #[test]
    fn civil_dates_match_known_days() {
        /* 2026-12-14 is a Monday: 20_801 days after the epoch. */
        let monday = CalendarDay(20_801);
        assert_eq!(monday.civil(), (2026, 12, 14));
        assert_eq!(monday.monday(), monday);
        assert_eq!(monday.plus(6).monday(), monday);
        assert_eq!(monday.plus(7).monday(), monday.plus(7));
        assert_eq!(CalendarDay(19_782).civil(), (2024, 2, 29));
        assert_eq!(CalendarDay(-1).civil(), (1969, 12, 31));
    }

    #[test]
    fn the_local_day_uses_the_stored_offset() {
        /* 2026-12-13 23:30 at +01:00 is 22:30 UTC, still Sunday locally. */
        let sunday_night = at(1_797_201_000_000, 60);
        /* 2026-12-14 00:30 at +01:00 is 23:30 UTC on Sunday. */
        let monday_morning = at(1_797_204_600_000, 60);
        assert_eq!(CalendarDay::of(sunday_night).civil(), (2026, 12, 13));
        assert_eq!(CalendarDay::of(monday_morning).civil(), (2026, 12, 14));
        assert_ne!(
            CalendarDay::of(sunday_night).monday(),
            CalendarDay::of(monday_morning).monday()
        );
    }

    #[test]
    fn months_order_by_time() {
        assert!(CalendarDay(20_801).month() > CalendarDay(19_782).month());
        assert_eq!(
            CalendarDay(20_801).month(),
            CalendarMonth {
                year: 2026,
                month: 12
            }
        );
    }
}
