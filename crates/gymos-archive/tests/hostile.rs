/*!
 * Files that are broken, or built to break a reader. Each must be refused
 * with the right error, in the right place, without repeating what the
 * file says.
 */

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test helpers: an unexpected error is a failed test"
)]

use gymos_archive::{Archive, ArchiveError, MAX_BYTES, decode, encode};
use gymos_domain::{Note, Session, SessionId, Source, Timestamp, UtcOffset, Uuid};
use gymos_testkit::at;
use serde_json::{Value, json};

const GOLDEN: &str = include_str!("fixtures/archive_v1.json");

/** Stands for private text. Put in each file, and looked for in each error. */
const MARKER: &str = "zqxMarker";

/* The golden file's sets, by mode. */
const WEIGHT_REPS: &str = "/sessions/0/entries/0/sets/1";
const BODYWEIGHT: &str = "/sessions/0/entries/1/sets/0";
const WEIGHTED: &str = "/sessions/0/entries/2/sets/0";
const ASSISTED: &str = "/sessions/0/entries/3/sets/0";
const DURATION: &str = "/sessions/0/entries/4/sets/0";
const DISTANCE: &str = "/sessions/0/entries/5/sets/1";
const REPS_ONLY: &str = "/sessions/0/entries/6/sets/0";
const TIME_REPS: &str = "/sessions/0/entries/7/sets/0";

/** The golden file with the marker in places where any text is allowed. */
fn golden() -> Value {
    let mut file: Value = serde_json::from_str(GOLDEN).unwrap();
    file["exercises"][1]["name"] = json!(MARKER);
    file["sessions"][0]["title"] = json!(MARKER);
    file["sessions"][0]["note"] = json!(MARKER);
    file["activities"][0]["note"] = json!(MARKER);
    file
}

/** Sets `field` of the object at `pointer`. */
fn with(pointer: &str, field: &str, value: Value) -> Value {
    let mut file = golden();
    set(&mut file, pointer, field, value);
    file
}

fn set(file: &mut Value, pointer: &str, field: &str, value: Value) {
    let object = file.pointer_mut(pointer).unwrap().as_object_mut().unwrap();
    object.insert(field.to_owned(), value);
}

fn without(pointer: &str, field: &str) -> Value {
    let mut file = golden();
    let object = file.pointer_mut(pointer).unwrap().as_object_mut().unwrap();
    object.remove(field).unwrap();
    file
}

/** The error for `text`, after checking that it repeats nothing from it. */
#[track_caller]
fn refused(text: &str) -> ArchiveError {
    let error = decode(text.as_bytes()).unwrap_err();
    let shown = format!("{error} {error:?}").to_lowercase();
    assert!(!shown.contains(&MARKER.to_lowercase()), "leaked: {shown}");
    error
}

#[track_caller]
fn invalid(file: &Value, expected: &str) {
    let error = refused(&file.to_string());
    let ArchiveError::Invalid { path, .. } = error else {
        panic!("expected Invalid at {expected}, got {error:?}");
    };
    assert_eq!(path, expected);
}

#[track_caller]
fn malformed(text: &str) -> (usize, usize) {
    let error = refused(text);
    let ArchiveError::Malformed { line, column } = error else {
        panic!("expected Malformed, got {error:?}");
    };
    (line, column)
}

/** Turns `/sessions/0/note` into `sessions[0].note`. */
fn path(pointer: &str, field: &str) -> String {
    let mut path = String::new();
    for step in pointer.split('/').skip(1).chain([field]) {
        if step.parse::<usize>().is_ok() {
            path.extend(["[", step, "]"]);
        } else {
            if !path.is_empty() {
                path.push('.');
            }
            path.push_str(step);
        }
    }
    path
}

#[test]
fn the_starting_point_is_valid() {
    decode(golden().to_string().as_bytes()).unwrap();
}

/* Not the format's shape */

#[test]
fn a_truncated_file_is_malformed() {
    let text = golden().to_string();
    for keep in [0, 1, 2, 20, text.len() / 3, text.len() / 2, text.len() - 1] {
        malformed(text.get(..text.floor_char_boundary(keep)).unwrap());
    }
}

#[test]
fn a_malformed_file_says_where() {
    let text = GOLDEN.replace("\"deload\": true", "\"deload\": \"zqxMarker\"");
    let line = 1 + text.lines().position(|line| line.contains(MARKER)).unwrap();
    let (found, column) = malformed(&text);
    assert_eq!(found, line);
    assert!(column > 0);
}

