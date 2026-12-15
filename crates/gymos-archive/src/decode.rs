/*! Bytes to domain values. */

use core::fmt;

use serde::de::{DeserializeOwned, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

use crate::dto::{ArchiveDto, Object};
use crate::path::Path;
use crate::{Archive, ArchiveError, FORMAT, MAX_BYTES, VERSION};

/**
 * Reads an archive, keeping the file's order.
 *
 * Every value is checked, but not what takes the whole file or a database:
 * IDs used twice, missing exercises, or an entry whose mode differs from
 * its exercise's.
 *
 * # Errors
 *
 * [`ArchiveError`], for the first problem found. A newer version is
 * reported as such even if the rest of the file makes no sense here.
 */
pub fn decode(bytes: &[u8]) -> Result<Archive, ArchiveError> {
    if bytes.len() > MAX_BYTES {
        return Err(ArchiveError::TooLarge);
    }
    parse::<Header>(bytes)?.check()?;
    parse::<ArchiveDto>(bytes)?.into_domain()
}

/**
 * The fields that say how to read the rest. Other fields are skipped, so a
 * later version is recognized whatever it holds.
 */
#[derive(Deserialize)]
struct Header {
    format: Option<Probe>,
    version: Option<Probe>,
}

/**
 * A header value of any type, so that a wrong one can be reported by name.
 * Read by hand because a derived untagged enum first copies the value into
 * memory, whatever its size, and this is the first look at an unknown file.
 */
enum Probe {
    /** A whole number, zero or more. */
    Count(u64),
    /** The text [`FORMAT`]. */
    Format,
    /** Anything else. Its content is skipped, not kept. */
    Other,
}

impl<'de> Deserialize<'de> for Probe {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ProbeVisitor)
    }
}

struct ProbeVisitor;

impl<'de> Visitor<'de> for ProbeVisitor {
    type Value = Probe;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any value")
    }

    fn visit_u64<E>(self, value: u64) -> Result<Probe, E> {
        Ok(Probe::Count(value))
    }

    fn visit_str<E>(self, value: &str) -> Result<Probe, E> {
        Ok(if value == FORMAT {
            Probe::Format
        } else {
            Probe::Other
        })
    }

    fn visit_bool<E>(self, _: bool) -> Result<Probe, E> {
        Ok(Probe::Other)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Probe, E> {
        Ok(Probe::Other)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Probe, E> {
        Ok(Probe::Other)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Probe, A::Error> {
        while items.next_element::<IgnoredAny>()?.is_some() {}
        Ok(Probe::Other)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<Probe, A::Error> {
        while fields.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
        Ok(Probe::Other)
    }
}

impl Header {
    fn check(self) -> Result<(), ArchiveError> {
        match self.format {
            Some(Probe::Format) => {}
            Some(Probe::Count(_) | Probe::Other) | None => {
                return Err(Path::Root
                    .field("format")
                    .invalid("is not that of a GymOs archive"));
            }
        }
        match self.version {
            Some(Probe::Count(version)) if version > u64::from(VERSION) => {
                Err(ArchiveError::TooNew { version })
            }
            Some(Probe::Count(1..)) => Ok(()),
            Some(Probe::Count(0) | Probe::Format | Probe::Other) | None => Err(Path::Root
                .field("version")
                .invalid("is not a version number")),
        }
    }
}

/**
 * Parses one JSON object. Only the position survives from `serde_json`'s
 * error: its message can quote the file.
 */
fn parse<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, ArchiveError> {
    serde_json::from_slice::<Object<T>>(bytes)
        .map(|Object(value)| value)
        .map_err(|error| ArchiveError::Malformed {
            line: error.line(),
            column: error.column(),
        })
}
