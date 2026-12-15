/*!
 * The proleptic Gregorian calendar, in whole days from 1970-01-01.
 *
 * Integer arithmetic only, and exact for every year the format can write
 * (0000 to 9999). The calendar repeats every 400 years (an "era" of 146,097
 * days). Counting years from 1 March puts the leap day last in the year, so
 * a month's first day never depends on whether the year is a leap year.
 */

const DAYS_PER_ERA: i64 = 146_097;
/** Days from 0000-03-01, where era 0 begins, to 1970-01-01. */
const EPOCH_IN_ERA_DAYS: i64 = 719_468;

/** A calendar date. `month` and `day` count from 1. */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Date {
    pub(crate) year: i64,
    pub(crate) month: i64,
    pub(crate) day: i64,
}

impl Date {
    /** The date, if it exists. */
    pub(crate) const fn new(year: i64, month: i64, day: i64) -> Option<Self> {
        if month < 1 || month > 12 || day < 1 || day > days_in_month(year, month) {
            return None;
        }
        Some(Self { year, month, day })
    }

    /** Days from 1970-01-01 to this date; negative before it. */
    pub(crate) const fn to_days(self) -> i64 {
        /* January and February belong to the year that began last March. */
        let year = if self.month <= 2 {
            self.year - 1
        } else {
            self.year
        };
        let era = year.div_euclid(400);
        let year_of_era = year.rem_euclid(400);
        let month_from_march = (self.month + 9) % 12;
        let day_of_year = (153 * month_from_march + 2) / 5 + self.day - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * DAYS_PER_ERA + day_of_era - EPOCH_IN_ERA_DAYS
    }

    /** The date `days` days after 1970-01-01. */
    pub(crate) const fn from_days(days: i64) -> Self {
        let days = days + EPOCH_IN_ERA_DAYS;
        let era = days.div_euclid(DAYS_PER_ERA);
        let day_of_era = days.rem_euclid(DAYS_PER_ERA);
        /* Take out the leap days before dividing by a plain 365. */
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month_from_march = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
        let month = (month_from_march + 2) % 12 + 1;
        let year = era * 400 + year_of_era;
        Self {
            year: if month <= 2 { year + 1 } else { year },
            month,
            day,
        }
    }
}

const fn is_leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

const fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /**
     * Counts every day of 0000–9999 one at a time, so the closed formulas
     * are checked against nothing but the month lengths.
     */
    #[test]
    fn every_day_of_ten_thousand_years_round_trips() {
        let mut days = -719_528; // 0000-01-01, from Python: date(1,1,1) - 366 days
        for year in 0..=9_999 {
            for month in 1..=12 {
                for day in 1..=days_in_month(year, month) {
                    let date = Date::new(year, month, day).unwrap();
                    assert_eq!(date.to_days(), days, "{date:?}");
                    assert_eq!(Date::from_days(days), date);
                    days += 1;
                }
            }
        }
        assert_eq!(days, 2_932_897, "10000-01-01");
    }

    #[test]
    fn known_days_are_right() {
        for ((year, month, day), days) in [
            ((1970, 1, 1), 0),
            ((1969, 12, 31), -1),
            ((2000, 2, 29), 11_016),
            ((2024, 3, 1), 19_783),
            ((1900, 3, 1), -25_508),
        ] {
            assert_eq!(Date::new(year, month, day).unwrap().to_days(), days);
        }
    }

    #[test]
    fn impossible_dates_are_refused() {
        for (year, month, day) in [
            (2026, 0, 1),
            (2026, 13, 1),
            (2026, 1, 0),
            (2026, 1, 32),
            (2026, 4, 31),
            (2025, 2, 29),
            (1900, 2, 29),
            (2100, 2, 29),
            (2024, 2, 30),
        ] {
            assert_eq!(Date::new(year, month, day), None);
        }
        assert!(Date::new(2000, 2, 29).is_some());
        assert!(Date::new(2024, 2, 29).is_some());
        assert!(Date::new(0, 2, 29).is_some());
    }
}
