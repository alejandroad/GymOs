/*!
 * The document as `serde` sees it, one module per entity.
 *
 * Fields are declared in the order the spec lists them, which is the order
 * they are written in. Each type converts to and from its domain value;
 * reading takes the [`Path`] it is at, so an error can name the field.
 *
 * Numbers are held wider than the domain holds them, so one that is out of
 * range is an error about that field, not a parse error.
 *
 * Doc comments on the DTOs are the published schema's descriptions. Keep
 * each on one line: `schemars` copies a longer one with its ` * ` margin.
 */

mod activity;
mod codes;
mod exercise;
mod object;
mod session;
mod set;
mod source;
mod text;
mod units;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::path::Path;
use crate::{Archive, ArchiveError, FORMAT, VERSION};
use activity::ActivityDto;
use exercise::ExerciseDto;
pub(crate) use object::Object;
use session::SessionDto;
use text::TimestampDto;

/** Everything logged in GymOs, in one file. Described in docs/archive/README.md. */
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "GymOs archive, version 1")]
pub(crate) struct ArchiveDto {
    /** Always `gymos-archive`. */
    #[schemars(extend("const" = FORMAT))]
    format: String,
    /** The version of this format. */
    #[schemars(extend("const" = VERSION))]
    version: u32,
    /** When the file was written. */
    exported_at: TimestampDto,
    /** Every exercise. */
    exercises: Vec<Object<ExerciseDto>>,
    /** Every session. */
    sessions: Vec<Object<SessionDto>>,
    /** Every activity. */
    activities: Vec<Object<ActivityDto>>,
}

impl ArchiveDto {
    pub(crate) fn from_domain(archive: &Archive) -> Result<Self, ArchiveError> {
        let root = Path::Root;
        Ok(Self {
            format: FORMAT.to_owned(),
            version: VERSION,
            exported_at: TimestampDto::write(archive.exported_at, root.field("exportedAt"))?,
            exercises: sorted(&archive.exercises, |exercise| exercise.id)
                .into_iter()
                .map(|exercise| Object(ExerciseDto::from_domain(exercise)))
                .collect(),
            sessions: each(
                sorted(&archive.sessions, gymos_domain::Session::id),
                root.field("sessions"),
                |session, path| SessionDto::from_domain(session, path).map(Object),
            )?,
            activities: each(
                sorted(&archive.activities, gymos_domain::Activity::id),
                root.field("activities"),
                |activity, path| ActivityDto::from_domain(activity, path).map(Object),
            )?,
        })
    }

    /** The header was checked before the document was parsed. */
    pub(crate) fn into_domain(self) -> Result<Archive, ArchiveError> {
        let root = Path::Root;
        Ok(Archive {
            exported_at: self.exported_at.read(root.field("exportedAt"))?,
            exercises: each(
                self.exercises,
                root.field("exercises"),
                |Object(exercise), path| exercise.into_domain(path),
            )?,
            sessions: each(
                self.sessions,
                root.field("sessions"),
                |Object(session), path| session.into_domain(path),
            )?,
            activities: each(
                self.activities,
                root.field("activities"),
                |Object(activity), path| activity.into_domain(path),
            )?,
        })
    }
}

fn sorted<T, K: Ord>(items: &[T], key: impl Fn(&T) -> K) -> Vec<&T> {
    let mut items: Vec<&T> = items.iter().collect();
    items.sort_by_key(|item| key(item));
    items
}

/** Converts every item of the list at `path`, up to the first error. */
fn each<T, U>(
    items: Vec<T>,
    path: Path<'_>,
    convert: impl Fn(T, Path<'_>) -> Result<U, ArchiveError>,
) -> Result<Vec<U>, ArchiveError> {
    items
        .into_iter()
        .enumerate()
        .map(|(index, item)| convert(item, path.item(index)))
        .collect()
}
