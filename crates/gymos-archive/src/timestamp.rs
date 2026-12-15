/*!
 * Timestamps as text: `YYYY-MM-DDThh:mm:ss.sss±hh:mm`, always 29 bytes.
 *
 * The clock part is local time, so the UTC instant is that minus the
 * offset. Both must fall in the years 0000–9999: the local year because it
 * is written in four digits, the UTC year so that other programs, which
 * mostly convert to UTC, can read every file GymOs writes.
 */

use gymos_domain::{Timestamp, UtcOffset};

use crate::civil::Date;

const MS_PER_SECOND: i64 = 1_000;
const MS_PER_MINUTE: i64 = 60 * MS_PER_SECOND;
const MS_PER_HOUR: i64 = 60 * MS_PER_MINUTE;
const MS_PER_DAY: i64 = 24 * MS_PER_HOUR;

/** Why a timestamp in a file was refused. */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TimestampError {
    /** Not the one fixed-width form, or `-00:00`. */
    Form,
    /** The right form, but no such date, time or offset. */
    Value,
}

/** The timestamp as text, or `None` if its year has no four-digit form. */
pub(crate) fn write(timestamp: Timestamp) -> Option<String> {
    /* Checked first, so that adding the offset can't overflow. */
    if !timestamp.has_four_digit_year() {
        return None;
    }
    let offset = timestamp.offset().minutes();
    let local = timestamp.unix_millis() + i64::from(offset) * MS_PER_MINUTE;
    let Date { year, month, day } = Date::from_days(local.div_euclid(MS_PER_DAY));
    let time = local.rem_euclid(MS_PER_DAY);
    let hour = time / MS_PER_HOUR;
    let minute = time / MS_PER_MINUTE % 60;
    let second = time / MS_PER_SECOND % 60;
    let milli = time % MS_PER_SECOND;
    let sign = if offset < 0 { '-' } else { '+' };
    let (offset_hour, offset_minute) = (offset.abs() / 60, offset.abs() % 60);
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{milli:03}\
         {sign}{offset_hour:02}:{offset_minute:02}"
    ))
}

/** Reads a timestamp, accepting only the form [`write`] produces. */
pub(crate) fn read(text: &str) -> Result<Timestamp, TimestampError> {
    #[rustfmt::skip]
    let &[
        y1, y2, y3, y4, b'-', mo1, mo2, b'-', d1, d2, b'T',
        h1, h2, b':', mi1, mi2, b':', s1, s2, b'.', f1, f2, f3,
        sign @ (b'+' | b'-'), oh1, oh2, b':', om1, om2,
    ] = text.as_bytes() else {
        return Err(TimestampError::Form);
    };
    let year = number(&[y1, y2, y3, y4])?;
    let (month, day) = (number(&[mo1, mo2])?, number(&[d1, d2])?);
    let (hour, minute) = (number(&[h1, h2])?, number(&[mi1, mi2])?);
    let (second, milli) = (number(&[s1, s2])?, number(&[f1, f2, f3])?);
    let (offset_hour, offset_minute) = (number(&[oh1, oh2])?, number(&[om1, om2])?);

    /* RFC 3339 gives `-00:00` a meaning of its own: "offset unknown". */
    if sign == b'-' && offset_hour == 0 && offset_minute == 0 {
        return Err(TimestampError::Form);
    }
    if hour > 23 || minute > 59 || second > 59 || offset_minute > 59 {
        return Err(TimestampError::Value);
    }
    let date = Date::new(year, month, day).ok_or(TimestampError::Value)?;
    let minutes = offset_hour * 60 + offset_minute;
    let minutes = if sign == b'-' { -minutes } else { minutes };
    let offset = i16::try_from(minutes)
        .ok()
        .and_then(|minutes| UtcOffset::from_minutes(minutes).ok())
        .ok_or(TimestampError::Value)?;

    let local = date.to_days() * MS_PER_DAY
        + hour * MS_PER_HOUR
        + minute * MS_PER_MINUTE
        + second * MS_PER_SECOND
        + milli;
    let timestamp = Timestamp::new(local - minutes * MS_PER_MINUTE, offset);
    if !timestamp.has_four_digit_year() {
        return Err(TimestampError::Value);
    }
    Ok(timestamp)
}

/** The value of a few ASCII digits. */
fn number(digits: &[u8]) -> Result<i64, TimestampError> {
    digits.iter().try_fold(0, |value, digit| {
        if !digit.is_ascii_digit() {
            return Err(TimestampError::Form);
        }
        Ok(value * 10 + i64::from(digit - b'0'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST_MS: i64 = -62_167_219_200_000;
    const LAST_MS: i64 = 253_402_300_799_999;

    fn at(ms: i64, minutes: i16) -> Timestamp {
        Timestamp::new(ms, UtcOffset::from_minutes(minutes).unwrap())
    }

    /* The milliseconds come from Python's `datetime`, where it has the year. */
    #[test]
    fn known_instants_read_and_write() {
        for (timestamp, text) in [
            (at(0, 0), "1970-01-01T00:00:00.000+00:00"),
            (at(-1, 0), "1969-12-31T23:59:59.999+00:00"),
            (at(-1, 60), "1970-01-01T00:59:59.999+01:00"),
            (at(0, -30), "1969-12-31T23:30:00.000-00:30"),
            (at(1_709_230_499_999, 345), "2024-02-29T23:59:59.999+05:45"),
            (at(0, 1_080), "1970-01-01T18:00:00.000+18:00"),
            (at(0, -1_080), "1969-12-31T06:00:00.000-18:00"),
            (at(-62_167_219_200_000, 0), "0000-01-01T00:00:00.000+00:00"),
            (at(253_402_300_799_999, 0), "9999-12-31T23:59:59.999+00:00"),
        ] {
            assert_eq!(write(timestamp).as_deref(), Some(text));
            assert_eq!(read(text), Ok(timestamp));
        }
    }

    #[test]
    fn a_year_without_four_digits_is_never_written() {
        for timestamp in [
            at(FIRST_MS - 1, 0),
            at(FIRST_MS, -1),    // local time is in year -1
            at(FIRST_MS - 1, 1), // only UTC is
            at(LAST_MS + 1, 0),
            at(LAST_MS, 1),
            at(LAST_MS + 1, -1),
            at(i64::MIN, -1_080),
            at(i64::MAX, 1_080),
        ] {
            assert_eq!(write(timestamp), None);
        }
    }

    #[test]
    fn a_utc_year_without_four_digits_is_not_read_either() {
        for text in [
            "0000-01-01T00:00:00.000+00:01",
            "9999-12-31T23:59:59.999-00:01",
        ] {
            assert_eq!(read(text), Err(TimestampError::Value));
        }
    }
}