#[test]
fn what_is_not_one_json_object_is_malformed() {
    for text in [
        "",
        " ",
        "null",
        "[]",
        "zqxMarker",
        "\"zqxMarker\"",
        "1",
        "\u{feff}{}",
    ] {
        malformed(text);
    }
    malformed(&format!("{}{}", golden(), golden()));
    malformed(&format!("{} {MARKER}", golden()));
    malformed(&format!("\u{feff}{}", golden()));
}

#[test]
fn invalid_utf8_is_malformed() {
    let mut bytes = GOLDEN.as_bytes().to_vec();
    let at = GOLDEN.find("Bench").unwrap();
    bytes[at] = 0xff;
    assert!(matches!(
        decode(&bytes),
        Err(ArchiveError::Malformed { .. })
    ));
}

/** One object of every kind in the format. */
const OBJECTS: [&str; 14] = [
    "",
    "/exercises/0",
    "/exercises/0/scheme",
    "/exercises/0/scheme/increment",
    "/sessions/0",
    "/sessions/2/source",
    "/sessions/2/source/import",
    "/sessions/0/entries/0",
    WEIGHT_REPS,
    "/sessions/0/entries/0/sets/1/load",
    "/sessions/0/entries/0/sets/1/effort",
    "/activities/0",
    "/activities/2/source",
    "/activities/2/source/import",
];

#[test]
fn an_unknown_field_is_malformed_at_every_level() {
    for object in OBJECTS {
        malformed(&with(object, MARKER, json!(MARKER)).to_string());
        malformed(&with(object, MARKER, Value::Null).to_string());
    }
}

/** `["100", "kg"]` is not a load, though `serde` would take it for one. */
#[test]
fn a_list_in_place_of_an_object_is_malformed() {
    for object in OBJECTS {
        let mut file = golden();
        let found = file.pointer_mut(object).unwrap();
        *found = found.as_object().unwrap().values().cloned().collect();
        malformed(&file.to_string());
    }
    let file = with("/sessions/0/entries/0/sets/1", "load", json!(["100", "kg"]));
    malformed(&file.to_string());
    let file = with("/sessions/2/source", "import", json!(["strong", 3]));
    malformed(&file.to_string());
}

#[test]
fn a_duplicate_field_is_malformed() {
    for (once, twice) in [
        ("\"version\": 1", "\"version\": 1, \"version\": 1"),
        ("\"exercises\": [", "\"exercises\": [], \"exercises\": ["),
        ("\"reps\": 6", "\"reps\": 6, \"reps\": 6"),
        ("\"unit\": \"lb\"", "\"unit\": \"lb\", \"unit\": \"kg\""),
        ("\"rpe\": \"8.5\"", "\"rpe\": \"8.5\", \"rpe\": \"8.5\""),
        ("\"rpe\": \"8.5\"", "\"rpe\": \"8.5\", \"rir\": 2"),
        ("\"kind\": \"run\"", "\"kind\": \"run\", \"kind\": \"run\""),
        (
            "\"importerVersion\": 3",
            "\"importerVersion\": 3, \"importerVersion\": 3",
        ),
        ("\"deload\": false", "\"deload\": false, \"deload\": null"),
    ] {
        assert!(GOLDEN.contains(once));
        malformed(&GOLDEN.replacen(once, twice, 1));
    }
}

#[test]
fn a_missing_field_is_malformed() {
    for (object, field) in [
        ("", "exportedAt"),
        ("", "activities"),
        ("/exercises/0", "name"),
        ("/exercises/0/scheme", "increment"),
        ("/sessions/0", "deload"),
        ("/sessions/0", "entries"),
        ("/sessions/0/entries/0", "mode"),
        (WEIGHT_REPS, "type"),
        ("/sessions/0/entries/0/sets/1/load", "unit"),
        ("/activities/0", "source"),
        ("/activities/2/source/import", "format"),
    ] {
        malformed(&without(object, field).to_string());
        malformed(&with(object, field, Value::Null).to_string());
    }
}

