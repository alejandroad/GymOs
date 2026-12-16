/*!
 * Records and medals (PROMPT-8 §5.4, DD-18).
 *
 * Every number crosses as text, formatted here, with what explains it: a
 * set's load and reps, a run's distance and time, a week's Monday. The UI
 * writes the sentences and computes nothing, not even a difference: "up
 * 3.7 kg" is [`MedalledDto::gain`].
 *
 * **Chart points** need a number, so each value also carries `plot`: an
 * exact integer in hundredths of the display unit (hundredths of a kg or
 * lb, of a km or mile, of a second). The UI divides by 100 in one place
 * (`plotValue` in the UI) and nowhere else.
 */

use gymos_domain::{
    ActivityKind, AttemptSource, Award, CalendarDay, Distance, DistanceUnit, ElapsedTime, Load,
    MeasurementKind, Medal, Period, Quantity, RecordKind, Reps, StandardDistance, Subject,
    WeightUnit,
};
use gymos_engine::{
    Achievement, Feat, MedalCounts, Medalled, RankedRow, RecordPage, RecordSummary, RecordsBoard,
};
use serde::{Deserialize, Serialize};
use specta::Type;

use super::exercise::ExerciseDto;
use super::time::TimestampDto;
use super::units::WeightUnitDto;
use super::verdict::LoadTextDto;
use super::{Invalid, exercise_id};
use crate::format;

/* ---- what a record is about, and which record ------------------------ */

/** A medal: what an attempt was worth on its day. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum MedalDto {
    /** It beat your best: a PR. */
    Gold,
    /** It beat your second best. */
    Silver,
    /** It beat your third best. */
    Bronze,
}

impl From<Medal> for MedalDto {
    fn from(medal: Medal) -> Self {
        match medal {
            Medal::Gold => Self::Gold,
            Medal::Silver => Self::Silver,
            Medal::Bronze => Self::Bronze,
        }
    }
}

/** What beating something in a category earns (R-11). */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AwardDto {
    /** A medal: counted, and shown as a badge. */
    Medal,
    /** A plain-text mention: ranked and kept, never counted. */
    Mention,
    /** A fact on the board, such as the training-week streak. */
    Fact,
}

impl From<Award> for AwardDto {
    fn from(award: Award) -> Self {
        match award {
            Award::Medal => Self::Medal,
            Award::Mention => Self::Mention,
            Award::Fact => Self::Fact,
        }
    }
}

/** A standard running distance (R-5). */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum StandardDistanceDto {
    /** 400 m. */
    FourHundredMetres,
    /** Half a mile. */
    HalfMile,
    /** 1 km. */
    OneK,
    /** One mile. */
    Mile,
    /** Two miles. */
    TwoMiles,
    /** 5 km. */
    FiveK,
    /** 10 km. */
    TenK,
    /** 15 km. */
    FifteenK,
    /** Ten miles. */
    TenMiles,
    /** 20 km. */
    TwentyK,
    /** A half marathon. */
    HalfMarathon,
    /** 30 km. */
    ThirtyK,
    /** A marathon. */
    Marathon,
    /** 50 km. */
    FiftyK,
}

impl From<StandardDistance> for StandardDistanceDto {
    fn from(distance: StandardDistance) -> Self {
        match distance {
            StandardDistance::FourHundredMetres => Self::FourHundredMetres,
            StandardDistance::HalfMile => Self::HalfMile,
            StandardDistance::OneK => Self::OneK,
            StandardDistance::Mile => Self::Mile,
            StandardDistance::TwoMiles => Self::TwoMiles,
            StandardDistance::FiveK => Self::FiveK,
            StandardDistance::TenK => Self::TenK,
            StandardDistance::FifteenK => Self::FifteenK,
            StandardDistance::TenMiles => Self::TenMiles,
            StandardDistance::TwentyK => Self::TwentyK,
            StandardDistance::HalfMarathon => Self::HalfMarathon,
            StandardDistance::ThirtyK => Self::ThirtyK,
            StandardDistance::Marathon => Self::Marathon,
            StandardDistance::FiftyK => Self::FiftyK,
        }
    }
}

