/*!
 * The DTO boundary (T-7, DD-08): every value round-trips exactly through
 * its DTO and JSON; every domain rejection names its field; hostile or
 * malformed payloads are refused before reaching the engine; and no float
 * crosses IPC.
 */

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: an unexpected success or error is a failed test"
)]

use gymos_desktop::dto::{
    self, EffortDto, LoadDto, NewExerciseDto, NewSet, NewSetDto, SchemeDto, SessionCursorDto,
    SetMetricsDto, SetTypeDto, TimestampDto, TrackingModeDto, WeightUnitDto,
};
use gymos_domain::progression::ProgressionScheme;
use gymos_domain::{Effort, Load, SessionId, SetMetrics, Timestamp};
use gymos_engine::CreateExercise;
use gymos_testkit::strategies;
use proptest::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/** Through JSON and back, as a payload crosses IPC. */
fn through_json<T: Serialize + DeserializeOwned>(value: &T) -> T {
    serde_json::from_value(serde_json::to_value(value).unwrap()).unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn set_metrics_round_trip_in_every_mode(
        metrics in strategies::tracking_mode().prop_flat_map(strategies::set_metrics)
    ) {
        let dto = through_json(&SetMetricsDto::from(metrics));
        prop_assert_eq!(SetMetrics::try_from(dto).unwrap(), metrics);
    }

    #[test]
    fn loads_efforts_and_timestamps_round_trip(
        load in strategies::load(),
        effort in strategies::effort(),
        at in strategies::timestamp(),
    ) {
        prop_assert_eq!(Load::try_from(through_json(&LoadDto::from(load))).unwrap(), load);
        prop_assert_eq!(Effort::try_from(through_json(&EffortDto::from(effort))).unwrap(), effort);
        prop_assert_eq!(Timestamp::try_from(through_json(&TimestampDto::from(at))).unwrap(), at);
    }

    #[test]
    fn schemes_round_trip(scheme in strategies::scheme()) {
        let dto = through_json(&SchemeDto::from(scheme));
        prop_assert_eq!(ProgressionScheme::try_from(dto).unwrap(), scheme);
    }
}

#[test]
fn every_tracking_mode_has_its_own_tag() {
    let tags: Vec<String> = [
        SetMetricsDto::WeightReps {
            load: kg(100),
            reps: 5,
        },
        SetMetricsDto::BodyweightReps { reps: 5 },
        SetMetricsDto::WeightedBodyweight {
            added: kg(20),
            reps: 5,
        },
        SetMetricsDto::AssistedBodyweight {
            assistance: kg(20),
            reps: 5,
        },
        SetMetricsDto::Duration {
            seconds: 60,
            load: None,
        },
        SetMetricsDto::DistanceLoad {
            millimetres: 40_000,
            load: kg(32),
            seconds: None,
        },
        SetMetricsDto::RepsOnly { reps: 5 },
        SetMetricsDto::TimeReps {
            reps: 5,
            seconds: 60,
        },
    ]
    .iter()
    .map(|m| {
        serde_json::to_value(m).unwrap()["mode"]
            .as_str()
            .unwrap()
            .to_owned()
    })
    .collect();
    assert_eq!(
        tags,
        [
            "weightReps",
            "bodyweightReps",
            "weightedBodyweight",
            "assistedBodyweight",
            "duration",
            "distanceLoad",
            "repsOnly",
            "timeReps",
        ]
    );
    assert_eq!(
        serde_json::to_value(SetMetricsDto::WeightReps {
            load: kg(100),
            reps: 5
        })
        .unwrap(),
        json!({ "mode": "weightReps", "load": { "hundredths": 10000, "unit": "kg" }, "reps": 5 })
    );
}

const fn kg(whole: u32) -> LoadDto {
    LoadDto {
        hundredths: whole * 100,
        unit: WeightUnitDto::Kg,
    }
}

fn set(metrics: SetMetricsDto) -> NewSetDto {
    NewSetDto {
        set_type: SetTypeDto::Working,
        metrics,
        effort: None,
        note: None,
    }
}

/** The field a rejected set names. */
fn set_field(dto: NewSetDto) -> String {
    NewSet::try_from(dto).unwrap_err().field().to_owned()
}

