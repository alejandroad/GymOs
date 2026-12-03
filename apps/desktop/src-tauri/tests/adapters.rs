/*!
 * The real clock and ID adapters (T-5, DD-15): IDs are UUID v7 and strictly
 * increasing, even within one millisecond and across threads, and the
 * clock carries a real offset and never goes backwards.
 */

use std::thread;

use gymos_desktop::adapters::{SystemClock, UuidV7};
use gymos_domain::UtcOffset;
use gymos_engine::{Clock, IdGen};

#[test]
fn ten_thousand_ids_are_version_7_and_strictly_increasing() {
    let ids = UuidV7;
    let generated: Vec<_> = (0..10_000).map(|_| ids.next_id()).collect();
    assert!(generated.iter().all(|id| id.get_version_num() == 7));
    assert!(generated.windows(2).all(|pair| pair[0] < pair[1]));
    /* Far more IDs than milliseconds passed, so many shared one. */
    let millis = |id: &gymos_domain::Uuid| id.as_u128() >> 80;
    let distinct_millis = generated
        .windows(2)
        .filter(|pair| millis(&pair[0]) != millis(&pair[1]))
        .count();
    assert!(
        distinct_millis < generated.len() - 1,
        "every ID had its own millisecond"
    );
}

#[test]
fn ids_from_many_threads_never_collide() {
    let handles: Vec<_> = (0..8)
        .map(|_| thread::spawn(|| (0..2_000).map(|_| UuidV7.next_id()).collect::<Vec<_>>()))
        .collect();
    let mut all: Vec<_> = handles
        .into_iter()
        .flat_map(|h| h.join().unwrap())
        .collect();
    let count = all.len();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), count);
}

#[test]
fn the_clock_has_a_real_offset_and_never_goes_backwards() {
    let clock = SystemClock::new();
    let first = clock.now();
    let minutes = first.offset().minutes();
    assert!((UtcOffset::MIN_MINUTES..=UtcOffset::MAX_MINUTES).contains(&minutes));
    /* After 2026-01-01 and before 2100. */
    assert!((1_767_225_600_000..4_102_444_800_000).contains(&first.unix_millis()));
    let mut previous = first;
    for _ in 0..10_000 {
        let next = clock.now();
        assert!(next.unix_millis() >= previous.unix_millis());
        previous = next;
    }
}