impl From<StandardDistanceDto> for StandardDistance {
    fn from(distance: StandardDistanceDto) -> Self {
        match distance {
            StandardDistanceDto::FourHundredMetres => Self::FourHundredMetres,
            StandardDistanceDto::HalfMile => Self::HalfMile,
            StandardDistanceDto::OneK => Self::OneK,
            StandardDistanceDto::Mile => Self::Mile,
            StandardDistanceDto::TwoMiles => Self::TwoMiles,
            StandardDistanceDto::FiveK => Self::FiveK,
            StandardDistanceDto::TenK => Self::TenK,
            StandardDistanceDto::FifteenK => Self::FifteenK,
            StandardDistanceDto::TenMiles => Self::TenMiles,
            StandardDistanceDto::TwentyK => Self::TwentyK,
            StandardDistanceDto::HalfMarathon => Self::HalfMarathon,
            StandardDistanceDto::ThirtyK => Self::ThirtyK,
            StandardDistanceDto::Marathon => Self::Marathon,
            StandardDistanceDto::FiftyK => Self::FiftyK,
        }
    }
}

/**
 * What a record is about. Only exercises, runs and training as a whole
 * have records today; `other` stands for any subject a later version
 * ranks, and is never accepted as input.
 */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", tag = "subject", deny_unknown_fields)]
pub enum SubjectDto {
    /** One exercise. */
    Exercise {
        /** Its ID. */
        exercise: String,
    },
    /** Running. */
    Run,
    /** Training as a whole: session volume, months, the streak. */
    Overall,
    /** A subject this version shows but doesn't rank. */
    Other,
}

impl From<Subject> for SubjectDto {
    fn from(subject: Subject) -> Self {
        match subject {
            Subject::Exercise(id) => Self::Exercise {
                exercise: id.to_string(),
            },
            /* Only runs have records so far; another kind's would be new. */
            Subject::Activity(ActivityKind::Run) => Self::Run,
            Subject::Overall => Self::Overall,
            Subject::Activity(_)
            | Subject::Measurement(
                MeasurementKind::BodyWeight
                | MeasurementKind::Vo2Max
                | MeasurementKind::RestingHeartRate
                | MeasurementKind::Custom(_),
            ) => Self::Other,
        }
    }
}

impl TryFrom<SubjectDto> for Subject {
    type Error = Invalid;

    fn try_from(dto: SubjectDto) -> Result<Self, Invalid> {
        match dto {
            SubjectDto::Exercise { exercise } => {
                Ok(Self::Exercise(exercise_id(&exercise, "exercise")?))
            }
            SubjectDto::Run => Ok(Self::Activity(ActivityKind::Run)),
            SubjectDto::Overall => Ok(Self::Overall),
            SubjectDto::Other => Err(Invalid::new("subject", "this subject has no records")),
        }
    }
}

/** Which record. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", tag = "kind", deny_unknown_fields)]
pub enum RecordKindDto {
    /** The heaviest load: also the 1-rep max. A medal family. */
    HeaviestLoad,
    /** The best estimated 1-rep max. A medal family. */
    E1rm,
    /** The heaviest load for at least `reps` reps, 2 to 20. A mention. */
    RepMax {
        /** The rep count. */
        reps: u32,
    },
    /** The best single-set volume. A mention. */
    BestSetVolume,
    /** The best volume in one session: a mention for an exercise, a medal overall. */
    BestSessionVolume,
    /** The fastest elapsed time at a distance, on the road. */
    Fastest {
        /** The distance. */
        distance: StandardDistanceDto,
    },
    /** The fastest elapsed time at a distance, on a treadmill. */
    FastestOnTreadmill {
        /** The distance. */
        distance: StandardDistanceDto,
    },
    /** The longest run. */
    LongestDistance,
    /** The longest time on one run. */
    LongestDuration,
    /** The most distance in a week, Monday to Sunday. */
    BiggestWeek,
    /** The most distance in a calendar month. */
    BiggestMonth,
    /** The most finished sessions in a calendar month. */
    MostSessionsInMonth,
    /** The most training weeks in a row: a fact, with no medal. */
    LongestStreakWeeks,
    /** A record this version shows but doesn't rank. */
    Other,
}