#[test]
fn a_wrong_type_is_malformed() {
    for (object, field, value) in [
        ("", "sessions", json!({})),
        ("/exercises/0", "id", json!(1)),
        ("/exercises/0", "mode", json!({"weight_reps": null})),
        ("/exercises/0/scheme", "minReps", json!("6")),
        ("/sessions/0", "deload", json!(0)),
        ("/sessions/0", "source", json!({"manual": null})),
        ("/sessions/0", "source", json!({})),
        (WEIGHT_REPS, "reps", json!(6.5)),
        (WEIGHT_REPS, "reps", json!(6.0)),
        (WEIGHT_REPS, "effort", json!({})),
        (WEIGHT_REPS, "effort", json!("rpe")),
        (WEIGHT_REPS, "effort", json!({"rpe": 8.5})),
        ("/sessions/0/entries/0/sets/1/load", "value", json!(102.5)),
        ("/activities/0", "distanceMetres", json!(21097)),
    ] {
        malformed(&with(object, field, value).to_string());
    }
}

#[test]
fn deep_nesting_is_malformed_not_a_crash() {
    let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
    for (once, nested) in [
        ("\"exercises\": [", format!("\"exercises\": [{deep},")),
        ("\"version\": 1", format!("\"version\": 1, \"x\": {deep}")),
        ("\"source\": \"manual\"", format!("\"source\": {deep}")),
    ] {
        assert!(GOLDEN.contains(once));
        malformed(&GOLDEN.replacen(once, &nested, 1));
    }
    /* The header skips a value it can't use, so this one is only refused. */
    let format = format!("\"format\": {deep}");
    let error = refused(&GOLDEN.replacen("\"format\": \"gymos-archive\"", &format, 1));
    assert!(
        matches!(&error, ArchiveError::Invalid { path, .. } if path == "format"),
        "{error:?}"
    );
    malformed(&"[".repeat(1_000_000));
    malformed(&"{\"format\":".repeat(1_000_000));
}

/* The header */

#[test]
fn the_format_must_name_gymos() {
    for format in [
        json!(MARKER),
        json!("GymOs-Archive"),
        json!(""),
        json!(1),
        json!(1.5),
        json!(true),
        json!([MARKER]),
        json!({ MARKER: MARKER }),
        Value::Null,
    ] {
        invalid(&with("", "format", format), "format");
    }
    invalid(&without("", "format"), "format");
    invalid(&json!({}), "format");
    invalid(&json!({ MARKER: MARKER }), "format");
}

#[test]
fn the_version_must_be_a_positive_integer() {
    for version in [
        json!(0),
        json!(-1),
        json!(1.5),
        json!(1.0),
        json!("1"),
        json!(MARKER),
        json!([1]),
        Value::Null,
    ] {
        invalid(&with("", "version", version), "version");
    }
    invalid(&without("", "version"), "version");
}

#[test]
fn a_newer_version_is_named_whatever_else_the_file_holds() {
    for version in [2, 3, u64::MAX] {
        assert_eq!(
            refused(&with("", "version", json!(version)).to_string()),
            ArchiveError::TooNew { version }
        );
    }
    let mut future = with("", "version", json!(2));
    set(&mut future, "", MARKER, json!({ "new": [MARKER, 1.5] }));
    set(&mut future, "", "sessions", json!("moved"));
    set(&mut future, "/exercises/0", "tempo", json!("3-1-1"));
    assert_eq!(
        refused(&future.to_string()),
        ArchiveError::TooNew { version: 2 }
    );
}

/* The size */

fn padded_to(len: usize) -> Vec<u8> {
    let mut bytes = GOLDEN.as_bytes().to_vec();
    bytes.resize(len, b' ');
    bytes
}

#[test]
fn the_limit_is_exact() {
    assert!(decode(&padded_to(MAX_BYTES)).is_ok());
    assert_eq!(
        decode(&padded_to(MAX_BYTES + 1)),
        Err(ArchiveError::TooLarge)
    );
}

#[test]
fn the_size_is_checked_before_anything_else() {
    assert_eq!(
        decode(&vec![b'['; MAX_BYTES + 1]),
        Err(ArchiveError::TooLarge)
    );
}

/* Sets and their mode */

