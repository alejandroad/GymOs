/*!
 * Ranking and medals (PROMPT-8 §5.1, R-3, R-4).
 *
 * Efforts enter a list one at a time, in date order:
 *
 * - **Place.** A new effort goes directly above the first effort on the
 *   list that it *beats*, or at the end if it beats none. A tie ranks below
 *   the earlier effort: whoever did it first keeps the place.
 * - **Medal.** Gold, silver or bronze if it went in at place 1, 2 or 3
 *   above an effort that was there. Nothing for an effort added at the end,
 *   so a first result earns nothing (R-3).
 *
 * A medal is what an effort was worth on its day (R-4); the board is the
 * order today. Both come from the same insertions, so they always agree.
 *
 * **The board is never sorted.** "Beats" is tolerant across kg and lb, so it
 * isn't transitive, and a sort with it could give any order or panic.
 * When every value ranks exactly (one unit, or no unit at all), the board
 * is in exact order, so the insertion point is found by binary search.
 * Otherwise it is found by a scan from the top, which skips any stretch of
 * the board the new value can't beat: beating needs a strictly greater
 * exact value (the tolerance only ever turns a win into a tie), so a
 * stretch whose lowest value is at least the new one holds nothing it
 * beats. Every decision is still made by [`Quantity::outranks`], so all
 * three ways find the same place; the skipping only keeps ten years of
 * mixed kg and lb within R-2's time budget.
 */

use crate::metric::Better;
use crate::records::Quantity;

/** A medal: what an effort was worth on the day it was done. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Medal {
    /** It beat your best: a PR. */
    Gold,
    /** It beat your second best. */
    Silver,
    /** It beat your third best. */
    Bronze,
}

impl Medal {
    /** The medal for entering at `place` (from 1) above another effort. */
    const fn at(place: usize) -> Option<Self> {
        match place {
            1 => Some(Self::Gold),
            2 => Some(Self::Silver),
            3 => Some(Self::Bronze),
            _ => None,
        }
    }
}

/** Where one effort entered the list, on its day. */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placing {
    place: usize,
    displaced: Option<usize>,
}

impl Placing {
    /** The place it entered at, from 1. */
    pub const fn place(self) -> usize {
        self.place
    }

    /**
     * The effort it went directly above, by index into the ranked values:
     * the one it beat for its place. `None` when it went in at the end.
     */
    pub const fn displaced(self) -> Option<usize> {
        self.displaced
    }

    /**
     * Whether it beat anything: it went in above an earlier effort. A
     * place it reached without beating anything is no achievement.
     */
    pub const fn beat_something(self) -> bool {
        self.displaced.is_some()
    }

    /** The medal it earned on its day, if any. */
    pub const fn medal(self) -> Option<Medal> {
        if self.displaced.is_some() {
            Medal::at(self.place)
        } else {
            None
        }
    }
}

/** A ranked category: each effort's placing, and today's order. */
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ranking {
    placings: Vec<Placing>,
    board: Vec<usize>,
}

impl Ranking {
    /** The placing of each effort, in the order they were given. */
    pub fn placings(&self) -> &[Placing] {
        &self.placings
    }

    /** Indices of the efforts in today's order, best first. */
    pub fn board(&self) -> &[usize] {
        &self.board
    }

    /** Today's place of every effort, from 1, in the order they were given. */
    pub fn places_today(&self) -> Vec<usize> {
        let mut places = vec![0; self.board.len()];
        for (place, &effort) in self.board.iter().enumerate() {
            if let Some(slot) = places.get_mut(effort) {
                *slot = place + 1;
            }
        }
        places
    }
}

/**
 * Ranks `values`, given in date order, under §5.1. Values that can't be
 * compared with each other never beat one another.
 */
pub fn rank(values: &[Quantity], better: Better) -> Ranking {
    if ranks_exactly(values) {
        return rank_exactly(values, better);
    }
    match keys(values, better) {
        Some(keys) => rank_in_blocks(values, &keys, better),
        None => rank_by_scan(values, better),
    }
}

/** Whether `value` beats the value at `other` under the record rule. */
fn beats(value: &Quantity, values: &[Quantity], other: usize, better: Better) -> bool {
    values
        .get(other)
        .is_some_and(|other| value.outranks(other, better) == Some(true))
}

/** Binary search: in exact order, what a value doesn't beat is a prefix. */
fn rank_exactly(values: &[Quantity], better: Better) -> Ranking {
    let mut board: Vec<usize> = Vec::with_capacity(values.len());
    let mut placings = Vec::with_capacity(values.len());
    for (index, value) in values.iter().enumerate() {
        let at = board.partition_point(|&other| !beats(value, values, other, better));
        placings.push(Placing {
            place: at + 1,
            displaced: board.get(at).copied(),
        });
        board.insert(at, index);
    }
    Ranking { placings, board }
}

