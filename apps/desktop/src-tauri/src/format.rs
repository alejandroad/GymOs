/*!
 * Display formatting for values the UI only shows (T-7): the one place
 * numbers become text.
 *
 * Entered values (loads, RPE) are formatted exactly from their integers.
 * Derived values are formatted to two decimals: volume exactly from its
 * integer nanogram-reps, and e1RM from the domain's display-only kilograms
 * (`E1rm::kilograms`), since its exact form is private to the domain.
 * Comparisons never use these strings; the domain compared the exact
 * values already (D10).
 */

use gymos_domain::WeightUnit;
use gymos_domain::progression::{E1rm, Volume};

/** Nanograms in 0.01 kg. */
const NANOGRAMS_PER_HUNDREDTH_KG: i128 = 10_000_000_000;

/** Kilograms in one pound, exactly (the international pound). */
const KILOGRAMS_PER_POUND: f64 = 0.453_592_37;

/**
 * A count of hundredths as a decimal with trailing zeros dropped:
 * `10000` is `"100"`, `10250` is `"102.5"`, `10225` is `"102.25"`.
 */
pub(crate) fn hundredths(value: u128) -> String {
    let (whole, fraction) = (value / 100, value % 100);
    match fraction {
        0 => whole.to_string(),
        f if f % 10 == 0 => format!("{whole}.{}", f / 10),
        f => format!("{whole}.{f:02}"),
    }
}

/** Seconds as a clock reads them: `"8:03"`, `"1:45:00"`. */
pub(crate) fn duration(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours == 0 {
        format!("{minutes}:{seconds:02}")
    } else {
        format!("{hours}:{minutes:02}:{seconds:02}")
    }
}

/** An e1RM in `unit`, to two decimals: `"126.67"`. */
pub(crate) fn e1rm(e1rm: E1rm, unit: WeightUnit) -> String {
    let kilograms = e1rm.kilograms();
    let value = match unit {
        WeightUnit::Kilograms => kilograms,
        WeightUnit::Pounds => kilograms / KILOGRAMS_PER_POUND,
    };
    format!("{value:.2}")
}

/** Nanograms in 0.01 lb, exactly (the international pound). */
const NANOGRAMS_PER_HUNDREDTH_LB: i128 = 4_535_923_700;

/**
 * A mass (or a mass × reps) in hundredths of `unit`, rounded half up, from
 * its exact nanograms. Never negative: a negative input gives 0.
 */
pub(crate) fn mass_hundredths(nanograms: i128, unit: WeightUnit) -> u128 {
    let per_hundredth = match unit {
        WeightUnit::Kilograms => NANOGRAMS_PER_HUNDREDTH_KG,
        WeightUnit::Pounds => NANOGRAMS_PER_HUNDREDTH_LB,
    };
    let rounded = (nanograms.max(0) + per_hundredth / 2) / per_hundredth;
    u128::try_from(rounded).unwrap_or(0)
}

/**
 * A volume in kg·reps, rounded half up to hundredths, trailing zeros
 * dropped: `"2300"`, `"510.29"`. Exact: no float is involved.
 */
pub(crate) fn volume(volume: Volume) -> String {
    volume_in(volume, WeightUnit::Kilograms)
}

/** A volume in `unit`·reps, exactly as [`volume`] does in kg. */
pub(crate) fn volume_in(volume: Volume, unit: WeightUnit) -> String {
    /* Volume is a sum of non-negative products, so it is never negative. */
    hundredths(mass_hundredths(volume.nanogram_reps(), unit))
}

/** An RPE from half-points: `17` is `"8.5"`, `18` is `"9"`. */
pub(crate) fn rpe(half_points: u8) -> String {
    hundredths(u128::from(half_points) * 50)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masses_convert_exactly_between_units() {
        /* 100 kg is 220.462… lb; 225 lb is 102.058… kg. */
        assert_eq!(
            mass_hundredths(100_000_000_000_000, WeightUnit::Pounds),
            22_046
        );
        assert_eq!(
            mass_hundredths(102_058_283_250_000, WeightUnit::Kilograms),
            10_206
        );
        assert_eq!(mass_hundredths(-5, WeightUnit::Kilograms), 0);
    }

    #[test]
    fn hundredths_drop_trailing_zeros() {
        assert_eq!(hundredths(0), "0");
        assert_eq!(hundredths(10_000), "100");
        assert_eq!(hundredths(10_250), "102.5");
        assert_eq!(hundredths(10_225), "102.25");
        assert_eq!(hundredths(5), "0.05");
        assert_eq!(hundredths(22_046), "220.46");
    }

    #[test]
    fn rpe_reads_as_a_decimal() {
        assert_eq!(rpe(17), "8.5");
        assert_eq!(rpe(18), "9");
        assert_eq!(rpe(20), "10");
        assert_eq!(rpe(2), "1");
    }
}
