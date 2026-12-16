/*!
 * Records: every best you have set, and the medals for setting them
 * (product §3.5, PROMPT-8).
 *
 * One [`Record`] type covers every PR, so a single page can show a bench
 * 5RM, a 5 km time and a best VO2 max side by side.
 *
 * - The **subject** is open: every exercise, every activity kind and every
 *   measurement series (including custom metrics) can hold records.
 * - The **kind** is a closed enum: each kind is a rule with its own detector
 *   and its own explanation, and the compiler checks every rule handles it.
 *
 * Records are **derived data**, computed on read from the whole history
 * (PROMPT-8 R-2) and never stored, synced or exported:
 *
 * - [`lift_categories`], [`run_categories`] and [`overall_categories`] turn
 *   the history into ranked [`Category`] lists, one effort per session,
 *   run or period ([`lifts`](self), §5.2).
 * - [`rank`] places each effort and awards its [`Medal`] (§5.1).
 * - [`honours`] reduces one session's or run's placings to medals and
 *   mentions (§5.3).
 *
 * The rules are versioned by [`RECORDS_VERSION`](crate::RECORDS_VERSION),
 * apart from the verdicts' `ALGORITHM_VERSION`: a new record rule changes no
 * verdict.
 */

mod calendar;
mod category;
mod honours;
mod lifts;
mod overall;
mod rank;
mod runs;

pub use calendar::{CalendarDay, CalendarMonth};
pub use category::{Attempt, AttemptSource, Award, Category, Period};
pub use honours::{Honour, honours};
pub use lifts::{LiftSession, LiftSet, REP_MAX_LIMIT, lift_categories};
pub use overall::overall_categories;
pub use rank::{Medal, Placing, Ranking, rank};
pub use runs::run_categories;

use core::cmp::Ordering;

use thiserror::Error;

use crate::activity::ActivityKind;
use crate::health::{HeartRate, Vo2Max};
use crate::ids::{ActivityId, ExerciseId, MeasurementId, SessionId, SetId};
use crate::measurement::MeasurementKind;
use crate::metric::{Better, CustomValue};
use crate::progression::compare::compare_exact_or_tolerant;
use crate::progression::{E1rm, Volume};
use crate::time::Timestamp;
use crate::units::{Distance, DurationSecs, ElapsedTime, Load, Mass, Reps, WeightUnit};

/**
 * A record's value: one variant per kind of number a record can hold.
 *
 * `PartialEq` compares the variant's inputs, not its worth: 95 kg × 10 and
 * 100 kg × 8 are two different `E1rm` values with the same e1RM. Rank with
 * [`Quantity::compare`] or [`Quantity::outranks`], never with `==`.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Quantity {
    /** A mass with no entry unit, such as a measurement. */
    Mass(Mass),
    /**
     * A load as it was entered, so a comparison knows its unit: rep maxes
     * and the heaviest load.
     */
    Load(Load),
    /** An e1RM, with the set it was estimated from. */
    E1rm(E1rm),
    /**
     * A volume (Σ load × reps), with the one unit every load behind it was
     * entered in, or `None` when they were mixed.
     */
    Volume(Volume, Option<WeightUnit>),
    /** A rep count. */
    Reps(Reps),
    /** A set duration (a hold). */
    Duration(DurationSecs),
    /** An activity time. */
    Elapsed(ElapsedTime),
    /** A distance. */
    Distance(Distance),
    /** A plain count: sessions in a month, weeks in a streak. */
    Count(u32),
    /** A VO2 max. */
    Vo2Max(Vo2Max),
    /** A heart rate. */
    HeartRate(HeartRate),
    /** A custom-metric value. */
    Custom(CustomValue),
}

