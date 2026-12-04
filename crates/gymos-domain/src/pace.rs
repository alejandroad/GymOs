/*!
 * Entering and showing distances, and the pace of an activity.
 *
 * A [`Distance`] is stored in whole millimetres, whatever unit it was typed
 * in. One hundredth of a kilometre or a mile is thousands of millimetres,
 * so a typed value always reads back unchanged in its own unit.
 */

use crate::activity::Activity;
use crate::profile::DistanceUnit;
use crate::units::{Distance, ElapsedTime, UnitError};

impl DistanceUnit {
    /** Millimetres in one unit, exactly (the international mile). */
    pub const fn millimetres(self) -> u32 {
        match self {
            Self::Kilometres => 1_000_000,
            Self::Miles => 1_609_344,
        }
    }
}

/** `numerator / denominator`, rounded half up. The denominator is never zero here. */
const fn rounded(numerator: u64, denominator: u64) -> u64 {
    (numerator + denominator / 2) / denominator
}

impl Distance {
    /**
     * A distance typed as hundredths of a unit: `from_hundredths(310, Miles)`
     * is 3.10 miles, to the nearest millimetre.
     *
     * # Errors
     *
     * [`UnitError::DistanceOutOfRange`] outside 1 mm to 1000 km.
     */
    pub fn from_hundredths(hundredths: u32, unit: DistanceUnit) -> Result<Self, UnitError> {
        let mm = rounded(u64::from(hundredths) * u64::from(unit.millimetres()), 100);
        Self::from_millimetres(u32::try_from(mm).unwrap_or(u32::MAX))
    }

    /** This distance in `unit`, to the nearest hundredth. */
    pub const fn hundredths(self, unit: DistanceUnit) -> u64 {
        rounded(self.millimetres() as u64 * 100, unit.millimetres() as u64)
    }
}

/** Time per unit of distance, such as 5:00 per kilometre. Lower is faster. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pace(u64);

impl Pace {
    /** The pace that covers `distance` in `time`, to the nearest second per `unit`. */
    pub const fn new(distance: Distance, time: ElapsedTime, unit: DistanceUnit) -> Self {
        Self(rounded(
            time.seconds() as u64 * unit.millimetres() as u64,
            distance.millimetres() as u64,
        ))
    }

    /** Whole seconds per unit. */
    pub const fn seconds(self) -> u64 {
        self.0
    }
}

impl Activity {
    /**
     * The average pace, or `None` without a distance. It uses the moving
     * time if one was recorded, so waiting at a traffic light doesn't count,
     * and the elapsed time otherwise.
     */
    pub fn pace(&self, unit: DistanceUnit) -> Option<Pace> {
        let details = self.details();
        let time = details.moving.unwrap_or_else(|| self.elapsed());
        details.distance.map(|d| Pace::new(d, time, unit))
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::DistanceUnit::{Kilometres, Miles};
    use super::*;
    use crate::activity::{ActivityDetails, ActivityKind};
    use crate::ids::ActivityId;
    use crate::provenance::Source;
    use crate::time::{Timestamp, UtcOffset};

    fn secs(s: u32) -> ElapsedTime {
        ElapsedTime::new(s).unwrap()
    }

    fn run(distance: Option<Distance>, moving: Option<ElapsedTime>) -> Activity {
        let details = ActivityDetails {
            moving,
            distance,
            ..ActivityDetails::default()
        };
        Activity::new(
            ActivityId::from_uuid(Uuid::from_u128(1)),
            ActivityKind::Run,
            Timestamp::new(0, UtcOffset::UTC),
            secs(1_800),
            details,
            Source::Manual,
        )
        .unwrap()
    }

    #[test]
    fn a_typed_distance_is_stored_to_the_millimetre() {
        let mm = |h, unit| Distance::from_hundredths(h, unit).unwrap().millimetres();
        assert_eq!(mm(500, Kilometres), 5_000_000);
        assert_eq!(mm(100, Miles), 1_609_344);
        assert_eq!(mm(310, Miles), 4_988_966); // 4 988 966.4
    }

    #[test]
    fn every_typed_distance_reads_back_unchanged_in_its_unit() {
        for unit in [Kilometres, Miles] {
            for typed in 1..=62_137 {
                let distance = Distance::from_hundredths(typed, unit).unwrap();
                assert_eq!(distance.hundredths(unit), u64::from(typed));
            }
        }
    }

    #[test]
    fn rejects_distances_out_of_range() {
        for (hundredths, unit) in [
            (0, Kilometres),
            (100_001, Kilometres),
            (62_138, Miles),
            (u32::MAX, Miles),
        ] {
            assert!(
                Distance::from_hundredths(hundredths, unit).is_err(),
                "{hundredths} {unit:?}"
            );
        }
    }

    #[test]
    fn five_kilometres_in_twenty_five_minutes() {
        let distance = Distance::from_hundredths(500, Kilometres).unwrap();
        assert_eq!(Pace::new(distance, secs(1_500), Kilometres).seconds(), 300);
        /* 1500 × 1.609344 / 5 = 482.8 s, or 8:03 per mile. */
        assert_eq!(Pace::new(distance, secs(1_500), Miles).seconds(), 483);
    }

    #[test]
    fn pace_uses_the_moving_time_when_there_is_one() {
        let distance = Distance::from_hundredths(500, Kilometres).ok();
        let pace = |run: Activity| run.pace(Kilometres).map(Pace::seconds);
        assert_eq!(pace(run(distance, None)), Some(360));
        assert_eq!(pace(run(distance, Some(secs(1_500)))), Some(300));
        assert_eq!(pace(run(None, None)), None);
    }

    #[test]
    fn the_slowest_possible_pace_does_not_overflow() {
        let distance = Distance::from_millimetres(Distance::MIN_MM).unwrap();
        let pace = Pace::new(distance, secs(ElapsedTime::MAX), Miles);
        assert_eq!(pace.seconds(), 604_800 * 1_609_344);
    }
}
