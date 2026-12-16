/*!
 * Weight × reps records (PROMPT-8 §5.2).
 *
 * Per exercise: the heaviest load (which is also the 1-rep max), the rep
 * maxes for 2 to 20 reps (the heaviest load for at least that many), the
 * e1RM up to 12 reps, the best set volume and the best session volume.
 *
 * **One effort per session.** Each category takes the best value of the
 * session, so three sets at 100 kg are one effort and one workout can't
 * fill a podium. If sets tie, the first one holds it. An exercise done twice
 * in one session is one effort too: one best set, one session volume.
 *
 * **What counts:** every set except a warm-up. Deload sets count: the mark
 * changes what a workout is compared with, not what was lifted.
 *
 * **The reps you did** (R-7). The e1RM ignores RPE and RIR, so rating an old
 * set "easy" can never create a PR. The input has no effort field at all.
 */

use std::collections::BTreeMap;

use crate::ids::{ExerciseId, SessionId, SetId};
use crate::metric::Better;
use crate::progression::{E1rm, Volume};
use crate::records::category::{Attempt, AttemptSource, Category};
use crate::records::{Quantity, RecordKind, Subject};
use crate::set::SetType;
use crate::time::Timestamp;
use crate::units::{Load, Reps, WeightUnit};

/** The most reps a rep max is kept for. */
pub const REP_MAX_LIMIT: u16 = 20;

/** One weight × reps set, as the records need it. */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiftSet {
    /** The exercise. */
    pub exercise: ExerciseId,
    /** The set. */
    pub set: SetId,
    /** Its type: a warm-up doesn't count. */
    pub set_type: SetType,
    /** The load lifted. */
    pub load: Load,
    /** The reps done. */
    pub reps: Reps,
}

/** One session's weight × reps sets, in the order they were logged. */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftSession {
    /** The session. */
    pub id: SessionId,
    /** When it started. */
    pub started_at: Timestamp,
    /**
     * Whether it is finished. An unfinished session is ranked as what it
     * would earn now, and its efforts aren't settled.
     */
    pub finished: bool,
    /** Its sets, entry by entry, set by set. */
    pub sets: Vec<LiftSet>,
}

/** Sessions in record order: by start time in UTC, then by ID (DD-15). */
pub(crate) fn in_date_order(sessions: &[LiftSession]) -> Vec<&LiftSession> {
    let mut ordered: Vec<&LiftSession> = sessions.iter().collect();
    ordered.sort_by_key(|session| (session.started_at.unix_millis(), session.id));
    ordered
}

/** The best of one category in one session. First one holds a tie. */
#[derive(Debug, Clone, Copy)]
struct Best {
    value: Quantity,
    set: SetId,
}

fn offer(slot: &mut Option<Best>, value: Quantity, set: SetId) {
    let better = match slot {
        None => true,
        Some(best) => value.outranks(&best.value, Better::Higher) == Some(true),
    };
    if better {
        *slot = Some(Best { value, set });
    }
}

/** A running total of load × reps and the one unit behind it, if one. */
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Tally {
    nanogram_reps: i128,
    unit: Option<WeightUnit>,
    mixed: bool,
    sets: usize,
}

impl Tally {
    pub(crate) fn add(&mut self, load: Load, reps: Reps) {
        self.nanogram_reps += set_volume(load, reps);
        match self.unit {
            None if self.sets == 0 => self.unit = Some(load.unit()),
            Some(unit) if unit != load.unit() => self.mixed = true,
            None | Some(_) => {}
        }
        self.sets += 1;
    }

    pub(crate) const fn is_empty(&self) -> bool {
        self.sets == 0
    }

    pub(crate) const fn quantity(&self) -> Quantity {
        Quantity::Volume(
            Volume::from_nanogram_reps(self.nanogram_reps),
            if self.mixed { None } else { self.unit },
        )
    }
}

fn set_volume(load: Load, reps: Reps) -> i128 {
    i128::from(load.mass().nanograms()) * i128::from(reps.get())
}

/** Every category one exercise can hold in one session. */
#[derive(Debug, Default)]
struct SessionBests {
    heaviest: Option<Best>,
    /** Index 0 is 2 reps, index 18 is 20 reps. */
    rep_max: [Option<Best>; (REP_MAX_LIMIT - 1) as usize],
    e1rm: Option<Best>,
    set_volume: Option<Best>,
    session_volume: Tally,
}

impl SessionBests {
    fn add(&mut self, set: &LiftSet) {
        let load = Quantity::Load(set.load);
        offer(&mut self.heaviest, load, set.set);
        let reps = set.reps.get().min(REP_MAX_LIMIT);
        for slot in self
            .rep_max
            .iter_mut()
            .take(usize::from(reps.saturating_sub(1)))
        {
            offer(slot, load, set.set);
        }
        if let Some(e1rm) = E1rm::of_set(set.load, set.reps, None) {
            offer(&mut self.e1rm, Quantity::E1rm(e1rm), set.set);
        }
        let volume = Quantity::Volume(
            Volume::from_nanogram_reps(set_volume(set.load, set.reps)),
            Some(set.load.unit()),
        );
        offer(&mut self.set_volume, volume, set.set);
        self.session_volume.add(set.load, set.reps);
    }

    fn efforts(&self) -> impl Iterator<Item = (RecordKind, Option<Best>)> + '_ {
        let rep_maxes =
            self.rep_max.iter().zip(2..).filter_map(|(best, reps)| {
                Some((RecordKind::RepMax(Reps::new(reps).ok()?), *best))
            });
        [
            (RecordKind::HeaviestLoad, self.heaviest),
            (RecordKind::EstimatedOneRepMax, self.e1rm),
            (RecordKind::BestSetVolume, self.set_volume),
        ]
        .into_iter()
        .chain(rep_maxes)
    }
}

/**
 * Every weight × reps category of every exercise, ranked. Sessions may be
 * given in any order; only their dates matter. A category with no effort is
 * left out.
 */
pub fn lift_categories(sessions: &[LiftSession]) -> Vec<Category> {
    let mut lists: BTreeMap<(ExerciseId, RecordKind), Vec<Attempt>> = BTreeMap::new();
    for session in in_date_order(sessions) {
        let mut bests: BTreeMap<ExerciseId, SessionBests> = BTreeMap::new();
        for set in session
            .sets
            .iter()
            .filter(|set| set.set_type.counts_by_default())
        {
            bests.entry(set.exercise).or_default().add(set);
        }
        let effort = |value, source| Attempt {
            value,
            at: session.started_at,
            source,
            settled: session.finished,
        };
        for (exercise, best) in &bests {
            for (kind, held) in best.efforts() {
                if let Some(held) = held {
                    let source = AttemptSource::Set {
                        session: session.id,
                        set: held.set,
                    };
                    lists
                        .entry((*exercise, kind))
                        .or_default()
                        .push(effort(held.value, source));
                }
            }
            lists
                .entry((*exercise, RecordKind::BestSessionVolume))
                .or_default()
                .push(effort(
                    best.session_volume.quantity(),
                    AttemptSource::Session(session.id),
                ));
        }
    }
    lists
        .into_iter()
        .map(|((exercise, kind), efforts)| {
            Category::ranked(Subject::Exercise(exercise), kind, efforts)
        })
        .collect()
}