#[test]
fn a_set_must_have_its_modes_measurements() {
    for (set, field) in [
        (WEIGHT_REPS, "load"),
        (WEIGHT_REPS, "reps"),
        (BODYWEIGHT, "reps"),
        (WEIGHTED, "addedLoad"),
        (WEIGHTED, "reps"),
        (ASSISTED, "assistance"),
        (ASSISTED, "reps"),
        (DURATION, "durationSeconds"),
        (DISTANCE, "load"),
        (DISTANCE, "distanceMetres"),
        (REPS_ONLY, "reps"),
        (TIME_REPS, "reps"),
        (TIME_REPS, "durationSeconds"),
    ] {
        invalid(&without(set, field), &path(set, field));
        invalid(&with(set, field, Value::Null), &path(set, field));
    }
}

#[test]
fn a_set_must_have_no_other_measurement() {
    let load = || json!({"value": "20", "unit": "kg"});
    let every = [
        ("load", load()),
        ("addedLoad", load()),
        ("assistance", load()),
        ("reps", json!(5)),
        ("durationSeconds", json!(30)),
        ("distanceMetres", json!("100")),
    ];
    for (set, allowed) in [
        (WEIGHT_REPS, &["load", "reps"][..]),
        (BODYWEIGHT, &["reps"]),
        (WEIGHTED, &["addedLoad", "reps"]),
        (ASSISTED, &["assistance", "reps"]),
        (DURATION, &["load", "durationSeconds"]),
        (DISTANCE, &["load", "durationSeconds", "distanceMetres"]),
        (REPS_ONLY, &["reps"]),
        (TIME_REPS, &["reps", "durationSeconds"]),
    ] {
        for (field, value) in &every {
            let file = with(set, field, value.clone());
            if allowed.contains(field) {
                decode(file.to_string().as_bytes()).unwrap();
            } else {
                invalid(&file, &path(set, field));
                /* `null` means "not known", which is true of it. */
                let file = with(set, field, Value::Null);
                decode(file.to_string().as_bytes()).unwrap();
            }
        }
    }
}

/* Text */

#[test]
fn names_must_be_tidy() {
    let long = "x".repeat(101);
    for name in [
        "",
        " ",
        " zqxMarker",
        "zqxMarker ",
        "zqxMarker\n",
        "zqxMarker\u{a0}",
        "zqx\nMarker zqxMarker",
        "zqxMarker\ttab",
        "zqxMarker\u{0}",
        "zqxMarker\u{1b}[31m",
        "zqxMarker\u{7f}",
        "zqxMarker\u{85}x",
        &long,
    ] {
        let file = with("/exercises/0", "name", json!(name));
        invalid(&file, "exercises[0].name");
        let file = with("/sessions/0", "title", json!(name));
        invalid(&file, "sessions[0].title");
        let file = with("/activities/0", "title", json!(name));
        invalid(&file, "activities[0].title");
    }
}

#[test]
fn notes_must_be_tidy() {
    let long = "x".repeat(2_001);
    for note in [
        "",
        "\n",
        "zqxMarker\r\nline two",
        "zqxMarker\rline two",
        "zqxMarker\n",
        "\tzqxMarker",
        "zqxMarker\u{0}",
        "zqxMarker\u{1b}[31m",
        "zqxMarker\u{b}x",
        &long,
    ] {
        for object in [
            "/sessions/0",
            "/sessions/0/entries/0",
            WEIGHT_REPS,
            "/activities/0",
        ] {
            invalid(&with(object, "note", json!(note)), &path(object, "note"));
        }
    }
}

#[test]
fn ids_have_one_form() {
    for id in [
        "",
        "zqxMarker",
        "019B0000-0000-7000-8000-0000000000E1",
        "019b000000007000800000000000 00e1",
        "019b00000000700080000000000000e1",
        "{019b0000-0000-7000-8000-0000000000e1}",
        "urn:uuid:019b0000-0000-7000-8000-0000000000e1",
        " 019b0000-0000-7000-8000-0000000000e1",
        "019b0000-0000-7000-8000-0000000000e",
        "019b0000-0000-7000-8000-0000000000g1",
    ] {
        for (object, field) in [
            ("/exercises/0", "id"),
            ("/sessions/0", "id"),
            ("/sessions/0", "template"),
            ("/sessions/0/entries/0", "id"),
            ("/sessions/0/entries/0", "exercise"),
            (WEIGHT_REPS, "id"),
            ("/activities/0", "id"),
            ("/activities/2", "linkedSession"),
        ] {
            invalid(&with(object, field, json!(id)), &path(object, field));
        }
    }
}