#[test]
fn each_domain_rejection_names_its_field() {
    let weight = |load, reps| set(SetMetricsDto::WeightReps { load, reps });
    assert_eq!(set_field(weight(kg(100), 0)), "metrics.reps");
    assert_eq!(set_field(weight(kg(100), 1_001)), "metrics.reps");
    assert_eq!(
        set_field(weight(kg(100), 70_000)),
        "metrics.reps",
        "beyond u16"
    );
    let over = LoadDto {
        hundredths: 100_001,
        unit: WeightUnitDto::Kg,
    };
    assert_eq!(set_field(weight(over, 5)), "metrics.load");
    let over_lb = LoadDto {
        hundredths: 220_463,
        unit: WeightUnitDto::Lb,
    };
    assert_eq!(set_field(weight(over_lb, 5)), "metrics.load");
    let rpe = |half_points| NewSetDto {
        effort: Some(EffortDto::Rpe { half_points }),
        ..weight(kg(100), 5)
    };
    assert_eq!(set_field(rpe(21)), "effort.halfPoints");
    assert_eq!(set_field(rpe(1)), "effort.halfPoints");
    assert_eq!(set_field(rpe(300)), "effort.halfPoints", "beyond u8");
    let rir = NewSetDto {
        effort: Some(EffortDto::Rir { reps: 11 }),
        ..weight(kg(100), 5)
    };
    assert_eq!(set_field(rir), "effort.reps");
    let plank = |seconds| {
        set(SetMetricsDto::Duration {
            seconds,
            load: None,
        })
    };
    assert_eq!(set_field(plank(0)), "metrics.seconds");
    assert_eq!(set_field(plank(86_401)), "metrics.seconds");
    let carry = set(SetMetricsDto::DistanceLoad {
        millimetres: 0,
        load: kg(32),
        seconds: None,
    });
    assert_eq!(set_field(carry), "metrics.millimetres");
    let dip = set(SetMetricsDto::WeightedBodyweight {
        added: over,
        reps: 5,
    });
    assert_eq!(set_field(dip), "metrics.added");
    let escape = NewSetDto {
        note: Some("hi \u{1b}[31mred".to_owned()),
        ..weight(kg(100), 5)
    };
    assert_eq!(set_field(escape), "note");
}

fn exercise_field(dto: NewExerciseDto) -> String {
    CreateExercise::try_from(dto)
        .unwrap_err()
        .field()
        .to_owned()
}

#[test]
fn exercise_names_and_schemes_are_checked() {
    let named = |name: &str| NewExerciseDto {
        name: name.to_owned(),
        mode: TrackingModeDto::WeightReps,
        scheme: None,
    };
    assert_eq!(exercise_field(named("")), "name");
    assert_eq!(exercise_field(named("   ")), "name");
    assert_eq!(exercise_field(named("Push\nA")), "name");
    assert_eq!(
        exercise_field(named(&"x".repeat(100_000))),
        "name",
        "very long"
    );
    assert!(CreateExercise::try_from(named("  Bench Press  ")).is_ok());

    let schemed = |min_reps, max_reps, increment| NewExerciseDto {
        scheme: Some(SchemeDto {
            min_reps,
            max_reps,
            increment,
        }),
        ..named("Bench Press")
    };
    assert_eq!(exercise_field(schemed(0, 8, kg(2))), "scheme.minReps");
    assert_eq!(exercise_field(schemed(6, 70_000, kg(2))), "scheme.maxReps");
    assert_eq!(
        exercise_field(schemed(8, 6, kg(2))),
        "scheme.maxReps",
        "inverted"
    );
    assert_eq!(exercise_field(schemed(6, 8, kg(0))), "scheme.increment");
    let heavy = LoadDto {
        hundredths: 100_001,
        unit: WeightUnitDto::Kg,
    };
    assert_eq!(exercise_field(schemed(6, 8, heavy)), "scheme.increment");
}

fn cursor_field(started_at: TimestampDto, id: &str) -> String {
    let cursor = SessionCursorDto {
        started_at,
        id: id.to_owned(),
    };
    <(Timestamp, SessionId)>::try_from(cursor)
        .unwrap_err()
        .field()
        .to_owned()
}