impl From<RecordKind> for RecordKindDto {
    fn from(kind: RecordKind) -> Self {
        match kind {
            RecordKind::HeaviestLoad => Self::HeaviestLoad,
            RecordKind::EstimatedOneRepMax => Self::E1rm,
            RecordKind::RepMax(reps) => Self::RepMax {
                reps: u32::from(reps.get()),
            },
            RecordKind::BestSetVolume => Self::BestSetVolume,
            RecordKind::BestSessionVolume => Self::BestSessionVolume,
            RecordKind::FastestDistance(distance) => Self::Fastest {
                distance: distance.into(),
            },
            RecordKind::FastestOnTreadmill(distance) => Self::FastestOnTreadmill {
                distance: distance.into(),
            },
            RecordKind::LongestDistance => Self::LongestDistance,
            RecordKind::LongestDuration => Self::LongestDuration,
            RecordKind::BiggestWeek => Self::BiggestWeek,
            RecordKind::BiggestMonth => Self::BiggestMonth,
            RecordKind::MostSessionsInMonth => Self::MostSessionsInMonth,
            RecordKind::LongestStreakWeeks => Self::LongestStreakWeeks,
            RecordKind::MaxRepsAtLoad(_)
            | RecordKind::MaxRepsInSet
            | RecordKind::MaxRepsInSession
            | RecordKind::LeastAssistance(_)
            | RecordKind::LongestHold
            | RecordKind::BestValue => Self::Other,
        }
    }
}

impl TryFrom<RecordKindDto> for RecordKind {
    type Error = Invalid;

    fn try_from(dto: RecordKindDto) -> Result<Self, Invalid> {
        Ok(match dto {
            RecordKindDto::HeaviestLoad => Self::HeaviestLoad,
            RecordKindDto::E1rm => Self::EstimatedOneRepMax,
            RecordKindDto::RepMax { reps } => {
                let reps = u16::try_from(reps)
                    .ok()
                    .filter(|reps| (2..=gymos_domain::REP_MAX_LIMIT).contains(reps))
                    .and_then(|reps| Reps::new(reps).ok())
                    .ok_or_else(|| Invalid::new("reps", "a rep max is kept for 2 to 20 reps"))?;
                Self::RepMax(reps)
            }
            RecordKindDto::BestSetVolume => Self::BestSetVolume,
            RecordKindDto::BestSessionVolume => Self::BestSessionVolume,
            RecordKindDto::Fastest { distance } => Self::FastestDistance(distance.into()),
            RecordKindDto::FastestOnTreadmill { distance } => {
                Self::FastestOnTreadmill(distance.into())
            }
            RecordKindDto::LongestDistance => Self::LongestDistance,
            RecordKindDto::LongestDuration => Self::LongestDuration,
            RecordKindDto::BiggestWeek => Self::BiggestWeek,
            RecordKindDto::BiggestMonth => Self::BiggestMonth,
            RecordKindDto::MostSessionsInMonth => Self::MostSessionsInMonth,
            RecordKindDto::LongestStreakWeeks => Self::LongestStreakWeeks,
            RecordKindDto::Other => {
                return Err(Invalid::new("kind", "this record isn't ranked"));
            }
        })
    }
}

/* ---- values ------------------------------------------------------------ */

/** A mass in both units, as text and as chart points. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MassTextDto {
    /** In kilograms: `"126.67"`. */
    pub kg: String,
    /** In pounds: `"279.26"`. */
    pub lb: String,
    /** The unit to show first: the one it was entered in, if one. */
    pub unit: Option<WeightUnitDto>,
    /** Hundredths of a kilogram, for charts. */
    pub plot_kg: u32,
    /** Hundredths of a pound, for charts. */
    pub plot_lb: u32,
}

impl MassTextDto {
    /** From exact nanograms (or nanogram-reps for a volume). */
    fn exact(nanograms: i128, unit: Option<WeightUnit>) -> Self {
        let kg = format::mass_hundredths(nanograms, WeightUnit::Kilograms);
        let lb = format::mass_hundredths(nanograms, WeightUnit::Pounds);
        Self {
            kg: format::hundredths(kg),
            lb: format::hundredths(lb),
            unit: unit.map(WeightUnitDto::from),
            plot_kg: plot(kg),
            plot_lb: plot(lb),
        }
    }

    /** From kilograms that are display-only already (an e1RM). */
    fn display(kilograms: f64, unit: Option<WeightUnit>) -> Self {
        Self::exact(display_nanograms(kilograms), unit)
    }
}

/**
 * Display-only kilograms to whole nanograms. Only for an e1RM, whose exact
 * form is private to the domain; the result is shown, never compared.
 */
fn display_nanograms(kilograms: f64) -> i128 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "display only: an e1RM is far below i128's range, and a fraction of a nanogram is never shown"
    )]
    let nanograms = (kilograms * 1e12).round() as i128;
    nanograms
}