#[test]
fn an_unknown_code_is_invalid() {
    for (object, field) in [
        ("/exercises/0", "mode"),
        ("/sessions/0/entries/0", "mode"),
        (WEIGHT_REPS, "type"),
        ("/sessions/0/entries/0/sets/1/load", "unit"),
        ("/sessions/0", "source"),
        ("/sessions/2/source/import", "format"),
        ("/activities/0", "kind"),
        ("/activities/0", "environment"),
        ("/activities/0", "source"),
    ] {
        invalid(&with(object, field, json!(MARKER)), &path(object, field));
    }
}

/* Numbers */

#[test]
fn whole_numbers_have_limits() {
    for (object, field, above) in [
        ("/exercises/0/scheme", "minReps", 1_001_u64),
        ("/exercises/0/scheme", "maxReps", 1_001),
        (WEIGHT_REPS, "reps", 1_001),
        (DURATION, "durationSeconds", 86_401),
        ("/activities/0", "elapsedSeconds", 604_801),
        ("/activities/0", "movingSeconds", 604_801),
        ("/activities/0", "averageHeartRate", 251),
        ("/activities/0", "maxHeartRate", 251),
        ("/activities/0", "perceivedEffort", 11),
    ] {
        /* 4,294,967,302 would be 6 if cut to 8, 16 or 32 bits. */
        for value in [json!(0), json!(-1), json!(above), json!(4_294_967_302_u64)] {
            invalid(&with(object, field, value), &path(object, field));
        }
    }
    for (object, field, above) in [
        ("/activities/0", "elevationGainMetres", 20_001),
        ("/activities/0", "energyKcal", 20_001),
        ("/sessions/2/source/import", "importerVersion", 65_536),
    ] {
        for value in [json!(-1), json!(above), json!(4_294_967_302_u64)] {
            invalid(&with(object, field, value), &path(object, field));
        }
    }
    for value in [-1, 11, 258] {
        let file = with(WEIGHT_REPS, "effort", json!({ "rir": value }));
        invalid(&file, "sessions[0].entries[0].sets[1].effort.rir");
    }
}

fn not_decimals() -> Vec<String> {
    let mut all: Vec<String> = [
        "1e3",
        "-1",
        "-0",
        "+5",
        ".5",
        "5.",
        "05",
        "1.0005",
        "",
        "NaN",
        "inf",
        " 5",
        "5 ",
        "1,5",
        "1 000",
        "0x10",
        "１０",
        "٣",
        "5kg",
        "1.2.3",
        "zqxMarker",
    ]
    .map(str::to_owned)
    .to_vec();
    all.push("9".repeat(10_000));
    all.push(format!("1.{}", "0".repeat(10_000)));
    all
}

#[test]
fn loads_have_one_grammar() {
    for value in not_decimals().iter().map(String::as_str).chain(["1.005"]) {
        let load = json!({ "value": value, "unit": "kg" });
        let file = with("/exercises/0/scheme", "increment", load.clone());
        invalid(&file, "exercises[0].scheme.increment.value");
        for (set, field) in [
            (WEIGHT_REPS, "load"),
            (WEIGHTED, "addedLoad"),
            (ASSISTED, "assistance"),
        ] {
            let expected = format!("{}.value", path(set, field));
            invalid(&with(set, field, load.clone()), &expected);
        }
    }
}

#[test]
fn a_load_is_at_most_1000_kg() {
    for (value, unit, fits) in [
        ("1000", "kg", true),
        ("1000.01", "kg", false),
        ("2204.62", "lb", true),
        ("2204.63", "lb", false),
        ("42949672.96", "kg", false), // wraps to 0 in 32 bits
    ] {
        let file = with(WEIGHT_REPS, "load", json!({ "value": value, "unit": unit }));
        if fits {
            decode(file.to_string().as_bytes()).unwrap();
        } else {
            invalid(&file, "sessions[0].entries[0].sets[1].load.value");
        }
    }
}

#[test]
fn distances_have_one_grammar_and_a_range() {
    let outside = ["0", "0.000", "1000000.001", "1000001", "4294967.296"].map(str::to_owned);
    for value in not_decimals().into_iter().chain(outside) {
        let file = with(DISTANCE, "distanceMetres", json!(value));
        invalid(&file, &path(DISTANCE, "distanceMetres"));
        let file = with("/activities/0", "distanceMetres", json!(value));
        invalid(&file, "activities[0].distanceMetres");
    }
}