#[test]
fn cursors_check_the_offset_the_safe_integer_range_and_the_id() {
    let id = SessionId::from_uuid(gymos_domain::Uuid::from_u128(1)).to_string();
    let at = |utc_ms, offset_min| TimestampDto { utc_ms, offset_min };
    assert_eq!(cursor_field(at(0, 18 * 60 + 1), &id), "startedAt.offsetMin");
    assert_eq!(cursor_field(at(0, -100_000), &id), "startedAt.offsetMin");
    assert_eq!(cursor_field(at(1 << 53, 0), &id), "startedAt.utcMs");
    assert_eq!(cursor_field(at(-(1 << 53), 0), &id), "startedAt.utcMs");
    assert_eq!(cursor_field(at(0, 0), "not-a-uuid"), "id");
    let max_safe = (1_i64 << 53) - 1;
    let ok = SessionCursorDto {
        started_at: at(max_safe, -1_080),
        id,
    };
    assert!(<(Timestamp, SessionId)>::try_from(ok).is_ok());
}

#[test]
fn malformed_ids_are_rejected_at_their_argument() {
    assert_eq!(dto::command_id("").unwrap_err().field(), "commandId");
    assert_eq!(dto::command_id("123").unwrap_err().field(), "commandId");
    let long = "0".repeat(1_000_000);
    assert_eq!(
        dto::session_id(&long, "session").unwrap_err().field(),
        "session"
    );
    assert_eq!(
        dto::entry_id("{oops}", "entry").unwrap_err().field(),
        "entry"
    );
    let canonical = "01936a8e-7b5c-7d4e-8f00-0123456789ab";
    assert_eq!(
        dto::exercise_id(canonical, "exercise").unwrap().to_string(),
        canonical
    );
}

#[test]
fn page_limits_stay_between_one_and_the_maximum() {
    assert_eq!(dto::page_limit(1), Ok(1));
    assert_eq!(dto::page_limit(u32::from(dto::MAX_PAGE)), Ok(dto::MAX_PAGE));
    for bad in [0, u32::from(dto::MAX_PAGE) + 1, 70_000, u32::MAX] {
        assert_eq!(dto::page_limit(bad).unwrap_err().field(), "limit");
    }
}

/** A payload Tauri's deserializer must refuse before any command runs. */
fn refused<T: DeserializeOwned + std::fmt::Debug>(payload: Value) {
    let shown = payload.to_string();
    let parsed = serde_json::from_value::<T>(payload);
    assert!(parsed.is_err(), "accepted {shown}: {parsed:?}");
}

#[test]
fn hostile_payloads_are_refused_by_their_shape() {
    let load = json!({ "hundredths": 10000, "unit": "kg" });
    /* Unknown tags and units. */
    refused::<SetMetricsDto>(json!({ "mode": "telekinesis", "reps": 5 }));
    refused::<SetMetricsDto>(json!({ "reps": 5 }));
    refused::<LoadDto>(json!({ "hundredths": 10000, "unit": "stone" }));
    refused::<EffortDto>(json!({ "scale": "vibes", "halfPoints": 17 }));
    /* Wrong types. */
    refused::<SetMetricsDto>(json!({ "mode": "weightReps", "load": load, "reps": "5" }));
    refused::<SetMetricsDto>(json!({ "mode": "weightReps", "load": load, "reps": 5.5 }));
    refused::<SetMetricsDto>(json!({ "mode": "weightReps", "load": load, "reps": -1 }));
    refused::<SetMetricsDto>(json!({ "mode": "weightReps", "load": "100kg", "reps": 5 }));
    refused::<NewSetDto>(json!(null));
    refused::<NewSetDto>(json!([1, 2, 3]));
    /* Huge numbers. */
    refused::<LoadDto>(json!({ "hundredths": 1e300, "unit": "kg" }));
    refused::<LoadDto>(json!({ "hundredths": u64::MAX, "unit": "kg" }));
    refused::<TimestampDto>(json!({ "utcMs": 1e300, "offsetMin": 0 }));
    /* Extra or missing fields. */
    refused::<LoadDto>(json!({ "hundredths": 10000, "unit": "kg", "admin": true }));
    refused::<SetMetricsDto>(json!({ "mode": "weightReps", "load": load, "reps": 5, "x": 1 }));
    refused::<NewSetDto>(json!({
        "setType": "working",
        "metrics": { "mode": "weightReps", "load": load, "reps": 5 },
        "effort": null,
        "note": null,
        "__proto__": { "polluted": true },
    }));
    refused::<NewExerciseDto>(json!({ "mode": "weightReps", "scheme": null }));
    /* snake_case is not the wire format. */
    refused::<NewSetDto>(json!({
        "set_type": "working",
        "metrics": { "mode": "weightReps", "load": load, "reps": 5 },
    }));
}