/** A chart point that fits a JavaScript number exactly. */
fn plot(hundredths: u128) -> u32 {
    u32::try_from(hundredths).unwrap_or(u32::MAX)
}

/** A distance in both units, as text and as chart points. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DistanceAmountDto {
    /** The exact stored value. */
    pub millimetres: u32,
    /** In kilometres, to two decimals: `"5.02"`. */
    pub km: String,
    /** In miles: `"3.12"`. */
    pub mi: String,
    /** Hundredths of a kilometre, for charts. */
    pub plot_km: u32,
    /** Hundredths of a mile, for charts. */
    pub plot_mi: u32,
}

impl From<Distance> for DistanceAmountDto {
    fn from(distance: Distance) -> Self {
        let km = distance.hundredths(DistanceUnit::Kilometres);
        let mi = distance.hundredths(DistanceUnit::Miles);
        Self {
            millimetres: distance.millimetres(),
            km: format::hundredths(u128::from(km)),
            mi: format::hundredths(u128::from(mi)),
            plot_km: plot(u128::from(km)),
            plot_mi: plot(u128::from(mi)),
        }
    }
}

/** A time, as a clock reads it and in seconds. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TimeTextDto {
    /** Whole seconds, also the chart point. */
    pub seconds: u32,
    /** As a clock reads it: `"24:30"`, `"1:45:00"`. */
    pub text: String,
}

impl TimeTextDto {
    fn of(seconds: u32) -> Self {
        Self {
            seconds,
            text: format::duration(u64::from(seconds)),
        }
    }
}

/** A record's value, by what it measures. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum ValueDto {
    /** A load as entered, with both units for comparing across them. */
    Load {
        /** As entered: `{ value: "102.5", unit: "kg" }`. */
        entered: LoadTextDto,
        /** In both units. */
        mass: MassTextDto,
    },
    /** An estimated 1-rep max, or another mass. */
    Mass {
        /** In both units, the entered one first. */
        mass: MassTextDto,
    },
    /** A volume: load × reps, in kg·reps and lb·reps. */
    Volume {
        /** In both units; no unit first when it mixed kg and lb. */
        volume: MassTextDto,
    },
    /** A time. */
    Time {
        /** The time. */
        time: TimeTextDto,
    },
    /** A distance. */
    Distance {
        /** The distance. */
        distance: DistanceAmountDto,
    },
    /** A count: sessions in a month, weeks in a row. */
    Count {
        /** The count. */
        count: u32,
    },
    /** A rep count. */
    Reps {
        /** The reps. */
        reps: u32,
    },
    /** A value this version doesn't rank, as text. */
    Other {
        /** The value. */
        text: String,
    },
}

impl From<Quantity> for ValueDto {
    fn from(value: Quantity) -> Self {
        match value {
            Quantity::Load(load) => Self::load(load),
            Quantity::E1rm(e1rm) => Self::Mass {
                mass: MassTextDto::display(e1rm.kilograms(), Some(e1rm.load().unit())),
            },
            Quantity::Mass(mass) => Self::Mass {
                mass: MassTextDto::exact(i128::from(mass.nanograms()), None),
            },
            Quantity::Volume(volume, unit) => Self::Volume {
                volume: MassTextDto::exact(volume.nanogram_reps(), unit),
            },
            Quantity::Elapsed(time) => Self::Time {
                time: TimeTextDto::of(time.seconds()),
            },
            Quantity::Duration(time) => Self::Time {
                time: TimeTextDto::of(time.get()),
            },
            Quantity::Distance(distance) => Self::Distance {
                distance: distance.into(),
            },
            Quantity::Count(count) => Self::Count { count },
            Quantity::Reps(reps) => Self::Reps {
                reps: u32::from(reps.get()),
            },
            Quantity::Vo2Max(vo2) => Self::Other {
                text: format::hundredths(u128::from(vo2.tenths()) * 10),
            },
            Quantity::HeartRate(rate) => Self::Other {
                text: rate.bpm().to_string(),
            },
            Quantity::Custom(custom) => Self::Other {
                text: custom_text(custom.thousandths()),
            },
        }
    }
}

impl ValueDto {
    fn load(load: Load) -> Self {
        Self::Load {
            entered: load.into(),
            mass: MassTextDto::exact(i128::from(load.mass().nanograms()), Some(load.unit())),
        }
    }