impl Quantity {
    /**
     * Compares two values of the same variant. Returns `None` when the
     * variants differ, because a mass and a distance can't be ranked.
     */
    pub fn compare(&self, other: &Self) -> Option<Ordering> {
        match (self, other) {
            (Self::Mass(a), Self::Mass(b)) => Some(a.cmp(b)),
            (Self::Load(a), Self::Load(b)) => Some(a.mass().cmp(&b.mass())),
            (Self::E1rm(a), Self::E1rm(b)) => Some(a.cmp_exact(*b)),
            (Self::Volume(a, _), Self::Volume(b, _)) => Some(a.cmp(b)),
            (Self::Reps(a), Self::Reps(b)) => Some(a.cmp(b)),
            (Self::Duration(a), Self::Duration(b)) => Some(a.cmp(b)),
            (Self::Elapsed(a), Self::Elapsed(b)) => Some(a.cmp(b)),
            (Self::Distance(a), Self::Distance(b)) => Some(a.cmp(b)),
            (Self::Count(a), Self::Count(b)) => Some(a.cmp(b)),
            (Self::Vo2Max(a), Self::Vo2Max(b)) => Some(a.cmp(b)),
            (Self::HeartRate(a), Self::HeartRate(b)) => Some(a.cmp(b)),
            (Self::Custom(a), Self::Custom(b)) => Some(a.cmp(b)),
            _ => None,
        }
    }

    /**
     * Whether `self` beats `other` in the `better` direction. A tie is not
     * an improvement. `None` when the two can't be compared.
     */
    pub fn beats(&self, other: &Self, better: Better) -> Option<bool> {
        self.compare(other).map(|ordering| match better {
            Better::Higher => ordering == Ordering::Greater,
            Better::Lower => ordering == Ordering::Less,
        })
    }

    /**
     * Whether `self` beats `other` under the record rule (PROMPT-8 §5.1
     * rule 5): exact when both were entered in one unit, and within 0.5%
     * counts as a tie across units, as in `progression/compare.rs`. Values
     * with no entry unit compare exactly. `None` when the two can't be
     * compared.
     *
     * This is not transitive across units (A ties B, B ties C, A beats C),
     * so never sort with it.
     */
    pub fn outranks(&self, other: &Self, better: Better) -> Option<bool> {
        let ordering = match (self, other) {
            (Self::Load(a), Self::Load(b)) => compare_exact_or_tolerant(
                i128::from(a.mass().nanograms()),
                i128::from(b.mass().nanograms()),
                a.unit() == b.unit(),
            ),
            (Self::E1rm(a), Self::E1rm(b)) => compare_exact_or_tolerant(
                a.scaled(),
                b.scaled(),
                a.load().unit() == b.load().unit(),
            ),
            (Self::Volume(a, a_unit), Self::Volume(b, b_unit)) => compare_exact_or_tolerant(
                a.nanogram_reps(),
                b.nanogram_reps(),
                a_unit.is_some() && a_unit == b_unit,
            ),
            _ => self.compare(other)?,
        };
        Some(match better {
            Better::Higher => ordering == Ordering::Greater,
            Better::Lower => ordering == Ordering::Less,
        })
    }

    /**
     * Whether [`Quantity::outranks`] is a total order over values like this
     * one: true unless the value carries an entry unit, whose cross-unit
     * tolerance isn't transitive. Ranking uses it to binary-search.
     */
    pub(crate) const fn ranks_exactly(&self) -> bool {
        !matches!(self, Self::Load(_) | Self::E1rm(_) | Self::Volume(..))
    }

    /**
     * The exact integer a value with an entry unit is compared by, with its
     * kind (0 load, 1 e1RM, 2 volume). [`Quantity::outranks`] never says one
     * value beats another unless both are the same kind and its key is
     * strictly greater; ranking uses that to skip what can't be beaten.
     */
    pub(crate) fn exact_key(&self) -> Option<(u8, i128)> {
        match self {
            Self::Load(load) => Some((0, i128::from(load.mass().nanograms()))),
            Self::E1rm(e1rm) => Some((1, e1rm.scaled())),
            Self::Volume(volume, _) => Some((2, volume.nanogram_reps())),
            Self::Mass(_)
            | Self::Reps(_)
            | Self::Duration(_)
            | Self::Elapsed(_)
            | Self::Distance(_)
            | Self::Count(_)
            | Self::Vo2Max(_)
            | Self::HeartRate(_)
            | Self::Custom(_) => None,
        }
    }

