/*! The `activities` table: runs, rides and other activities (DD-14). */

use gymos_domain::{
    Activity, ActivityDetails, ActivityId, ActivityKind, Distance, ElapsedTime, ElevationGain,
    Energy, HeartRate, Name, Note, PerceivedEffort, SessionId, Timestamp,
};
use gymos_engine::RepoError;
use rusqlite::{Connection, OptionalExtension, Row, params};

use super::{Invalid, SCHEMA_VERSION, blob, codes, name, note, nullable, timestamp, uuid};
use crate::error::{IntoRepo, corrupt};

const TABLE: &str = "activities";

/** Inserts or replaces an activity, reviving it if it was tombstoned. */
pub(crate) fn save_activity(conn: &Connection, activity: &Activity) -> Result<(), RepoError> {
    let details = activity.details();
    let (source, format, version) = codes::source_code(activity.source());
    conn.prepare_cached(
        "INSERT INTO activities (id, kind, started_utc_ms, started_offset_min, elapsed_s,
             title, environment, linked_session_id, moving_s, distance_mm, elevation_gain_m,
             average_hr_bpm, max_hr_bpm, energy_kcal, effort, note, source_kind,
             import_format, importer_version, deleted, schema_version)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17,
             ?18, ?19, 0, ?20)
         ON CONFLICT (id) DO UPDATE SET
             kind = excluded.kind,
             started_utc_ms = excluded.started_utc_ms,
             started_offset_min = excluded.started_offset_min,
             elapsed_s = excluded.elapsed_s,
             title = excluded.title,
             environment = excluded.environment,
             linked_session_id = excluded.linked_session_id,
             moving_s = excluded.moving_s,
             distance_mm = excluded.distance_mm,
             elevation_gain_m = excluded.elevation_gain_m,
             average_hr_bpm = excluded.average_hr_bpm,
             max_hr_bpm = excluded.max_hr_bpm,
             energy_kcal = excluded.energy_kcal,
             effort = excluded.effort,
             note = excluded.note,
             source_kind = excluded.source_kind,
             import_format = excluded.import_format,
             importer_version = excluded.importer_version,
             deleted = 0,
             schema_version = excluded.schema_version",
    )
    .repo()?
    .execute(params![
        blob(activity.id().as_uuid()),
        codes::activity_kind_code(activity.kind()),
        activity.started_at().unix_millis(),
        activity.started_at().offset().minutes(),
        activity.elapsed().seconds(),
        details.title.as_ref().map(Name::as_str),
        details.environment.map(codes::environment_code),
        details.linked_session.map(|s| blob(s.as_uuid())),
        details.moving.map(ElapsedTime::seconds),
        details.distance.map(Distance::millimetres),
        details.elevation_gain.map(ElevationGain::metres),
        details.average_heart_rate.map(HeartRate::bpm),
        details.max_heart_rate.map(HeartRate::bpm),
        details.energy.map(Energy::kcal),
        details.effort.map(PerceivedEffort::get),
        details.note.as_ref().map(Note::as_str),
        source,
        format,
        version,
        SCHEMA_VERSION,
    ])
    .repo()?;
    Ok(())
}

/** Tombstones an activity (C-4): the row stays on disk for sync. */
pub(crate) fn delete_activity(conn: &Connection, id: ActivityId) -> Result<(), RepoError> {
    conn.prepare_cached("UPDATE activities SET deleted = 1 WHERE id = ?1 AND deleted = 0")
        .repo()?
        .execute([blob(id.as_uuid())])
        .repo()?;
    Ok(())
}

/** The columns [`Raw::read`] expects, in order. */
macro_rules! select {
    ($rest:literal) => {
        concat!(
            "SELECT id, kind, started_utc_ms, started_offset_min, elapsed_s, title, environment,
                 linked_session_id, moving_s, distance_mm, elevation_gain_m, average_hr_bpm,
                 max_hr_bpm, energy_kcal, effort, note, source_kind, import_format,
                 importer_version
             FROM activities WHERE deleted = 0 AND ",
            $rest
        )
    };
}