    /**
     * How far `best` is from `before`, always as a positive amount: the UI
     * says "up" or "faster" from the record's kind. `None` when the two
     * aren't the same kind of value.
     */
    fn gain(best: Quantity, before: Quantity) -> Option<Self> {
        Some(match (best, before) {
            (Quantity::Load(a), Quantity::Load(b)) => {
                let unit = (a.unit() == b.unit()).then_some(a.unit());
                Self::Mass {
                    mass: MassTextDto::exact(
                        abs_difference(
                            i128::from(a.mass().nanograms()),
                            i128::from(b.mass().nanograms()),
                        ),
                        unit.or(Some(a.unit())),
                    ),
                }
            }
            (Quantity::E1rm(a), Quantity::E1rm(b)) => Self::Mass {
                mass: MassTextDto::exact(
                    abs_difference(
                        display_nanograms(a.kilograms()),
                        display_nanograms(b.kilograms()),
                    ),
                    Some(a.load().unit()),
                ),
            },
            (Quantity::Volume(a, unit), Quantity::Volume(b, _)) => Self::Volume {
                volume: MassTextDto::exact(
                    abs_difference(a.nanogram_reps(), b.nanogram_reps()),
                    unit,
                ),
            },
            (Quantity::Mass(a), Quantity::Mass(b)) => Self::Mass {
                mass: MassTextDto::exact(
                    abs_difference(i128::from(a.nanograms()), i128::from(b.nanograms())),
                    None,
                ),
            },
            (Quantity::Elapsed(a), Quantity::Elapsed(b)) => Self::Time {
                time: TimeTextDto::of(a.seconds().abs_diff(b.seconds())),
            },
            (Quantity::Duration(a), Quantity::Duration(b)) => Self::Time {
                time: TimeTextDto::of(a.get().abs_diff(b.get())),
            },
            (Quantity::Distance(a), Quantity::Distance(b)) => {
                let millimetres = a.millimetres().abs_diff(b.millimetres());
                Self::Distance {
                    distance: Distance::from_millimetres(millimetres).ok()?.into(),
                }
            }
            (Quantity::Count(a), Quantity::Count(b)) => Self::Count {
                count: a.abs_diff(b),
            },
            (Quantity::Reps(a), Quantity::Reps(b)) => Self::Reps {
                reps: u32::from(a.get().abs_diff(b.get())),
            },
            (
                Quantity::Load(_)
                | Quantity::E1rm(_)
                | Quantity::Volume(..)
                | Quantity::Mass(_)
                | Quantity::Elapsed(_)
                | Quantity::Duration(_)
                | Quantity::Distance(_)
                | Quantity::Count(_)
                | Quantity::Reps(_)
                | Quantity::Vo2Max(_)
                | Quantity::HeartRate(_)
                | Quantity::Custom(_),
                _,
            ) => return None,
        })
    }
}

fn abs_difference(a: i128, b: i128) -> i128 {
    a.abs_diff(b).try_into().unwrap_or(i128::MAX)
}

/** A custom value from thousandths: `1500` is `"1.5"`, `-250` is `"-0.25"`. */
fn custom_text(thousandths: i64) -> String {
    let sign = if thousandths < 0 { "-" } else { "" };
    let magnitude = thousandths.unsigned_abs();
    let (whole, fraction) = (magnitude / 1000, magnitude % 1000);
    let fraction = format!("{fraction:03}");
    let fraction = fraction.trim_end_matches('0');
    if fraction.is_empty() {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{fraction}")
    }
}

/* ---- what did it -------------------------------------------------------- */

/** A calendar date, as the UI formats it: `"2026-12-14"`. */
fn date(day: CalendarDay) -> String {
    let (year, month, day) = day.civil();
    format!("{year:04}-{month:02}-{day:02}")
}

/** A week, a month or a run of weeks. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase", tag = "period")]
pub enum PeriodDto {
    /** Monday to Sunday. */
    Week {
        /** Its Monday: `"2026-12-14"`. */
        monday: String,
    },
    /** A calendar month. */
    Month {
        /** The year. */
        year: i32,
        /** The month, 1 to 12. */
        month: u32,
    },
    /** Training weeks in a row. */
    Weeks {
        /** The Monday of the first week. */
        first: String,
        /** The Sunday of the last week. */
        last: String,
        /** How many weeks. */
        weeks: u32,
    },
}