    /** The one entry unit behind the value, if it has one. */
    pub(crate) const fn entry_unit(&self) -> Option<WeightUnit> {
        match self {
            Self::Load(load) => Some(load.unit()),
            Self::E1rm(e1rm) => Some(e1rm.load().unit()),
            Self::Volume(_, unit) => *unit,
            Self::Mass(_)
            | Self::Reps(_)
            | Self::Duration(_)
            | Self::Elapsed(_)
            | Self::Distance(_)
            | Self::Count(_)
            | Self::Vo2Max(_)
            | Self::HeartRate(_)
            | Self::Custom(_) => None,
        }
    }
}

/** What a record is about. Open-ended: any exercise, kind or series. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Subject {
    /** A specific exercise, such as bench press. */
    Exercise(ExerciseId),
    /** A kind of activity, such as running. */
    Activity(ActivityKind),
    /** A measurement series, built-in or custom. */
    Measurement(MeasurementKind),
    /** Training as a whole: streaks, busiest month. */
    Overall,
}

/**
 * A standard running distance for "fastest time" records: the 14 that
 * Strava tracks for running (PROMPT-8 R-5).
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StandardDistance {
    /** 400 m. */
    FourHundredMetres,
    /** Half a mile (804.672 m). */
    HalfMile,
    /** 1 km. */
    OneK,
    /** One mile (1609.344 m). */
    Mile,
    /** Two miles (3218.688 m). */
    TwoMiles,
    /** 5 km. */
    FiveK,
    /** 10 km. */
    TenK,
    /** 15 km. */
    FifteenK,
    /** Ten miles (16 093.44 m). */
    TenMiles,
    /** 20 km. */
    TwentyK,
    /** Half marathon (21.0975 km). */
    HalfMarathon,
    /** 30 km. */
    ThirtyK,
    /** Marathon (42.195 km). */
    Marathon,
    /** 50 km. */
    FiftyK,
}

impl StandardDistance {
    /** Every distance, shortest first. */
    pub const ALL: [Self; 14] = [
        Self::FourHundredMetres,
        Self::HalfMile,
        Self::OneK,
        Self::Mile,
        Self::TwoMiles,
        Self::FiveK,
        Self::TenK,
        Self::FifteenK,
        Self::TenMiles,
        Self::TwentyK,
        Self::HalfMarathon,
        Self::ThirtyK,
        Self::Marathon,
        Self::FiftyK,
    ];

    /** The distance in millimetres. */
    pub const fn millimetres(self) -> u32 {
        match self {
            Self::FourHundredMetres => 400_000,
            Self::HalfMile => 804_672,
            Self::OneK => 1_000_000,
            Self::Mile => 1_609_344,
            Self::TwoMiles => 3_218_688,
            Self::FiveK => 5_000_000,
            Self::TenK => 10_000_000,
            Self::FifteenK => 15_000_000,
            Self::TenMiles => 16_093_440,
            Self::TwentyK => 20_000_000,
            Self::HalfMarathon => 21_097_500,
            Self::ThirtyK => 30_000_000,
            Self::Marathon => 42_195_000,
            Self::FiftyK => 50_000_000,
        }
    }

    /**
     * Whether a run of `distance` counts for this distance (R-5): from 0.5%
     * under to 5% over it, both ends included, checked in integers. 3.1 mi
     * (4.989 km) counts as a 5K; 4.95 km and 5.30 km don't. The 20K and
     * the half marathon overlap by 8 m, and a run there counts for both.
     */
    pub const fn counts(self, distance: Distance) -> bool {
        let run = distance.millimetres() as u64;
        let standard = self.millimetres() as u64;
        run * 1000 >= standard * 995 && run * 100 <= standard * 105
    }
}