/** A scan from the top, for values no key describes. */
fn rank_by_scan(values: &[Quantity], better: Better) -> Ranking {
    let mut board: Vec<usize> = Vec::with_capacity(values.len());
    let mut placings = Vec::with_capacity(values.len());
    for (index, value) in values.iter().enumerate() {
        let at = board
            .iter()
            .position(|&other| beats(value, values, other, better))
            .unwrap_or(board.len());
        placings.push(Placing {
            place: at + 1,
            displaced: board.get(at).copied(),
        });
        board.insert(at, index);
    }
    Ranking { placings, board }
}

/**
 * Each value's exact key, oriented so that beating needs a strictly greater
 * key. `None` unless every value is the same kind of keyed value: values of
 * different kinds never beat each other, and their keys don't compare.
 */
fn keys(values: &[Quantity], better: Better) -> Option<Vec<i128>> {
    let kind = values.first()?.exact_key()?.0;
    values
        .iter()
        .map(|value| {
            let (this, key) = value.exact_key()?;
            (this == kind).then_some(match better {
                Better::Higher => key,
                Better::Lower => key.saturating_neg(),
            })
        })
        .collect()
}

/** How many entries a stretch of the board holds before it is split. */
const STRETCH: usize = 64;

/** A stretch of the board, with the lowest key in it. */
struct Stretch {
    items: Vec<usize>,
    floor: i128,
}

impl Stretch {
    fn new(items: Vec<usize>, keys: &[i128]) -> Self {
        let floor = items
            .iter()
            .filter_map(|&item| keys.get(item).copied())
            .min()
            .unwrap_or(i128::MAX);
        Self { items, floor }
    }
}

/** A scan from the top that skips stretches the value can't beat. */
fn rank_in_blocks(values: &[Quantity], keys: &[i128], better: Better) -> Ranking {
    let mut stretches: Vec<Stretch> = Vec::new();
    let mut placings = Vec::with_capacity(values.len());
    for ((index, value), &key) in values.iter().enumerate().zip(keys) {
        let mut above = 0;
        let mut found = None;
        for (at, stretch) in stretches.iter().enumerate() {
            /* Nothing here is below the value, so it beats nothing here. */
            if stretch.floor < key
                && let Some(offset) = stretch
                    .items
                    .iter()
                    .position(|&other| beats(value, values, other, better))
            {
                found = Some((at, offset));
                break;
            }
            above += stretch.items.len();
        }
        let Some((at, offset)) = found else {
            /* It beats nothing: at the end, after all `above` entries. */
            placings.push(Placing {
                place: above + 1,
                displaced: None,
            });
            match stretches.last_mut() {
                Some(last) if last.items.len() < STRETCH => {
                    last.items.push(index);
                    last.floor = last.floor.min(key);
                }
                Some(_) | None => stretches.push(Stretch::new(vec![index], keys)),
            }
            continue;
        };
        let Some(stretch) = stretches.get_mut(at) else {
            continue;
        };
        placings.push(Placing {
            place: above + offset + 1,
            displaced: stretch.items.get(offset).copied(),
        });
        stretch.items.insert(offset, index);
        stretch.floor = stretch.floor.min(key);
        if stretch.items.len() > 2 * STRETCH {
            let tail = stretch.items.split_off(STRETCH);
            let head = std::mem::take(&mut stretch.items);
            *stretch = Stretch::new(head, keys);
            stretches.insert(at + 1, Stretch::new(tail, keys));
        }
    }
    let board = stretches
        .into_iter()
        .flat_map(|stretch| stretch.items)
        .collect();
    Ranking { placings, board }
}

/**
 * Whether "beats" is a total order over these values: none carries an entry
 * unit, or all carry the same one.
 */
