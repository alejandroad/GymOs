/*! Quantities: loads, distances and whole numbers. */

use gymos_domain::{Distance, Load};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::codes::{Code, UnitDto};
use crate::ArchiveError;
use crate::decimal::{self, DecimalError};
use crate::path::Path;

pub(super) const OUT_OF_RANGE: &str = "is out of range";
const NOT_DECIMAL: &str = "is not a plain decimal number, or has too many decimals";

/** Loads are held in hundredths of their unit, distances in millimetres. */
const LOAD_PLACES: usize = 2;
const DISTANCE_PLACES: usize = 3;

/** A load as it was typed. At most 1000 kg, whatever the unit. */
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(rename = "Load")]
pub(super) struct LoadDto {
    /** A decimal number with at most 2 decimals. */
    #[schemars(regex(pattern = r"^(0|[1-9][0-9]*)(\.[0-9]{1,2})?$"))]
    value: String,
    /** The unit it was typed in. */
    unit: Code<UnitDto>,
}

impl LoadDto {
    pub(super) fn write(load: Load) -> Self {
        Self {
            value: decimal::write(load.hundredths(), LOAD_PLACES),
            unit: Code::write(load.unit()),
        }
    }

    pub(super) fn read(self, path: Path<'_>) -> Result<Load, ArchiveError> {
        let hundredths = decimal(&self.value, LOAD_PLACES, path.field("value"))?;
        let unit = self.unit.read(path.field("unit"))?;
        Load::new(hundredths, unit).map_err(|_| path.field("value").invalid(OUT_OF_RANGE))
    }
}

/** Metres, with at most 3 decimals. More than 0, at most 1,000,000. */
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
#[schemars(rename = "Distance")]
pub(super) struct DistanceDto(
    #[schemars(regex(pattern = r"^(0|[1-9][0-9]{0,6})(\.[0-9]{1,3})?$"))] String,
);

impl DistanceDto {
    pub(super) fn write(distance: Distance) -> Self {
        Self(decimal::write(distance.millimetres(), DISTANCE_PLACES))
    }

    pub(super) fn read(&self, path: Path<'_>) -> Result<Distance, ArchiveError> {
        let millimetres = decimal(&self.0, DISTANCE_PLACES, path)?;
        Distance::from_millimetres(millimetres).map_err(|_| path.invalid(OUT_OF_RANGE))
    }
}

/** Reads a decimal, naming the field if it isn't one. */
pub(super) fn decimal(text: &str, places: usize, path: Path<'_>) -> Result<u32, ArchiveError> {
    decimal::read(text, places).map_err(|error| {
        path.invalid(match error {
            DecimalError::Form => NOT_DECIMAL,
            DecimalError::TooLarge => OUT_OF_RANGE,
        })
    })
}

/**
 * Reads a whole number with a domain constructor, which takes a narrower
 * integer than the file can hold.
 */
pub(super) fn whole<N: TryFrom<i64>, T, E>(
    value: i64,
    path: Path<'_>,
    build: impl FnOnce(N) -> Result<T, E>,
) -> Result<T, ArchiveError> {
    N::try_from(value)
        .ok()
        .and_then(|narrow| build(narrow).ok())
        .ok_or_else(|| path.invalid(OUT_OF_RANGE))
}
