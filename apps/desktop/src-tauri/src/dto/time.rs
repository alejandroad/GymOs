/*! Timestamps: a UTC instant plus the local offset it was recorded in (DD-04). */

use gymos_domain::{Timestamp, UtcOffset};
use serde::{Deserialize, Serialize};
use specta::Type;

use super::Invalid;

/**
 * The largest integer a JavaScript number holds exactly: 2^53 − 1.
 * Milliseconds that far from 1970 are about 285,000 years away.
 */
const MAX_SAFE_INTEGER: i64 = (1 << 53) - 1;

/** A UTC instant and the offset the user was in. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TimestampDto {
    /**
     * Milliseconds since the Unix epoch, in UTC. The only 64-bit integer
     * that crosses IPC, so it is typed as a plain `number` on purpose:
     * input beyond ±(2^53 − 1) is rejected, and real clock readings
     * (about 1.8e12 today) are far inside that range.
     */
    #[specta(type = specta_typescript::Number)]
    pub utc_ms: i64,
    /** Minutes east of UTC, within ±18 hours. */
    pub offset_min: i32,
}

impl From<Timestamp> for TimestampDto {
    fn from(t: Timestamp) -> Self {
        Self {
            utc_ms: t.unix_millis(),
            offset_min: i32::from(t.offset().minutes()),
        }
    }
}

impl TryFrom<TimestampDto> for Timestamp {
    type Error = Invalid;

    fn try_from(dto: TimestampDto) -> Result<Self, Invalid> {
        if !(-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&dto.utc_ms) {
            return Err(Invalid::new(
                "utcMs",
                "milliseconds beyond what a JavaScript number holds exactly",
            ));
        }
        let minutes = i16::try_from(dto.offset_min).map_err(|e| Invalid::new("offsetMin", e))?;
        let offset = UtcOffset::from_minutes(minutes).map_err(|e| Invalid::new("offsetMin", e))?;
        Ok(Self::new(dto.utc_ms, offset))
    }
}

impl TimestampDto {
    /**
     * Reads a date the user entered, so its year must have four digits. A
     * year such as 20226 is a slip of the finger, and once stored it would
     * stop every export (DD-16). Dates read back from the database, such as
     * a page's cursor, use `try_from`, which lets a stored one pass.
     */
    pub(crate) fn entered(self) -> Result<Timestamp, Invalid> {
        let timestamp = Timestamp::try_from(self)?;
        if timestamp.has_four_digit_year() {
            Ok(timestamp)
        } else {
            Err(Invalid::new("utcMs", "a year outside 0000 to 9999"))
        }
    }
}
