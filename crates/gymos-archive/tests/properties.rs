/*! Properties over any valid archive, and over any bytes at all. */

use gymos_archive::{Archive, decode, encode};
use gymos_testkit::strategies;
use proptest::prelude::*;

const GOLDEN: &[u8] = include_bytes!("fixtures/archive_v1.json");

fn archive() -> impl Strategy<Value = Archive> {
    (
        strategies::timestamp(),
        strategies::session_with_exercises(),
        strategies::activity(),
    )
        .prop_map(|(exported_at, (exercises, session), activity)| Archive {
            exported_at,
            exercises,
            sessions: vec![session],
            activities: vec![activity],
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn any_archive_survives_the_round_trip(archive in archive()) {
        let bytes = encode(&archive).unwrap();
        prop_assert_eq!(&decode(&bytes).unwrap(), &archive);
        prop_assert_eq!(encode(&archive).unwrap(), bytes, "encoding is deterministic");
    }

    #[test]
    fn arbitrary_bytes_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
        prop_assert!(decode(&bytes).is_err());
    }

    /** What still reads after a flipped byte must also still write. */
    #[test]
    fn a_corrupt_byte_never_panics(at in 0..GOLDEN.len(), byte in any::<u8>()) {
        let mut bytes = GOLDEN.to_vec();
        bytes[at] = byte;
        if let Ok(archive) = decode(&bytes) {
            prop_assert!(encode(&archive).is_ok());
        }
    }

    /** Arbitrary bytes rarely get past the parser; digits and letters do. */
    #[test]
    fn a_corrupt_word_never_panics(at in 0..GOLDEN.len(), byte in "[0-9a-zA-Z.+:-]") {
        let mut bytes = GOLDEN.to_vec();
        bytes[at] = byte.as_bytes()[0];
        if let Ok(archive) = decode(&bytes) {
            prop_assert!(encode(&archive).is_ok());
        }
    }
}
