/*! Loads, weight units and tracking modes. */

use gymos_domain::{Load, TrackingMode, WeightUnit};
use serde::{Deserialize, Serialize};
use specta::Type;

use super::Invalid;

/** The unit a load was entered in. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum WeightUnitDto {
    /** Kilograms. */
    Kg,
    /** Pounds. */
    Lb,
}

impl From<WeightUnit> for WeightUnitDto {
    fn from(unit: WeightUnit) -> Self {
        match unit {
            WeightUnit::Kilograms => Self::Kg,
            WeightUnit::Pounds => Self::Lb,
        }
    }
}

impl From<WeightUnitDto> for WeightUnit {
    fn from(unit: WeightUnitDto) -> Self {
        match unit {
            WeightUnitDto::Kg => Self::Kilograms,
            WeightUnitDto::Lb => Self::Pounds,
        }
    }
}

/**
 * A load exactly as entered: hundredths of a unit, so 102.5 kg is
 * `{ hundredths: 10250, unit: "kg" }`. No float ever carries a load.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LoadDto {
    /** The entered value in hundredths of `unit`. */
    pub hundredths: u32,
    /** The entered unit. */
    pub unit: WeightUnitDto,
}

impl From<Load> for LoadDto {
    fn from(load: Load) -> Self {
        Self {
            hundredths: load.hundredths(),
            unit: load.unit().into(),
        }
    }
}

impl TryFrom<LoadDto> for Load {
    type Error = Invalid;

    fn try_from(dto: LoadDto) -> Result<Self, Invalid> {
        Self::new(dto.hundredths, dto.unit.into()).map_err(|e| Invalid::new("", e))
    }
}

/** How an exercise's sets are measured. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum TrackingModeDto {
    /** Load × reps. */
    WeightReps,
    /** Reps at body weight. */
    BodyweightReps,
    /** Body weight plus added load. */
    WeightedBodyweight,
    /** Body weight minus assistance. */
    AssistedBodyweight,
    /** A timed hold, optionally loaded. */
    Duration,
    /** A distance under load, optionally timed. */
    DistanceLoad,
    /** Reps with no load. */
    RepsOnly,
    /** Reps within a time window. */
    TimeReps,
}

impl From<TrackingMode> for TrackingModeDto {
    fn from(mode: TrackingMode) -> Self {
        match mode {
            TrackingMode::WeightReps => Self::WeightReps,
            TrackingMode::BodyweightReps => Self::BodyweightReps,
            TrackingMode::WeightedBodyweight => Self::WeightedBodyweight,
            TrackingMode::AssistedBodyweight => Self::AssistedBodyweight,
            TrackingMode::Duration => Self::Duration,
            TrackingMode::DistanceLoad => Self::DistanceLoad,
            TrackingMode::RepsOnly => Self::RepsOnly,
            TrackingMode::TimeReps => Self::TimeReps,
        }
    }
}

impl From<TrackingModeDto> for TrackingMode {
    fn from(mode: TrackingModeDto) -> Self {
        match mode {
            TrackingModeDto::WeightReps => Self::WeightReps,
            TrackingModeDto::BodyweightReps => Self::BodyweightReps,
            TrackingModeDto::WeightedBodyweight => Self::WeightedBodyweight,
            TrackingModeDto::AssistedBodyweight => Self::AssistedBodyweight,
            TrackingModeDto::Duration => Self::Duration,
            TrackingModeDto::DistanceLoad => Self::DistanceLoad,
            TrackingModeDto::RepsOnly => Self::RepsOnly,
            TrackingModeDto::TimeReps => Self::TimeReps,
        }
    }
}