/** Loads a live activity. */
pub(crate) fn load_activity(
    conn: &Connection,
    id: ActivityId,
) -> Result<Option<Activity>, RepoError> {
    conn.prepare_cached(select!("id = ?1"))
        .repo()?
        .query_row([blob(id.as_uuid())], Raw::read)
        .optional()
        .repo()?
        .map(Raw::into_activity)
        .transpose()
}

/** Every live activity, by ID, which only keeps reads repeatable. */
pub(crate) fn list_activities(conn: &Connection) -> Result<Vec<Activity>, RepoError> {
    let mut statement = conn.prepare_cached(select!("TRUE ORDER BY id")).repo()?;
    let mut activities = Vec::new();
    for raw in statement.query_map([], Raw::read).repo()? {
        activities.push(raw.repo()?.into_activity()?);
    }
    Ok(activities)
}

/** Whether this activity is stored as a tombstone (C-4). */
pub(crate) fn activity_was_deleted(conn: &Connection, id: ActivityId) -> Result<bool, RepoError> {
    conn.prepare_cached("SELECT 1 FROM activities WHERE id = ?1 AND deleted = 1")
        .repo()?
        .exists([blob(id.as_uuid())])
        .repo()
}

/** The newest activities of one kind. */
const NEWEST: &str = select!("kind = ?1 ORDER BY started_utc_ms DESC, id DESC LIMIT ?2");

/** A later page: strictly after the cursor `(?2, ?3)` in newest-first order. */
const BEFORE: &str = select!(
    "kind = ?1 AND (started_utc_ms, id) < (?2, ?3)
     ORDER BY started_utc_ms DESC, id DESC LIMIT ?4"
);

/** One page of live activities of one kind, newest first (keyset pagination). */
pub(crate) fn activities_page(
    conn: &Connection,
    kind: ActivityKind,
    before: Option<(Timestamp, ActivityId)>,
    limit: u16,
) -> Result<Vec<Activity>, RepoError> {
    let kind = codes::activity_kind_code(kind);
    let mut page = Vec::new();
    match before {
        None => {
            let mut statement = conn.prepare_cached(NEWEST).repo()?;
            for raw in statement
                .query_map(params![kind, limit], Raw::read)
                .repo()?
            {
                page.push(raw.repo()?.into_activity()?);
            }
        }
        Some((at, id)) => {
            let mut statement = conn.prepare_cached(BEFORE).repo()?;
            let cursor = params![kind, at.unix_millis(), blob(id.as_uuid()), limit];
            for raw in statement.query_map(cursor, Raw::read).repo()? {
                page.push(raw.repo()?.into_activity()?);
            }
        }
    }
    Ok(page)
}

/** The columns of one row, before validation. */
struct Raw {
    id: Vec<u8>,
    kind: String,
    started_utc_ms: i64,
    started_offset_min: i64,
    elapsed_s: i64,
    title: Option<String>,
    environment: Option<String>,
    linked_session: Option<Vec<u8>>,
    moving_s: Option<i64>,
    distance_mm: Option<i64>,
    elevation_gain_m: Option<i64>,
    average_hr_bpm: Option<i64>,
    max_hr_bpm: Option<i64>,
    energy_kcal: Option<i64>,
    effort: Option<i64>,
    note: Option<String>,
    source_kind: String,
    import_format: Option<String>,
    importer_version: Option<i64>,
}