#[test]
fn an_rpe_goes_from_1_to_10_in_half_points() {
    let outside = [
        "8.25",
        "10.5",
        "8.4",
        "0",
        "0.5",
        "11",
        "129",
        "429496729.6",
    ];
    for value in not_decimals().into_iter().chain(outside.map(str::to_owned)) {
        let file = with(WEIGHT_REPS, "effort", json!({ "rpe": value }));
        invalid(&file, "sessions[0].entries[0].sets[1].effort.rpe");
    }
    for value in ["1", "1.5", "8.0", "10", "10.0"] {
        let file = with(WEIGHT_REPS, "effort", json!({ "rpe": value }));
        decode(file.to_string().as_bytes()).unwrap();
    }
}

/* Time */

#[test]
fn timestamps_have_one_form() {
    for text in [
        "",
        "zqxMarker",
        "2026-12-01",
        "2026-12-01T07:30:00.000",
        "2026-12-01T07:30:00.000Z",
        "2026-12-01T07:30:00-06:00",
        "2026-12-01T07:30:00.00-06:00",
        "2026-12-01T07:30:00.0000-06:00",
        "2026-12-01T07:30:00,000-06:00",
        "2026-12-01 07:30:00.000-06:00",
        "2026-12-01t07:30:00.000-06:00",
        "2026-12-01T07:30:00.000-0600",
        "2026-12-01T07:30:00.000−06:0",
        "+026-12-01T07:30:00.000-06:00",
        " 2026-12-01T07:30:00.000-06:00",
        "2026-12-01T07:30:00.000-00:00",
        "2025-02-29T07:30:00.000-06:00",
        "1900-02-29T07:30:00.000-06:00",
        "2026-00-01T07:30:00.000-06:00",
        "2026-13-01T07:30:00.000-06:00",
        "2026-12-00T07:30:00.000-06:00",
        "2026-11-31T07:30:00.000-06:00",
        "2026-12-01T24:00:00.000-06:00",
        "2026-12-01T07:60:00.000-06:00",
        "2026-12-31T23:59:60.000+00:00",
        "2026-12-01T07:30:00.000+18:01",
        "2026-12-01T07:30:00.000-18:01",
        "2026-12-01T07:30:00.000+99:00",
        "2026-12-01T07:30:00.000-05:60",
        "0000-01-01T00:00:00.000+00:01",
    ] {
        for (object, field) in [
            ("", "exportedAt"),
            ("/sessions/0", "startedAt"),
            ("/sessions/0", "endedAt"),
            ("/activities/0", "startedAt"),
        ] {
            invalid(&with(object, field, json!(text)), &path(object, field));
        }
    }
}

/** One instant may be written at two offsets, and only the instant counts. */
#[test]
fn a_session_cannot_end_before_it_starts() {
    for text in [
        "2026-12-01T07:29:59.999-06:00",
        "2026-12-01T13:29:59.999+00:00",
        "2026-12-01T08:30:00.000-04:00",
    ] {
        let file = with("/sessions/0", "endedAt", json!(text));
        invalid(&file, "sessions[0].endedAt");
    }
    let file = with(
        "/sessions/0",
        "endedAt",
        json!("2026-12-01T07:00:00.000-07:00"),
    );
    decode(file.to_string().as_bytes()).unwrap();
}

/* Rules across fields */

#[test]
fn a_scheme_must_make_sense() {
    let file = with("/exercises/0/scheme", "minReps", json!(9));
    invalid(&file, "exercises[0].scheme.minReps");
    for zero in ["0", "0.00"] {
        let file = with("/exercises/0/scheme/increment", "value", json!(zero));
        invalid(&file, "exercises[0].scheme.increment.value");
    }
}

#[test]
fn an_activity_must_make_sense() {
    let file = with("/activities/0", "maxHeartRate", json!(150));
    invalid(&file, "activities[0].maxHeartRate");
    let file = with("/activities/0", "movingSeconds", json!(7_201));
    invalid(&file, "activities[0].movingSeconds");
    let file = with("/activities/0", "kind", json!("yoga"));
    invalid(&file, "activities[0].distanceMetres");
    let session = json!("019b0000-0000-7000-8000-000000000501");
    let file = with("/activities/1", "linkedSession", session);
    invalid(&file, "activities[1].linkedSession");
}