impl From<Period> for PeriodDto {
    fn from(period: Period) -> Self {
        match period {
            Period::Week(monday) => Self::Week {
                monday: date(monday),
            },
            Period::Month(month) => Self::Month {
                year: i32::try_from(month.year).unwrap_or(i32::MAX),
                month: u32::from(month.month),
            },
            Period::Weeks { first, weeks } => Self::Weeks {
                first: date(first),
                last: date(first.plus(i64::from(weeks) * 7 - 1)),
                weeks,
            },
        }
    }
}

/** A pace in both units, from a run's elapsed time (R-5). */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PaceDto {
    /** Per kilometre: `"4:54"`. */
    pub km: String,
    /** Per mile: `"7:53"`. */
    pub mi: String,
    /** Hundredths of a second per kilometre, for charts. */
    pub plot_km: u32,
    /** Hundredths of a second per mile, for charts. */
    pub plot_mi: u32,
}

impl PaceDto {
    /** Elapsed time over the real distance: what the pace curve shows. */
    fn of(distance: Distance, elapsed: ElapsedTime) -> Option<Self> {
        let millimetres = u128::from(distance.millimetres());
        if millimetres == 0 {
            return None;
        }
        let per = |unit: DistanceUnit| {
            let numerator = u128::from(elapsed.seconds()) * u128::from(unit.millimetres());
            let hundredths = (numerator * 100 + millimetres / 2) / millimetres;
            let seconds = (numerator + millimetres / 2) / millimetres;
            (
                format::duration(u64::try_from(seconds).unwrap_or(u64::MAX)),
                plot(hundredths),
            )
        };
        let (km, plot_km) = per(DistanceUnit::Kilometres);
        let (mi, plot_mi) = per(DistanceUnit::Miles);
        Some(Self {
            km,
            mi,
            plot_km,
            plot_mi,
        })
    }
}

/** What did an attempt, so the UI can explain it and open it. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase", tag = "feat")]
pub enum FeatDto {
    /** One set: "100 kg × 8". */
    Set {
        /** The session, to open the workout. */
        session: String,
        /** The set. */
        set: String,
        /** The exercise. */
        exercise: String,
        /** The load as entered. */
        load: LoadTextDto,
        /** The reps done. */
        reps: u32,
    },
    /** A session, or one exercise's sets in it. */
    Session {
        /** The session. */
        session: String,
    },
    /** A run: "5.02 km in 24:30". */
    Run {
        /** The run. */
        run: String,
        /** Its real distance, if recorded. */
        distance: Option<DistanceAmountDto>,
        /** Its elapsed time: what fastest times rank. */
        elapsed: TimeTextDto,
        /** Its moving time, if recorded. */
        moving: Option<TimeTextDto>,
        /** Its pace from the elapsed time, if it has a distance. */
        pace: Option<PaceDto>,
        /** Whether it was on a treadmill. */
        treadmill: bool,
    },
    /** A week, a month or a run of training weeks. */
    Period {
        /** Which; `null` only if what did it is gone (never in practice). */
        period: Option<PeriodDto>,
    },
}

impl FeatDto {
    fn of(achievement: &Achievement) -> Self {
        match achievement.feat {
            Feat::Set {
                session,
                set,
                exercise,
                load,
                reps,
            } => Self::Set {
                session: session.to_string(),
                set: set.to_string(),
                exercise: exercise.to_string(),
                load: load.into(),
                reps: u32::from(reps.get()),
            },
            Feat::Session(session) => Self::Session {
                session: session.to_string(),
            },
            Feat::Run {
                activity,
                distance,
                elapsed,
                moving,
                treadmill,
            } => Self::Run {
                run: activity.to_string(),
                distance: distance.map(DistanceAmountDto::from),
                elapsed: TimeTextDto::of(elapsed.seconds()),
                moving: moving.map(|time| TimeTextDto::of(time.seconds())),
                pace: distance.and_then(|distance| PaceDto::of(distance, elapsed)),
                treadmill,
            },
            Feat::Period => Self::Period {
                period: match achievement.attempt.source {
                    AttemptSource::Period(period) => Some(period.into()),
                    AttemptSource::Set { .. }
                    | AttemptSource::Session(_)
                    | AttemptSource::Activity(_) => None,
                },
            },
        }
    }
}