impl Raw {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            kind: row.get(1)?,
            started_utc_ms: row.get(2)?,
            started_offset_min: row.get(3)?,
            elapsed_s: row.get(4)?,
            title: row.get(5)?,
            environment: row.get(6)?,
            linked_session: row.get(7)?,
            moving_s: row.get(8)?,
            distance_mm: row.get(9)?,
            elevation_gain_m: row.get(10)?,
            average_hr_bpm: row.get(11)?,
            max_hr_bpm: row.get(12)?,
            energy_kcal: row.get(13)?,
            effort: row.get(14)?,
            note: row.get(15)?,
            source_kind: row.get(16)?,
            import_format: row.get(17)?,
            importer_version: row.get(18)?,
        })
    }

    fn into_activity(self) -> Result<Activity, RepoError> {
        let id = uuid(&self.id)
            .map(ActivityId::from_uuid)
            .ok_or_else(|| corrupt(TABLE, &"<invalid id>", "id"))?;
        let bad = |field| corrupt(TABLE, &id, field);
        let elapsed = |raw: i64| ElapsedTime::new(u32::try_from(raw).ok()?).ok();
        let bpm = |raw: i64| HeartRate::from_bpm(u8::try_from(raw).ok()?).ok();
        let details = ActivityDetails {
            title: nullable(self.title.as_deref(), name).map_err(|Invalid| bad("title"))?,
            environment: nullable(self.environment.as_deref(), codes::environment)
                .map_err(|Invalid| bad("environment"))?,
            linked_session: nullable(self.linked_session.as_deref(), uuid)
                .map_err(|Invalid| bad("linked_session_id"))?
                .map(SessionId::from_uuid),
            moving: nullable(self.moving_s, elapsed).map_err(|Invalid| bad("moving_s"))?,
            distance: nullable(self.distance_mm, |raw| {
                Distance::from_millimetres(u32::try_from(raw).ok()?).ok()
            })
            .map_err(|Invalid| bad("distance_mm"))?,
            elevation_gain: nullable(self.elevation_gain_m, |raw| {
                ElevationGain::from_metres(u32::try_from(raw).ok()?).ok()
            })
            .map_err(|Invalid| bad("elevation_gain_m"))?,
            average_heart_rate: nullable(self.average_hr_bpm, bpm)
                .map_err(|Invalid| bad("average_hr_bpm"))?,
            max_heart_rate: nullable(self.max_hr_bpm, bpm).map_err(|Invalid| bad("max_hr_bpm"))?,
            energy: nullable(self.energy_kcal, |raw| {
                Energy::from_kcal(u32::try_from(raw).ok()?).ok()
            })
            .map_err(|Invalid| bad("energy_kcal"))?,
            effort: nullable(self.effort, |raw| {
                PerceivedEffort::new(u8::try_from(raw).ok()?).ok()
            })
            .map_err(|Invalid| bad("effort"))?,
            note: note(self.note.as_deref()).map_err(|Invalid| bad("note"))?,
        };
        Activity::new(
            id,
            codes::activity_kind(&self.kind).ok_or_else(|| bad("kind"))?,
            timestamp(self.started_utc_ms, self.started_offset_min)
                .ok_or_else(|| bad("started_offset_min"))?,
            elapsed(self.elapsed_s).ok_or_else(|| bad("elapsed_s"))?,
            details,
            codes::source(
                &self.source_kind,
                self.import_format.as_deref(),
                self.importer_version,
            )
            .ok_or_else(|| bad("source"))?,
        )
        .map_err(|_| bad("details, which don't fit together"))
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::ToSql;

    use super::*;
    use crate::open;

    #[test]
    fn pages_walk_the_start_index_without_sorting() {
        let conn = open::memory().unwrap();
        let cursor: &[&dyn ToSql] = &[&"run", &0_i64, &[0_u8; 16], &10_i64];
        for (sql, params) in [
            (NEWEST, &[&"run" as &dyn ToSql, &10_i64][..]),
            (BEFORE, cursor),
        ] {
            let plan = conn
                .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
                .unwrap()
                .query_map(params, |row| row.get::<_, String>(3))
                .unwrap()
                .map(Result::unwrap)
                .collect::<Vec<_>>()
                .join("\n");
            assert!(plan.contains("activities_by_start"), "{plan}");
            assert!(!plan.contains("TEMP B-TREE"), "a sort step: {plan}");
        }
    }
}