#[test]
fn well_formed_payloads_are_accepted_with_null_or_missing_optionals() {
    let load = json!({ "hundredths": 10250, "unit": "kg" });
    let full: NewSetDto = serde_json::from_value(json!({
        "setType": "topSet",
        "metrics": { "mode": "weightReps", "load": load, "reps": 6 },
        "effort": { "scale": "rpe", "halfPoints": 17 },
        "note": "felt strong",
    }))
    .unwrap();
    let parsed = NewSet::try_from(full).unwrap();
    assert_eq!(
        parsed.metrics,
        SetMetrics::WeightReps {
            load: Load::new(10_250, gymos_domain::WeightUnit::Kilograms).unwrap(),
            reps: gymos_domain::Reps::new(6).unwrap(),
        }
    );
    let bare: NewSetDto = serde_json::from_value(json!({
        "setType": "working",
        "metrics": { "mode": "weightReps", "load": load, "reps": 6 },
        "effort": null,
    }))
    .unwrap();
    assert_eq!((bare.effort, bare.note), (None, None));
}

/** Every JSON number in `value`, by path. */
fn numbers(value: &Value, path: &str, out: &mut Vec<(String, serde_json::Number)>) {
    match value {
        Value::Number(n) => out.push((path.to_owned(), n.clone())),
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                numbers(item, &format!("{path}[{i}]"), out);
            }
        }
        Value::Object(fields) => {
            for (key, item) in fields {
                numbers(item, &format!("{path}.{key}"), out);
            }
        }
        Value::Null | Value::Bool(_) | Value::String(_) => {}
    }
}

#[test]
fn no_float_and_no_unsafe_integer_crosses_ipc() {
    /* Every DTO source file: no float type anywhere. */
    let sources = [
        include_str!("../src/dto.rs"),
        include_str!("../src/dto/exercise.rs"),
        include_str!("../src/dto/ids.rs"),
        include_str!("../src/dto/session.rs"),
        include_str!("../src/dto/sets.rs"),
        include_str!("../src/dto/time.rs"),
        include_str!("../src/dto/units.rs"),
        include_str!("../src/dto/verdict.rs"),
        include_str!("../src/error.rs"),
        include_str!("../src/state.rs"),
    ];
    for source in sources {
        for word in source.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
            assert!(word != "f32" && word != "f64", "a float type in a DTO file");
        }
    }

    /* A rich payload on the wire: every number an exact, safe integer. */
    let mut found = Vec::new();
    let payload = json!([
        serde_json::to_value(SetMetricsDto::DistanceLoad {
            millimetres: 1_000_000_000,
            load: LoadDto {
                hundredths: 220_462,
                unit: WeightUnitDto::Lb
            },
            seconds: Some(86_400),
        })
        .unwrap(),
        serde_json::to_value(TimestampDto::from(Timestamp::new(
            1_795_440_600_000,
            gymos_domain::UtcOffset::from_minutes(-360).unwrap(),
        )))
        .unwrap(),
    ]);
    numbers(&payload, "$", &mut found);
    assert_eq!(
        found.len(),
        5,
        "millimetres, hundredths, seconds, utcMs, offsetMin"
    );
    for (path, n) in found {
        assert!(n.is_i64() || n.is_u64(), "{path} is a float: {n}");
        let safe = n.as_i64().is_some_and(|v| v.unsigned_abs() < 1 << 53);
        assert!(safe, "{path} is beyond 2^53: {n}");
    }
}
