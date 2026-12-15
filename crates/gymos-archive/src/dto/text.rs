/*!
 * IDs, timestamps, names and notes.
 *
 * The domain tidies text on the way in, which is right for someone typing
 * and wrong for a file: GymOs would then hold something the file doesn't
 * say. So text the domain would change is refused here.
 */

use gymos_domain::{Name, Note, TextError, Timestamp, Uuid};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ArchiveError;
use crate::path::Path;
use crate::timestamp::{self, TimestampError};

/** A UUID, in lowercase with hyphens. */
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
#[schemars(rename = "Id")]
pub(super) struct IdDto(
    #[schemars(regex(pattern = "^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"))]
    String,
);

impl IdDto {
    pub(super) fn write(id: Uuid) -> Self {
        Self(id.to_string())
    }

    pub(super) fn read(&self, path: Path<'_>) -> Result<Uuid, ArchiveError> {
        /* The parser also takes capitals, braces and no hyphens. */
        Uuid::try_parse(&self.0)
            .ok()
            .filter(|id| *id.hyphenated().encode_lower(&mut Uuid::encode_buffer()) == *self.0)
            .ok_or_else(|| path.invalid("is not a UUID in lowercase with hyphens"))
    }
}

/** RFC 3339 with milliseconds and the local UTC offset, within ±18:00. UTC is `+00:00`. */
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
#[schemars(rename = "Timestamp")]
pub(super) struct TimestampDto(
    #[schemars(regex(
        pattern = r"^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])T([01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9]\.[0-9]{3}(\+(0[0-9]|1[0-7]):[0-5][0-9]|\+18:00|-00:(0[1-9]|[1-5][0-9])|-(0[1-9]|1[0-7]):[0-5][0-9]|-18:00)$"
    ))]
    String,
);

impl TimestampDto {
    pub(super) fn write(at: Timestamp, path: Path<'_>) -> Result<Self, ArchiveError> {
        timestamp::write(at)
            .map(Self)
            .ok_or_else(|| path.invalid("has a year that can't be written in four digits"))
    }

    pub(super) fn read(&self, path: Path<'_>) -> Result<Timestamp, ArchiveError> {
        timestamp::read(&self.0).map_err(|error| {
            path.invalid(match error {
                TimestampError::Form => {
                    "is not a timestamp in the form YYYY-MM-DDThh:mm:ss.sss±hh:mm"
                }
                TimestampError::Value => "is not a date, time and UTC offset that exist",
            })
        })
    }
}

/** One line of text, with no spaces at either end and no control characters. */
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
#[schemars(rename = "Name")]
pub(super) struct NameDto(
    #[schemars(
        length(min = 1, max = Name::MAX_CHARS),
        regex(pattern = r"^[^\u0000-\u001f\u007f-\u009f]*$")
    )]
    String,
);

impl NameDto {
    pub(super) fn write(name: &Name) -> Self {
        Self(name.as_str().to_owned())
    }

    pub(super) fn read(&self, path: Path<'_>) -> Result<Name, ArchiveError> {
        Name::new(&self.0)
            .map_err(|error| path.invalid(text_reason(error)))
            .and_then(|name| {
                if name.as_str() != self.0 {
                    return Err(path.invalid(UNTIDY));
                }
                Ok(name)
            })
    }
}

/** Text with no spaces at either end. May have line breaks (`\n`) and tabs. */
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
#[schemars(rename = "Note")]
pub(super) struct NoteDto(
    #[schemars(
        length(min = 1, max = Note::MAX_CHARS),
        regex(pattern = r"^[^\u0000-\u0008\u000b-\u001f\u007f-\u009f]*$")
    )]
    String,
);

impl NoteDto {
    pub(super) fn write(note: &Note) -> Self {
        Self(note.as_str().to_owned())
    }

    pub(super) fn read(&self, path: Path<'_>) -> Result<Note, ArchiveError> {
        Note::new(&self.0)
            .map_err(|error| path.invalid(text_reason(error)))
            .and_then(|note| {
                if note.as_str() != self.0 {
                    return Err(path.invalid(UNTIDY));
                }
                Ok(note)
            })
    }
}

const UNTIDY: &str = "has spaces at an end, or a line break other than \\n";

const fn text_reason(error: TextError) -> &'static str {
    match error {
        TextError::Empty => "is empty",
        TextError::TooLong(_) => "is too long",
        TextError::ControlCharacter => "contains a control character",
    }
}