/**
 * Which record this is. Closed: each kind is a rule with a detector.
 * Grouped as in the product spec §3.5. Ordered so records can be keyed by
 * `(Subject, RecordKind)` in a `BTreeMap`.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecordKind {
    /* Strength */
    /** Heaviest load lifted for at least this many reps (1RM–20RM). */
    RepMax(Reps),
    /** Highest estimated 1RM (Epley, DD-13). */
    EstimatedOneRepMax,
    /**
     * Most reps in one set at exactly this mass, regardless of the unit it
     * was entered in.
     */
    MaxRepsAtLoad(Mass),
    /** Highest load × reps in one set. */
    BestSetVolume,
    /** Highest Σ load × reps for the exercise in one session. */
    BestSessionVolume,
    /** Heaviest load ever lifted, any reps. */
    HeaviestLoad,
    /** Most reps in one set (bodyweight). */
    MaxRepsInSet,
    /** Most total reps in one session (bodyweight). */
    MaxRepsInSession,
    /** Least assistance needed for at least this many reps. */
    LeastAssistance(Reps),
    /** Longest timed hold. */
    LongestHold,

    /* Endurance and carries */
    /**
     * Fastest elapsed time over a standard distance, on the road
     * (whole-activity level only, R-5). A run with no environment counts
     * as road.
     */
    FastestDistance(StandardDistance),
    /**
     * The same on a treadmill, whose distance is the machine's estimate, so
     * it never takes a road record (R-6).
     */
    FastestOnTreadmill(StandardDistance),
    /** Longest distance in one activity or carry. */
    LongestDistance,
    /** Longest single activity. */
    LongestDuration,
    /** Most distance in one calendar week. */
    BiggestWeek,
    /** Most distance in one calendar month. */
    BiggestMonth,

    /* Measurements */
    /** Best value of a measurement series, in its own better direction. */
    BestValue,

    /* Overall */
    /** Longest run of consecutive training weeks. */
    LongestStreakWeeks,
    /** Most sessions in one calendar month. */
    MostSessionsInMonth,
}

impl RecordKind {
    /**
     * The direction that beats this kind of record, when the kind alone
     * decides it. `None` for [`RecordKind::BestValue`], whose direction
     * comes from the measurement series or custom metric.
     */
    pub const fn fixed_better(self) -> Option<Better> {
        match self {
            Self::FastestDistance(_) | Self::FastestOnTreadmill(_) | Self::LeastAssistance(_) => {
                Some(Better::Lower)
            }
            Self::BestValue => None,
            Self::RepMax(_)
            | Self::EstimatedOneRepMax
            | Self::MaxRepsAtLoad(_)
            | Self::BestSetVolume
            | Self::BestSessionVolume
            | Self::HeaviestLoad
            | Self::MaxRepsInSet
            | Self::MaxRepsInSession
            | Self::LongestHold
            | Self::LongestDistance
            | Self::LongestDuration
            | Self::BiggestWeek
            | Self::BiggestMonth
            | Self::LongestStreakWeeks
            | Self::MostSessionsInMonth => Some(Better::Higher),
        }
    }
}

/** Why a record was rejected. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RecordError {
    /** The `better` direction contradicts the record kind's fixed direction. */
    #[error("record kind {kind:?} is beaten by {expected:?} values, not {found:?}")]
    DirectionMismatch {
        /** The record kind. */
        kind: RecordKind,
        /** The direction the kind requires. */
        expected: Better,
        /** The direction that was given. */
        found: Better,
    },
    /** The previous value is a different kind of quantity than the record. */
    #[error("the previous value cannot be compared with the record value")]
    Incomparable,
}

/** What earned a record, so the UI can link back to it. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecordSource {
    /** A single set. */
    Set(SetId),
    /** A whole session. */
    Session(SessionId),
    /** An activity. */
    Activity(ActivityId),
    /** A measurement. */
    Measurement(MeasurementId),
    /** A span of training, such as a streak, ending at `achieved_at`. */
    Span,
}

