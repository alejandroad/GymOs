/*!
 * The published schema, `docs/archive/v1.schema.json`, is current.
 *
 * To regenerate it after changing a DTO:
 *
 * ```sh
 * cargo test -p gymos-archive --test schema -- --ignored
 * ```
 */

use std::fs;

use gymos_archive::schema;

const PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../docs/archive/v1.schema.json"
);

/** Rewrites the committed schema. Run with `--ignored`. */
#[test]
#[ignore = "writes docs/archive/v1.schema.json; run explicitly to regenerate"]
fn export_schema() {
    fs::write(PATH, schema()).unwrap();
}

#[test]
fn the_committed_schema_is_current() {
    let committed = fs::read_to_string(PATH).unwrap();
    assert!(
        committed == schema(),
        "docs/archive/v1.schema.json is stale; regenerate it with \
         `cargo test -p gymos-archive --test schema -- --ignored`"
    );
}

/** An object that allowed unknown fields would contradict `decode`. */
#[test]
fn every_object_refuses_unknown_fields() {
    let schema = schema();
    let objects = schema.matches("\"type\": \"object\"").count();
    let closed = schema.matches("\"additionalProperties\": false").count();
    assert!(objects > 0);
    assert_eq!(closed, objects);
}

/** A doc comment over several lines would be published with its margin. */
#[test]
fn every_description_is_one_line() {
    for line in schema().lines() {
        if let Some((_, text)) = line.split_once("\"description\": \"") {
            assert!(!text.starts_with('*') && !text.contains("\\n *"), "{line}");
        }
    }
}