/** One attempt: its value, its date and what did it. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AchievementDto {
    /** The value ranked. */
    pub value: ValueDto,
    /** When it was done: the session's or the run's start. */
    pub at: TimestampDto,
    /**
     * Whether it is final. `false` for a workout in progress and for the
     * current week or month: the UI says "so far".
     */
    pub settled: bool,
    /** What did it. */
    pub feat: FeatDto,
}

impl From<&Achievement> for AchievementDto {
    fn from(achievement: &Achievement) -> Self {
        Self {
            value: achievement.attempt.value.into(),
            at: achievement.attempt.at.into(),
            settled: achievement.attempt.settled,
            feat: FeatDto::of(achievement),
        }
    }
}

/* ---- medals --------------------------------------------------------------- */

/** A medal or a mention one attempt earned on its day. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MedalledDto {
    /** What it is about. */
    pub subject: SubjectDto,
    /** Which record; for a rep-max mention, the highest rep count beaten. */
    pub kind: RecordKindDto,
    /** The place it entered at, 1 to 3. */
    pub place: u32,
    /** The medal, or `null` for a mention. */
    pub medal: Option<MedalDto>,
    /** The attempt that earned it. */
    pub achievement: AchievementDto,
    /** What it went above: "Before: 123 kg on 3 Nov". */
    pub before: Option<AchievementDto>,
    /** How far it is from `before`, always positive. */
    pub gain: Option<ValueDto>,
    /** The record rules' version. */
    pub version: u32,
}

impl From<&Medalled> for MedalledDto {
    fn from(medalled: &Medalled) -> Self {
        Self {
            subject: medalled.subject.into(),
            kind: medalled.kind.into(),
            place: count(medalled.place),
            medal: medalled.medal.map(MedalDto::from),
            achievement: (&medalled.achievement).into(),
            before: medalled.before.as_ref().map(AchievementDto::from),
            gain: medalled.before.and_then(|before| {
                ValueDto::gain(medalled.achievement.attempt.value, before.attempt.value)
            }),
            version: gymos_domain::RECORDS_VERSION,
        }
    }
}

/** A list index or length as it crosses IPC. */
fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/** Medal counts; mentions are never counted. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MedalCountsDto {
    /** Golds. */
    pub gold: u32,
    /** Silvers. */
    pub silver: u32,
    /** Bronzes. */
    pub bronze: u32,
}

impl From<MedalCounts> for MedalCountsDto {
    fn from(counts: MedalCounts) -> Self {
        Self {
            gold: counts.gold,
            silver: counts.silver,
            bronze: counts.bronze,
        }
    }
}

/** One session's medals, best first. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionMedalsDto {
    /** The session. */
    pub session: String,
    /** Its medals, then its mentions. */
    pub medals: Vec<MedalledDto>,
}

/** One run's medals, best first. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RunMedalsDto {
    /** The run. */
    pub run: String,
    /** Its medals. */
    pub medals: Vec<MedalledDto>,
}

/* ---- the board and one record --------------------------------------------- */

/** One category's standing today. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RecordSummaryDto {
    /** What it is about. */
    pub subject: SubjectDto,
    /** Which record. */
    pub kind: RecordKindDto,
    /** What beating something here earns. */
    pub award: AwardDto,
    /** The best today. */
    pub best: AchievementDto,
    /** The medal the best earned on its day, or `null` for a first result (R-3). */
    pub best_medal: Option<MedalDto>,
    /** What the best beat, or `null` for a first result. */
    pub beat: Option<AchievementDto>,
    /** How far the best is from what it beat. */
    pub gain: Option<ValueDto>,
    /** How the best climbed, oldest first; the last one is the best. */
    pub climb: Vec<AchievementDto>,
    /** How many attempts the category has. */
    pub attempts: u32,
    /** When the latest attempt was done: "last trained". */
    pub last_attempt: TimestampDto,
}

impl From<&RecordSummary> for RecordSummaryDto {
    fn from(summary: &RecordSummary) -> Self {
        Self {
            subject: summary.subject.into(),
            kind: summary.kind.into(),
            award: summary.award.into(),
            best: (&summary.best).into(),
            best_medal: summary.best_medal.map(MedalDto::from),
            beat: summary.beat.as_ref().map(AchievementDto::from),
            gain: summary
                .beat
                .and_then(|beat| ValueDto::gain(summary.best.attempt.value, beat.attempt.value)),
            climb: summary.climb.iter().map(AchievementDto::from).collect(),
            attempts: count(summary.attempts),
            last_attempt: summary.last_attempt.into(),
        }
    }
}