/**
 * One record on the stats and medals page.
 *
 * Records are produced only by the record rules, never typed in, and any
 * edit to history recomputes them. Fields are private so [`Record::new`] can
 * check that the direction fits the kind and that the previous value is
 * comparable.
 */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    subject: Subject,
    kind: RecordKind,
    value: Quantity,
    better: Better,
    achieved_at: Timestamp,
    source: RecordSource,
    previous: Option<Quantity>,
    algorithm_version: u32,
}

impl Record {
    /**
     * Builds a record.
     *
     * # Errors
     *
     * - [`RecordError::DirectionMismatch`] if `kind` has a fixed direction
     *   and `better` differs from it.
     * - [`RecordError::Incomparable`] if `previous` is a different kind of
     *   quantity than `value`.
     */
    #[expect(
        clippy::too_many_arguments,
        reason = "a record has eight independent facts; a builder would add nothing the checks need"
    )]
    pub fn new(
        subject: Subject,
        kind: RecordKind,
        value: Quantity,
        better: Better,
        achieved_at: Timestamp,
        source: RecordSource,
        previous: Option<Quantity>,
        algorithm_version: u32,
    ) -> Result<Self, RecordError> {
        if let Some(expected) = kind.fixed_better()
            && expected != better
        {
            return Err(RecordError::DirectionMismatch {
                kind,
                expected,
                found: better,
            });
        }
        if let Some(previous) = &previous
            && value.compare(previous).is_none()
        {
            return Err(RecordError::Incomparable);
        }
        Ok(Self {
            subject,
            kind,
            value,
            better,
            achieved_at,
            source,
            previous,
            algorithm_version,
        })
    }

    /** What the record is about. */
    pub const fn subject(&self) -> Subject {
        self.subject
    }

    /** Which record it is. */
    pub const fn kind(&self) -> RecordKind {
        self.kind
    }

    /** The record value. */
    pub const fn value(&self) -> Quantity {
        self.value
    }

    /** Which direction counts as beating it. */
    pub const fn better(&self) -> Better {
        self.better
    }

    /** When it was set. */
    pub const fn achieved_at(&self) -> Timestamp {
        self.achieved_at
    }

    /** What earned it. */
    pub const fn source(&self) -> RecordSource {
        self.source
    }

    /** The record it replaced, if any, for "117.5 → 120 kg". */
    pub const fn previous(&self) -> Option<Quantity> {
        self.previous
    }

    /** The rule version that computed it. */
    pub const fn algorithm_version(&self) -> u32 {
        self.algorithm_version
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use uuid::Uuid;

    use super::*;
    use crate::time::UtcOffset;
    use crate::units::{Load, WeightUnit};

    fn secs(seconds: u32) -> Quantity {
        Quantity::Elapsed(ElapsedTime::new(seconds).unwrap())
    }

    #[test]
    fn faster_beats_slower_when_lower_is_better() {
        assert_eq!(secs(1_350).beats(&secs(1_400), Better::Lower), Some(true));
        assert_eq!(secs(1_400).beats(&secs(1_350), Better::Lower), Some(false));
    }

    #[test]
    fn heavier_beats_lighter_when_higher_is_better() {
        let reps = |n| Quantity::Reps(Reps::new(n).unwrap());
        assert_eq!(reps(9).beats(&reps(8), Better::Higher), Some(true));
    }

    #[test]
    fn a_tie_is_not_a_record() {
        assert_eq!(secs(1_350).beats(&secs(1_350), Better::Lower), Some(false));
    }

    fn load(hundredths: u32, unit: WeightUnit) -> Quantity {
        Quantity::Load(Load::new(hundredths, unit).unwrap())
    }

    fn e1rm(hundredths: u32, reps: u16) -> Quantity {
        let load = Load::new(hundredths, WeightUnit::Kilograms).unwrap();
        Quantity::E1rm(E1rm::of_set(load, Reps::new(reps).unwrap(), None).unwrap())
    }

    #[test]
    fn loads_outrank_exactly_in_one_unit() {
        let kg = |h| load(h, WeightUnit::Kilograms);
        assert_eq!(kg(10_025).outranks(&kg(10_000), Better::Higher), Some(true));
        assert_eq!(
            kg(10_000).outranks(&kg(10_000), Better::Higher),
            Some(false)
        );
    }

    #[test]
    fn loads_tie_within_half_a_percent_across_units() {
        let hundred = load(10_000, WeightUnit::Kilograms);
        /* 220.5 lb is 17 g more than 100 kg: a tie, not a PR. */
        let close = load(22_050, WeightUnit::Pounds);
        assert_eq!(close.outranks(&hundred, Better::Higher), Some(false));
        assert_eq!(close.compare(&hundred), Some(Ordering::Greater));
        /* 222 lb is 100.70 kg: beyond 0.5%. */
        let heavier = load(22_200, WeightUnit::Pounds);
        assert_eq!(heavier.outranks(&hundred, Better::Higher), Some(true));
    }

    #[test]
    fn equal_e1rms_from_different_sets_tie_but_are_not_equal() {
        /* 95 × 10 and 100 × 8 are both 126.67 kg. */
        let a = e1rm(9_500, 10);
        let b = e1rm(10_000, 8);
        assert_ne!(a, b);
        assert_eq!(a.compare(&b), Some(Ordering::Equal));
        assert_eq!(a.outranks(&b, Better::Higher), Some(false));
        assert_eq!(e1rm(10_250, 6).outranks(&a, Better::Higher), Some(false));
    }

    #[test]
    fn volumes_hold_any_size_and_are_tolerant_only_when_mixed() {
        let v = |kg_reps: i128, unit| {
            Quantity::Volume(
                Volume::from_nanogram_reps(kg_reps * 1_000_000_000_000),
                unit,
            )
        };
        let kg = Some(WeightUnit::Kilograms);
        /* 40 t: far over what a Mass can hold. */
        assert_eq!(
            v(40_001, kg).outranks(&v(40_000, kg), Better::Higher),
            Some(true)
        );
        assert_eq!(
            v(40_001, None).outranks(&v(40_000, kg), Better::Higher),
            Some(false)
        );
        assert_eq!(
            v(40_001, None).outranks(&v(40_000, None), Better::Higher),
            Some(false)
        );
    }

    #[test]
    fn different_quantities_cannot_be_compared() {
        assert_eq!(secs(1).outranks(&Quantity::Count(1), Better::Higher), None);
        assert_eq!(secs(1).compare(&Quantity::Count(1)), None);
    }

    #[test]
    fn standard_distances_are_exact() {
        assert_eq!(StandardDistance::Mile.millimetres(), 1_609_344);
        assert_eq!(StandardDistance::Marathon.millimetres(), 42_195_000);
        assert_eq!(StandardDistance::ALL.len(), 14);
        assert!(
            StandardDistance::ALL
                .windows(2)
                .all(|pair| pair[0].millimetres() < pair[1].millimetres())
        );
    }

    #[test]
    fn a_distance_counts_from_half_a_percent_under_to_five_over() {
        let mm = |mm| Distance::from_millimetres(mm).unwrap();
        let five_k = StandardDistance::FiveK;
        assert!(five_k.counts(mm(4_975_000)));
        assert!(!five_k.counts(mm(4_974_999)));
        assert!(five_k.counts(mm(5_250_000)));
        assert!(!five_k.counts(mm(5_250_001)));
        /* 3.1 mi, as typed in hundredths of a mile. */
        assert!(five_k.counts(mm(4_988_966)));
        /* 20.992 km to 21.000 km is both a 20K and a half marathon. */
        assert!(StandardDistance::TwentyK.counts(mm(20_995_000)));
        assert!(StandardDistance::HalfMarathon.counts(mm(20_995_000)));
        assert!(!StandardDistance::HalfMarathon.counts(mm(20_992_000)));
    }

    #[test]
    fn records_can_key_a_btree_map() {
        let mut map = BTreeMap::new();
        let bench = Subject::Exercise(ExerciseId::from_uuid(Uuid::from_u128(1)));
        let load = Load::new(10_000, WeightUnit::Kilograms).unwrap();
        map.insert((bench, RecordKind::RepMax(Reps::new(5).unwrap())), 1_u8);
        map.insert((bench, RecordKind::MaxRepsAtLoad(load.mass())), 2);
        map.insert(
            (
                Subject::Activity(ActivityKind::Run),
                RecordKind::FastestDistance(StandardDistance::FiveK),
            ),
            3,
        );
        map.insert((bench, RecordKind::RepMax(Reps::new(5).unwrap())), 4);
        assert_eq!(map.len(), 3);
        assert_eq!(
            map.get(&(bench, RecordKind::RepMax(Reps::new(5).unwrap()))),
            Some(&4)
        );
    }

    #[test]
    fn max_reps_at_load_is_keyed_by_mass_not_entry() {
        let kg = Load::new(10_000, WeightUnit::Kilograms).unwrap();
        let same_kg = Load::new(10_000, WeightUnit::Kilograms).unwrap();
        let lb = Load::new(22_046, WeightUnit::Pounds).unwrap();
        assert_eq!(
            RecordKind::MaxRepsAtLoad(kg.mass()),
            RecordKind::MaxRepsAtLoad(same_kg.mass())
        );
        /* 220.46 lb is not exactly 100 kg, so it is a different load. */
        assert_ne!(
            RecordKind::MaxRepsAtLoad(kg.mass()),
            RecordKind::MaxRepsAtLoad(lb.mass())
        );
    }

    fn five_k(
        value: Quantity,
        better: Better,
        previous: Option<Quantity>,
    ) -> Result<Record, RecordError> {
        Record::new(
            Subject::Activity(ActivityKind::Run),
            RecordKind::FastestDistance(StandardDistance::FiveK),
            value,
            better,
            Timestamp::new(1_000, UtcOffset::UTC),
            RecordSource::Activity(ActivityId::from_uuid(Uuid::from_u128(7))),
            previous,
            crate::ALGORITHM_VERSION,
        )
    }

    #[test]
    fn rejects_a_direction_that_contradicts_the_kind() {
        assert_eq!(
            five_k(secs(1_350), Better::Higher, None),
            Err(RecordError::DirectionMismatch {
                kind: RecordKind::FastestDistance(StandardDistance::FiveK),
                expected: Better::Lower,
                found: Better::Higher,
            })
        );
    }

    #[test]
    fn rejects_an_incomparable_previous_value() {
        assert_eq!(
            five_k(secs(1_350), Better::Lower, Some(Quantity::Count(3))),
            Err(RecordError::Incomparable)
        );
    }

    #[test]
    fn a_valid_record_round_trips_through_getters() {
        let record = five_k(secs(1_350), Better::Lower, Some(secs(1_400))).unwrap();
        assert_eq!(record.subject(), Subject::Activity(ActivityKind::Run));
        assert_eq!(
            record.kind(),
            RecordKind::FastestDistance(StandardDistance::FiveK)
        );
        assert_eq!(record.value(), secs(1_350));
        assert_eq!(record.better(), Better::Lower);
        assert_eq!(record.achieved_at(), Timestamp::new(1_000, UtcOffset::UTC));
        assert_eq!(
            record.source(),
            RecordSource::Activity(ActivityId::from_uuid(Uuid::from_u128(7)))
        );
        assert_eq!(record.previous(), Some(secs(1_400)));
        assert_eq!(record.algorithm_version(), crate::ALGORITHM_VERSION);
    }

    #[test]
    fn best_value_direction_is_left_to_the_series() {
        assert_eq!(RecordKind::BestValue.fixed_better(), None);
        assert_eq!(
            RecordKind::HeaviestLoad.fixed_better(),
            Some(Better::Higher)
        );
        assert_eq!(
            RecordKind::LeastAssistance(Reps::new(5).unwrap()).fixed_better(),
            Some(Better::Lower)
        );
    }
}
