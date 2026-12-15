/*! Where a session or activity came from. */

use core::fmt;

use gymos_domain::Source;
use schemars::JsonSchema;
use serde::de::value::{MapAccessDeserializer, StrDeserializer};
use serde::de::{Error, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use super::codes::{Code, ImportFormatDto};
use super::object::Object;
use super::units::whole;
use crate::ArchiveError;
use crate::path::Path;

/** Either the word `manual`, or an import from another app. */
#[derive(Serialize, JsonSchema)]
#[serde(untagged)]
#[schemars(rename = "Source")]
pub(super) enum SourceDto {
    /** Typed into GymOs. */
    Word(Code<WordDto>),
    /** Imported from another app. */
    Import(Object<ImportedDto>),
}

/**
 * Read by hand: a derived untagged enum first copies the value into memory,
 * whatever its size.
 */
impl<'de> Deserialize<'de> for SourceDto {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(SourceVisitor)
    }
}

struct SourceVisitor;

impl<'de> Visitor<'de> for SourceVisitor {
    type Value = SourceDto;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a source")
    }

    fn visit_str<E: Error>(self, word: &str) -> Result<SourceDto, E> {
        Code::deserialize(StrDeserializer::new(word)).map(SourceDto::Word)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<SourceDto, A::Error> {
        Object::deserialize(MapAccessDeserializer::new(map)).map(SourceDto::Import)
    }
}

/** The only source that is a plain word. */
#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(inline)]
pub(super) enum WordDto {
    Manual,
}

/** An import from another app. */
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub(super) struct ImportedDto {
    import: Object<ImportDto>,
}

/** Which app's file was imported, and by which version of the importer. */
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(rename = "Import")]
struct ImportDto {
    /** The kind of file that was read. */
    format: Code<ImportFormatDto>,
    /** The version of GymOs's importer that read it. */
    #[schemars(range(min = u16::MIN, max = u16::MAX))]
    importer_version: i64,
}

impl From<WordDto> for Source {
    fn from(word: WordDto) -> Self {
        match word {
            WordDto::Manual => Self::Manual,
        }
    }
}

impl SourceDto {
    pub(super) fn write(source: Source) -> Self {
        match source {
            Source::Manual => Self::Word(Code::write(WordDto::Manual)),
            Source::Import {
                format,
                importer_version,
            } => Self::Import(Object(ImportedDto {
                import: Object(ImportDto {
                    format: Code::write(format),
                    importer_version: i64::from(importer_version),
                }),
            })),
        }
    }

    pub(super) fn read(self, path: Path<'_>) -> Result<Source, ArchiveError> {
        match self {
            Self::Word(word) => word.read(path),
            Self::Import(Object(ImportedDto {
                import: Object(import),
            })) => {
                let path = path.field("import");
                Ok(Source::Import {
                    format: import.format.read(path.field("format"))?,
                    importer_version: whole(
                        import.importer_version,
                        path.field("importerVersion"),
                        Ok::<u16, ()>,
                    )?,
                })
            }
        }
    }
}