/** Every record you hold, from one read. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RecordsBoardDto {
    /** Every category with an attempt: lifts by exercise, then runs, then overall. */
    pub records: Vec<RecordSummaryDto>,
    /** The exercises the lift records name. */
    pub exercises: Vec<ExerciseDto>,
    /** Settled medals over the whole history. */
    pub medals: MedalCountsDto,
    /** The newest settled gold, with what it beat. */
    pub spotlight: Option<MedalledDto>,
    /** The record rules' version. */
    pub version: u32,
}

impl From<&RecordsBoard> for RecordsBoardDto {
    fn from(board: &RecordsBoard) -> Self {
        Self {
            records: board.records.iter().map(RecordSummaryDto::from).collect(),
            exercises: board.exercises.iter().map(ExerciseDto::from).collect(),
            medals: board.medals.into(),
            spotlight: board.spotlight.as_ref().map(MedalledDto::from),
            version: board.version,
        }
    }
}

/** One attempt in a ranked list. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RankedRowDto {
    /** Its place today, from 1. */
    pub place: u32,
    /** The medal it earned on its day: the "Earned" column (R-4). */
    pub earned: Option<MedalDto>,
    /** The attempt. */
    pub achievement: AchievementDto,
}

impl From<&RankedRow> for RankedRowDto {
    fn from(row: &RankedRow) -> Self {
        Self {
            place: count(row.place),
            earned: row.earned.map(MedalDto::from),
            achievement: (&row.achievement).into(),
        }
    }
}

/** One category's ranked attempts, a page at a time. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RecordPageDto {
    /** The standing, or `null` if the category has no attempt yet. */
    pub summary: Option<RecordSummaryDto>,
    /** How many attempts in all: "Show all 143". */
    pub total: u32,
    /** The requested page, in today's order. */
    pub rows: Vec<RankedRowDto>,
    /** The record rules' version. */
    pub version: u32,
}

impl From<&RecordPage> for RecordPageDto {
    fn from(page: &RecordPage) -> Self {
        Self {
            summary: page.summary.as_ref().map(RecordSummaryDto::from),
            total: count(page.total),
            rows: page.rows.iter().map(RankedRowDto::from).collect(),
            version: page.version,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_values_drop_trailing_zeros() {
        assert_eq!(custom_text(1_500), "1.5");
        assert_eq!(custom_text(-250), "-0.25");
        assert_eq!(custom_text(3_000), "3");
    }

    #[test]
    fn a_5k_in_25_minutes_is_5_minutes_a_km() {
        let pace = PaceDto::of(
            Distance::from_millimetres(5_000_000).unwrap(),
            ElapsedTime::new(1_500).unwrap(),
        )
        .unwrap();
        assert_eq!((pace.km.as_str(), pace.plot_km), ("5:00", 30_000));
        assert_eq!((pace.mi.as_str(), pace.plot_mi), ("8:03", 48_280));
    }

    #[test]
    fn subjects_and_kinds_round_trip() {
        for kind in [
            RecordKind::HeaviestLoad,
            RecordKind::RepMax(Reps::new(8).unwrap()),
            RecordKind::FastestOnTreadmill(StandardDistance::FiveK),
            RecordKind::LongestStreakWeeks,
        ] {
            assert_eq!(
                RecordKind::try_from(RecordKindDto::from(kind)).unwrap(),
                kind
            );
        }
        assert!(RecordKind::try_from(RecordKindDto::RepMax { reps: 1 }).is_err());
        assert!(RecordKind::try_from(RecordKindDto::RepMax { reps: 21 }).is_err());
        let run = Subject::Activity(ActivityKind::Run);
        assert_eq!(Subject::try_from(SubjectDto::from(run)).unwrap(), run);
        assert!(Subject::try_from(SubjectDto::Other).is_err());
    }

    #[test]
    fn a_volume_shows_in_both_units() {
        /* 100 kg × 10 = 1000 kg·reps = 2204.62 lb·reps. */
        let text = MassTextDto::exact(1_000_000_000_000_000, Some(WeightUnit::Kilograms));
        assert_eq!((text.kg.as_str(), text.lb.as_str()), ("1000", "2204.62"));
        assert_eq!((text.plot_kg, text.plot_lb), (100_000, 220_462));
    }
}