#[test]
fn an_entry_id_is_used_once_in_a_session() {
    let id = json!("019b0000-0000-7000-8000-000000000a01");
    let file = with("/sessions/0/entries/2", "id", id);
    invalid(&file, "sessions[0].entries[2].id");
}

/* What decode leaves to the engine, and what is harmless */

#[test]
fn rules_about_the_whole_file_are_not_checked_here() {
    let mut file = golden();
    let exercise = file["exercises"][0].clone();
    file["exercises"].as_array_mut().unwrap().push(exercise);
    let session = file["sessions"][0].clone();
    file["sessions"].as_array_mut().unwrap().push(session);
    let archive = decode(file.to_string().as_bytes()).unwrap();
    assert_eq!(archive.exercises.len(), 9);
    assert_eq!(archive.sessions.len(), 5);

    let mut file = golden();
    file["exercises"] = json!([]);
    decode(file.to_string().as_bytes()).unwrap();

    /* An entry's mode may differ from its exercise's. */
    let file = with("/exercises/0", "mode", json!("reps_only"));
    decode(file.to_string().as_bytes()).unwrap();
}

#[test]
fn the_files_order_is_kept() {
    let mut file = golden();
    file["exercises"].as_array_mut().unwrap().reverse();
    let shuffled = decode(file.to_string().as_bytes()).unwrap();
    let mut sorted = decode(golden().to_string().as_bytes()).unwrap();
    sorted.exercises.reverse();
    assert_eq!(shuffled, sorted);
}

#[test]
fn null_means_not_known() {
    let expected = decode(without("/sessions/0", "endedAt").to_string().as_bytes()).unwrap();
    let file = with("/sessions/0", "endedAt", Value::Null);
    assert_eq!(decode(file.to_string().as_bytes()).unwrap(), expected);
    for (object, field) in [
        ("/exercises/0", "scheme"),
        ("/sessions/0", "note"),
        (WEIGHT_REPS, "effort"),
        ("/activities/0", "maxHeartRate"),
        ("/activities/0", "environment"),
    ] {
        let file = with(object, field, Value::Null);
        let expected = without(object, field);
        assert_eq!(
            decode(file.to_string().as_bytes()).unwrap(),
            decode(expected.to_string().as_bytes()).unwrap()
        );
    }
}

/* Writing */

fn archive_of(sessions: Vec<Session>) -> Archive {
    Archive {
        exported_at: at(0),
        exercises: vec![],
        sessions,
        activities: vec![],
    }
}

fn session(id: u128, started_at: Timestamp) -> Session {
    Session::start(
        SessionId::from_uuid(Uuid::from_u128(id)),
        started_at,
        Source::Manual,
    )
}

#[test]
fn a_timestamp_that_cannot_be_read_back_is_not_written() {
    let year_10000 = 253_402_300_800_000;
    let mut archive = archive_of(vec![]);
    for (ms, offset) in [
        (year_10000, -60),
        (year_10000 - 1, 60),
        (i64::MAX, 0),
        (i64::MIN, 0),
    ] {
        archive.exported_at = Timestamp::new(ms, UtcOffset::from_minutes(offset).unwrap());
        match encode(&archive) {
            Err(ArchiveError::Invalid { path, .. }) => assert_eq!(path, "exportedAt"),
            other => panic!("expected Invalid, got {other:?}"),
        }
    }

    let mut ends_late = session(2, at(0));
    ends_late.finish(at(year_10000)).unwrap();
    let archive = archive_of(vec![ends_late, session(1, at(0))]);
    match encode(&archive) {
        Err(ArchiveError::Invalid { path, .. }) => {
            assert_eq!(path, "sessions[1].endedAt", "counted in the order written");
        }
        other => panic!("expected Invalid, got {other:?}"),
    }
}

#[test]
fn an_archive_too_large_to_read_back_is_not_written() {
    let note = Note::new(&"💪".repeat(Note::MAX_CHARS)).unwrap();
    let many = |count| {
        let sessions = (0..count).map(|id| {
            let mut session = session(id, at(0));
            session.set_note(Some(note.clone()));
            session
        });
        archive_of(sessions.collect())
    };
    /* Each session takes a little over 8,000 bytes. */
    assert_eq!(encode(&many(8_400)), Err(ArchiveError::TooLarge));
    let bytes = encode(&many(7_500)).unwrap();
    assert!(bytes.len() <= MAX_BYTES);
    assert!(decode(&bytes).is_ok());
}