fn ranks_exactly(values: &[Quantity]) -> bool {
    let Some(first) = values.first() else {
        return true;
    };
    if values.iter().all(Quantity::ranks_exactly) {
        return true;
    }
    let unit = first.entry_unit();
    unit.is_some() && values.iter().all(|value| value.entry_unit() == unit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::{ElapsedTime, Load, WeightUnit};

    fn kg(hundredths: u32) -> Quantity {
        Quantity::Load(Load::new(hundredths, WeightUnit::Kilograms).unwrap())
    }

    fn lb(hundredths: u32) -> Quantity {
        Quantity::Load(Load::new(hundredths, WeightUnit::Pounds).unwrap())
    }

    fn medals(ranking: &Ranking) -> Vec<Option<Medal>> {
        ranking.placings().iter().map(|p| p.medal()).collect()
    }

    #[test]
    fn nothing_to_rank_is_an_empty_board() {
        let ranking = rank(&[], Better::Higher);
        assert_eq!(ranking.board(), &[] as &[usize]);
    }

    #[test]
    fn a_tie_ranks_below_the_earlier_effort() {
        let ranking = rank(&[kg(10_000), kg(10_000)], Better::Higher);
        assert_eq!(ranking.board(), &[0, 1]);
        assert_eq!(medals(&ranking), vec![None, None]);
    }

    #[test]
    fn lower_is_better_for_times() {
        let secs = |s| Quantity::Elapsed(ElapsedTime::new(s).unwrap());
        let ranking = rank(&[secs(1_500), secs(1_470), secs(1_485)], Better::Lower);
        assert_eq!(ranking.board(), &[1, 2, 0]);
        assert_eq!(
            medals(&ranking),
            vec![None, Some(Medal::Gold), Some(Medal::Silver)]
        );
    }

    #[test]
    fn mixed_units_scan_and_one_unit_searches_to_the_same_place() {
        /* 220.5 lb ties 100 kg, so it goes in below it, not above. */
        let mixed = rank(&[kg(10_000), kg(9_500), lb(22_050)], Better::Higher);
        assert_eq!(mixed.board(), &[0, 2, 1]);
        assert_eq!(mixed.placings()[2].medal(), Some(Medal::Silver));
        let exact = rank(&[kg(10_000), kg(9_500), kg(10_000)], Better::Higher);
        assert_eq!(exact.board(), &[0, 2, 1]);
    }

    #[test]
    fn places_today_invert_the_board() {
        let ranking = rank(&[kg(10_000), kg(9_500), kg(10_250)], Better::Higher);
        assert_eq!(ranking.places_today(), vec![2, 3, 1]);
    }

    mod skipping {
        use proptest::prelude::*;

        use super::super::*;
        use crate::progression::Volume;
        use crate::units::{Load, WeightUnit};

        /** Loads near each other in both units, so the tolerance matters often. */
        fn load() -> impl Strategy<Value = Quantity> {
            (9_800..10_300_u32, any::<bool>(), 0..40_u32).prop_map(|(hundredths, pounds, step)| {
                let unit = if pounds {
                    WeightUnit::Pounds
                } else {
                    WeightUnit::Kilograms
                };
                let hundredths = if pounds {
                    hundredths * 22 / 10
                } else {
                    hundredths
                } + step * 25;
                Quantity::Load(Load::new(hundredths, unit).unwrap())
            })
        }

        /** Volumes, some with a unit and some mixed (no unit). */
        fn volume() -> impl Strategy<Value = Quantity> {
            (990_000..1_010_000_i128, prop::option::of(any::<bool>())).prop_map(
                |(kg_reps, unit)| {
                    let unit = unit.map(|pounds| {
                        if pounds {
                            WeightUnit::Pounds
                        } else {
                            WeightUnit::Kilograms
                        }
                    });
                    Quantity::Volume(
                        Volume::from_nanogram_reps(kg_reps * 1_000_000_000_000),
                        unit,
                    )
                },
            )
        }

        fn direction() -> impl Strategy<Value = Better> {
            prop_oneof![Just(Better::Higher), Just(Better::Lower)]
        }

        proptest! {
            #![proptest_config(ProptestConfig::with_cases(256))]

            /** Skipping stretches finds exactly what a scan from the top finds. */
            #[test]
            fn skipping_changes_no_load_place(values in prop::collection::vec(load(), 0..600), better in direction()) {
                let keys = keys(&values, better).unwrap_or_default();
                prop_assume!(keys.len() == values.len());
                prop_assert_eq!(rank_in_blocks(&values, &keys, better), rank_by_scan(&values, better));
            }

            #[test]
            fn skipping_changes_no_volume_place(values in prop::collection::vec(volume(), 0..600), better in direction()) {
                let keys = keys(&values, better).unwrap_or_default();
                prop_assume!(keys.len() == values.len());
                prop_assert_eq!(rank_in_blocks(&values, &keys, better), rank_by_scan(&values, better));
            }
        }

        /** Found by the properties: an attempt at the end was counted twice. */
        #[test]
        fn an_attempt_that_beats_nothing_goes_after_everything() {
            let load = |hundredths, unit| Quantity::Load(Load::new(hundredths, unit).unwrap());
            let values = [
                load(9_800, WeightUnit::Kilograms),
                load(21_600, WeightUnit::Pounds),
            ];
            let few = keys(&values, Better::Higher).unwrap();
            let ranking = rank_in_blocks(&values, &few, Better::Higher);
            assert_eq!(ranking, rank_by_scan(&values, Better::Higher));
            assert_eq!(ranking.placings().get(1).map(|p| p.place()), Some(2));
            /* And past a full stretch, where a new one starts. */
            let many: Vec<Quantity> = (0..200)
                .map(|n| load(20_000 - n, WeightUnit::Pounds))
                .chain([load(9_000, WeightUnit::Kilograms)])
                .collect();
            let all = keys(&many, Better::Higher).unwrap();
            assert_eq!(
                rank_in_blocks(&many, &all, Better::Higher),
                rank_by_scan(&many, Better::Higher)
            );
        }

        #[test]
        fn values_of_different_kinds_have_no_keys() {
            let load = Quantity::Load(Load::new(10_000, WeightUnit::Kilograms).unwrap());
            let volume = Quantity::Volume(Volume::from_nanogram_reps(1), None);
            assert_eq!(keys(&[load, volume], Better::Higher), None);
            assert_eq!(keys(&[load, Quantity::Count(3)], Better::Higher), None);
        }
    }
}
