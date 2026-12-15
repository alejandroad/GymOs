/*! The published JSON Schema, generated from the DTOs. */

use schemars::Schema;
use schemars::generate::SchemaSettings;
use schemars::transform::RecursiveTransform;

use crate::dto::ArchiveDto;

/**
 * The JSON Schema of the format, pretty-printed, with a final line break.
 * `docs/archive/v1.schema.json` is this text.
 */
pub fn schema() -> String {
    let mut schema = SchemaSettings::draft2020_12()
        /* `"format": "int64"` is how this crate holds a number, not a rule. */
        .with_transform(RecursiveTransform(|schema: &mut Schema| {
            schema.remove("format");
        }))
        .into_generator()
        .into_root_schema_for::<ArchiveDto>()
        .to_value();
    /* Another crate in the build can turn on `preserve_order` for everyone. */
    schema.sort_all_objects();
    format!("{schema:#}\n")
}
