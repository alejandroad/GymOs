/*!
 * The `sessions` table, and saving or loading a whole session aggregate
 * with its entries and sets (S-3).
 */

use std::collections::BTreeSet;

use gymos_domain::{
    ExerciseId, Name, Note, Session, SessionExercise, SessionId, TemplateId, Timestamp,
};
use gymos_engine::{RepoError, SessionHeader, SessionSummary};
use rusqlite::{Connection, OptionalExtension, Params, Row, params};

use super::entry::{load_entries, save_entry};
use super::exercise::exercise_id;
use super::{
    Invalid, SCHEMA_VERSION, blob, codes, flag, name, note, nullable, optional_timestamp,
    timestamp, uuid,
};
use crate::error::{IntoRepo, corrupt};

const TABLE: &str = "sessions";

/**
 * Writes a whole session in one pass (S-3): the session row, then every
 * entry and set by position. Children of this session that are not in
 * `session` end up tombstoned: everything is tombstoned first and each
 * row written is revived, which inside one transaction is the same as
 * tombstoning only what is missing.
 *
 * IDs are global, so the store refuses (as `Backend`, rolling the write
 * back) what it can't save without losing data: a set ID used twice in the
 * session, or an entry or set ID that belongs to another session. Neither
 * can come from the engine, whose IDs are fresh; this guards imports and
 * sync.
 */
pub(crate) fn save_session(conn: &Connection, session: &Session) -> Result<(), RepoError> {
    let mut set_ids = BTreeSet::new();
    for set in session.exercises().iter().flat_map(SessionExercise::sets) {
        if !set_ids.insert(set.id) {
            return Err(RepoError::Backend(format!(
                "session {}: set {} appears twice",
                session.id(),
                set.id
            )));
        }
    }
    save_row(conn, session)?;
    tombstone_children(conn, session.id())?;
    for (position, entry) in (0_i64..).zip(session.exercises()) {
        save_entry(conn, session.id(), position, entry)?;
    }
    Ok(())
}

/**
 * Tombstones a session with its entries and sets (C-4). The rows stay on
 * disk: sync needs them (DD-04).
 */
pub(crate) fn delete_session(conn: &Connection, id: SessionId) -> Result<(), RepoError> {
    tombstone_children(conn, id)?;
    conn.prepare_cached("UPDATE sessions SET deleted = 1 WHERE id = ?1 AND deleted = 0")
        .repo()?
        .execute([blob(id.as_uuid())])
        .repo()?;
    Ok(())
}

/** Whether this session is stored as a tombstone (C-4). */
pub(crate) fn session_was_deleted(conn: &Connection, id: SessionId) -> Result<bool, RepoError> {
    conn.prepare_cached("SELECT 1 FROM sessions WHERE id = ?1 AND deleted = 1")
        .repo()?
        .exists([blob(id.as_uuid())])
        .repo()
}

/** Tombstones every live entry and set of a session. */
fn tombstone_children(conn: &Connection, id: SessionId) -> Result<(), RepoError> {
    let id = blob(id.as_uuid());
    conn.prepare_cached(
        "UPDATE sets SET deleted = 1
         WHERE deleted = 0
           AND entry_id IN (SELECT id FROM session_entries WHERE session_id = ?1)",
    )
    .repo()?
    .execute([id])
    .repo()?;
    conn.prepare_cached(
        "UPDATE session_entries SET deleted = 1 WHERE session_id = ?1 AND deleted = 0",
    )
    .repo()?
    .execute([id])
    .repo()?;
    Ok(())
}

fn save_row(conn: &Connection, session: &Session) -> Result<(), RepoError> {
    let (kind, format, version) = codes::source_code(session.source());
    let ended = session.ended_at();
    conn.prepare_cached(
        "INSERT INTO sessions (id, started_utc_ms, started_offset_min, ended_utc_ms,
             ended_offset_min, title, note, template_id, deload, source_kind,
             import_format, importer_version, deleted, schema_version)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0, ?13)
         ON CONFLICT (id) DO UPDATE SET
             started_utc_ms = excluded.started_utc_ms,
             started_offset_min = excluded.started_offset_min,
             ended_utc_ms = excluded.ended_utc_ms,
             ended_offset_min = excluded.ended_offset_min,
             title = excluded.title,
             note = excluded.note,
             template_id = excluded.template_id,
             deload = excluded.deload,
             source_kind = excluded.source_kind,
             import_format = excluded.import_format,
             importer_version = excluded.importer_version,
             deleted = 0,
             schema_version = excluded.schema_version",
    )
    .repo()?
    .execute(params![
        blob(session.id().as_uuid()),
        session.started_at().unix_millis(),
        session.started_at().offset().minutes(),
        ended.map(Timestamp::unix_millis),
        ended.map(|t| t.offset().minutes()),
        session.title().map(Name::as_str),
        session.note().map(Note::as_str),
        session.template().map(|t| blob(t.as_uuid())),
        session.is_deload(),
        kind,
        format,
        version,
        SCHEMA_VERSION,
    ])
    .repo()?;
    Ok(())
}

/** Loads a live session with its live entries and sets. */
pub(crate) fn load_session(conn: &Connection, id: SessionId) -> Result<Option<Session>, RepoError> {
    let raw = conn
        .prepare_cached(
            "SELECT id, started_utc_ms, started_offset_min, ended_utc_ms, ended_offset_min,
                    template_id, deload, title, note, source_kind, import_format,
                    importer_version
             FROM sessions WHERE id = ?1 AND deleted = 0",
        )
        .repo()?
        .query_row([blob(id.as_uuid())], Raw::read)
        .optional()
        .repo()?;
    let Some(raw) = raw else {
        return Ok(None);
    };
    let header = raw.header.into_header()?;
    let bad = |field| corrupt(TABLE, &id, field);
    let mut session = Session::start(
        id,
        header.started_at,
        codes::source(
            &raw.source_kind,
            raw.import_format.as_deref(),
            raw.importer_version,
        )
        .ok_or_else(|| bad("source"))?,
    );
    session.set_template(header.template);
    session.set_deload(header.deload);
    session.set_title(match raw.title.as_deref() {
        None => None,
        Some(title) => Some(name(title).ok_or_else(|| bad("title"))?),
    });
    session.set_note(note(raw.note.as_deref()).map_err(|Invalid| bad("note"))?);
    session
        .set_exercises(load_entries(conn, id)?)
        .map_err(|_| bad("entry, which appears twice"))?;
    if let Some(ended_at) = header.ended_at {
        session
            .finish(ended_at)
            .map_err(|_| bad("ended_utc_ms, which is before the start"))?;
    }
    Ok(Some(session))
}

/**
 * The sessions with a live entry for `?1`. `IN` reads that exercise's entries
 * once through `session_entries_by_exercise`; an `EXISTS` per session would
 * walk them again for every session (R-2's budget: 195 ms on ten years).
 */
const SESSIONS_CONTAINING: &str =
    "SELECT s.id, s.started_utc_ms, s.started_offset_min, s.ended_utc_ms,
            s.ended_offset_min, s.template_id, s.deload
     FROM sessions AS s
     WHERE s.deleted = 0
       AND s.id IN (SELECT e.session_id FROM session_entries AS e
                    WHERE e.exercise_id = ?1 AND e.deleted = 0)
     ORDER BY s.started_utc_ms, s.id";

/**
 * Every live session with a live entry for `exercise`, oldest first. The
 * store applies no business rule here (PROMPT-3 §6.1): unfinished and
 * deload sessions are listed too.
 */
pub(crate) fn sessions_containing(
    conn: &Connection,
    exercise: ExerciseId,
) -> Result<Vec<SessionHeader>, RepoError> {
    let mut statement = conn.prepare_cached(SESSIONS_CONTAINING).repo()?;
    let rows = statement
        .query_map([blob(exercise.as_uuid())], RawHeader::read)
        .repo()?;
    let mut headers = Vec::new();
    for raw in rows {
        headers.push(raw.repo()?.into_header()?);
    }
    Ok(headers)
}

/** Every live session's header, in no particular order (PROMPT-8 §5.4). */
pub(crate) fn session_headers(conn: &Connection) -> Result<Vec<SessionHeader>, RepoError> {
    let mut statement = conn
        .prepare_cached(
            "SELECT id, started_utc_ms, started_offset_min, ended_utc_ms,
                    ended_offset_min, template_id, deload
             FROM sessions WHERE deleted = 0",
        )
        .repo()?;
    let mut headers = Vec::new();
    for raw in statement.query_map([], RawHeader::read).repo()? {
        headers.push(raw.repo()?.into_header()?);
    }
    Ok(headers)
}

/** The first page of history: the newest sessions. */
const NEWEST_SESSIONS: &str = "SELECT id, started_utc_ms, started_offset_min, ended_utc_ms,
           ended_offset_min, template_id, deload
    FROM sessions
    WHERE deleted = 0
    ORDER BY started_utc_ms DESC, id DESC
    LIMIT ?1";

/**
 * A later page: strictly after the cursor `(?1, ?2)` in newest-first
 * order. The row-value comparison lets SQLite walk `sessions_by_start`
 * backwards from the cursor instead of counting past earlier pages.
 */
const SESSIONS_BEFORE: &str = "SELECT id, started_utc_ms, started_offset_min, ended_utc_ms,
           ended_offset_min, template_id, deload
    FROM sessions
    WHERE deleted = 0 AND (started_utc_ms, id) < (?1, ?2)
    ORDER BY started_utc_ms DESC, id DESC
    LIMIT ?3";

/**
 * One page of live sessions, newest first by start time (UTC) then ID
 * (keyset pagination, T-6). The cursor's offset is ignored: only the UTC
 * instant orders sessions. No business rule applies: unfinished and deload
 * sessions are listed too.
 */
pub(crate) fn sessions_page(
    conn: &Connection,
    before: Option<(Timestamp, SessionId)>,
    limit: u16,
) -> Result<Vec<SessionHeader>, RepoError> {
    let limit = i64::from(limit);
    let mut headers = Vec::new();
    match before {
        None => {
            let mut statement = conn.prepare_cached(NEWEST_SESSIONS).repo()?;
            for raw in statement.query_map([limit], RawHeader::read).repo()? {
                headers.push(raw.repo()?.into_header()?);
            }
        }
        Some((at, id)) => {
            let mut statement = conn.prepare_cached(SESSIONS_BEFORE).repo()?;
            let rows = statement
                .query_map(
                    params![at.unix_millis(), blob(id.as_uuid()), limit],
                    RawHeader::read,
                )
                .repo()?;
            for raw in rows {
                headers.push(raw.repo()?.into_header()?);
            }
        }
    }
    Ok(headers)
}

/**
 * A query that lists sessions picked by `$picked`, newest first, with one
 * row per live entry (or one row with no entry), so a page is one query
 * however many sessions it has.
 */
macro_rules! summaries {
    ($picked:literal) => {
        concat!(
            "WITH picked AS (
                 SELECT id, started_utc_ms, started_offset_min, ended_utc_ms,
                        ended_offset_min, template_id, deload, title
                 FROM sessions
                 WHERE deleted = 0 ",
            $picked,
            ")
             SELECT p.id, p.started_utc_ms, p.started_offset_min, p.ended_utc_ms,
                    p.ended_offset_min, p.template_id, p.deload, p.title, e.exercise_id,
                    (SELECT COUNT(*) FROM sets AS s WHERE s.entry_id = e.id AND s.deleted = 0)
             FROM picked AS p
             LEFT JOIN session_entries AS e ON e.session_id = p.id AND e.deleted = 0
             ORDER BY p.started_utc_ms DESC, p.id DESC, e.position"
        )
    };
}

/** The same rows as [`NEWEST_SESSIONS`], summarized. */
const NEWEST_SUMMARIES: &str = summaries!("ORDER BY started_utc_ms DESC, id DESC LIMIT ?1");

/** The same rows as [`SESSIONS_BEFORE`], summarized. */
const SUMMARIES_BEFORE: &str = summaries!(
    "AND (started_utc_ms, id) < (?1, ?2)
     ORDER BY started_utc_ms DESC, id DESC LIMIT ?3"
);

/**
 * Every session in progress. It reads each session row once, which an index
 * could avoid: it runs when the start screen opens, and a lifetime of
 * training is a few thousand rows.
 */
const UNFINISHED_SUMMARIES: &str = summaries!("AND ended_utc_ms IS NULL");

/** The page [`sessions_page`] returns, with what a list shows of each. */
pub(crate) fn session_summaries(
    conn: &Connection,
    before: Option<(Timestamp, SessionId)>,
    limit: u16,
) -> Result<Vec<SessionSummary>, RepoError> {
    let limit = i64::from(limit);
    match before {
        None => summarize(conn, NEWEST_SUMMARIES, params![limit]),
        Some((at, id)) => summarize(
            conn,
            SUMMARIES_BEFORE,
            params![at.unix_millis(), blob(id.as_uuid()), limit],
        ),
    }
}

/** Every live session without an end time, newest first. */
pub(crate) fn unfinished_sessions(conn: &Connection) -> Result<Vec<SessionSummary>, RepoError> {
    summarize(conn, UNFINISHED_SUMMARIES, params![])
}

/** Runs a [`summaries`] query and folds its entry rows into sessions. */
fn summarize(
    conn: &Connection,
    sql: &str,
    params: impl Params,
) -> Result<Vec<SessionSummary>, RepoError> {
    let mut summaries: Vec<SessionSummary> = Vec::new();
    let mut statement = conn.prepare_cached(sql).repo()?;
    for raw in statement.query_map(params, RawSummary::read).repo()? {
        let raw = raw.repo()?;
        let header = raw.header.into_header()?;
        let bad = |field| corrupt(TABLE, &header.id, field);
        let exercise = nullable(raw.exercise, |raw| exercise_id(&raw))
            .map_err(|Invalid| bad("entry's exercise_id"))?;
        let sets = usize::try_from(raw.sets).map_err(|_| bad("set count"))?;
        match summaries.last_mut() {
            Some(last) if last.header.id == header.id => {
                last.exercises.extend(exercise);
                last.sets += sets;
            }
            _ => summaries.push(SessionSummary {
                header,
                title: nullable(raw.title.as_deref(), name).map_err(|Invalid| bad("title"))?,
                exercises: exercise.into_iter().collect(),
                sets,
            }),
        }
    }
    Ok(summaries)
}

/** One row of a [`summaries`] query: a session and one of its entries. */
struct RawSummary {
    header: RawHeader,
    title: Option<String>,
    exercise: Option<Vec<u8>>,
    sets: i64,
}

impl RawSummary {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            header: RawHeader::read(row)?,
            title: row.get(7)?,
            exercise: row.get(8)?,
            sets: row.get(9)?,
        })
    }
}

/** The columns a [`SessionHeader`] needs, before validation. */
struct RawHeader {
    id: Vec<u8>,
    started_utc_ms: i64,
    started_offset_min: i64,
    ended_utc_ms: Option<i64>,
    ended_offset_min: Option<i64>,
    template: Option<Vec<u8>>,
    deload: i64,
}

impl RawHeader {
    /** Reads columns 0 to 6. */
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            started_utc_ms: row.get(1)?,
            started_offset_min: row.get(2)?,
            ended_utc_ms: row.get(3)?,
            ended_offset_min: row.get(4)?,
            template: row.get(5)?,
            deload: row.get(6)?,
        })
    }

    fn into_header(self) -> Result<SessionHeader, RepoError> {
        let id = uuid(&self.id)
            .map(SessionId::from_uuid)
            .ok_or_else(|| corrupt(TABLE, &"<invalid id>", "id"))?;
        let bad = |field| corrupt(TABLE, &id, field);
        Ok(SessionHeader {
            id,
            started_at: timestamp(self.started_utc_ms, self.started_offset_min)
                .ok_or_else(|| bad("started_offset_min"))?,
            ended_at: optional_timestamp(self.ended_utc_ms, self.ended_offset_min)
                .map_err(|Invalid| bad("ended_offset_min"))?,
            template: match self.template {
                None => None,
                Some(raw) => Some(
                    uuid(&raw)
                        .map(TemplateId::from_uuid)
                        .ok_or_else(|| bad("template_id"))?,
                ),
            },
            deload: flag(self.deload).ok_or_else(|| bad("deload"))?,
        })
    }
}

/** Every column of a session row, before validation. */
struct Raw {
    header: RawHeader,
    title: Option<String>,
    note: Option<String>,
    source_kind: String,
    import_format: Option<String>,
    importer_version: Option<i64>,
}

impl Raw {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            header: RawHeader::read(row)?,
            title: row.get(7)?,
            note: row.get(8)?,
            source_kind: row.get(9)?,
            import_format: row.get(10)?,
            importer_version: row.get(11)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::ToSql;

    use super::*;
    use crate::open;

    /** SQLite's plan for `sql`, one step per line. */
    fn plan(conn: &Connection, sql: &str, params: &[&dyn ToSql]) -> String {
        let mut statement = conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
        let steps = statement
            .query_map(params, |row| row.get::<_, String>(3))
            .unwrap();
        steps.map(Result::unwrap).collect::<Vec<_>>().join("\n")
    }

    /** The session lookup reads the exercise's entries once, not once per session. */
    #[test]
    fn sessions_with_an_exercise_are_found_through_its_entries() {
        let conn = open::memory().unwrap();
        let mut statement = conn
            .prepare(&format!("EXPLAIN QUERY PLAN {SESSIONS_CONTAINING}"))
            .unwrap();
        let plan = statement
            .query_map([[0_u8; 16]], |row| row.get::<_, String>(3))
            .unwrap()
            .map(Result::unwrap)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(plan.contains("LIST SUBQUERY"), "{plan}");
        assert!(!plan.contains("SCAN s"), "{plan}");
    }

    #[test]
    fn history_pages_walk_the_start_index_without_sorting() {
        let conn = open::memory().unwrap();
        let cursor: &[&dyn ToSql] = &[&0_i64, &[0_u8; 16], &10_i64];
        for (sql, params) in [
            (NEWEST_SESSIONS, &[&10_i64 as &dyn ToSql][..]),
            (SESSIONS_BEFORE, cursor),
        ] {
            let plan = plan(&conn, sql, params);
            assert!(plan.contains("sessions_by_start"), "{plan}");
            assert!(!plan.contains("TEMP B-TREE"), "a sort step: {plan}");
        }
    }

    #[test]
    fn a_page_of_summaries_reads_only_its_own_entries_and_sets() {
        let conn = open::memory().unwrap();
        let cursor: &[&dyn ToSql] = &[&0_i64, &[0_u8; 16], &10_i64];
        for (sql, params) in [
            (NEWEST_SUMMARIES, &[&10_i64 as &dyn ToSql][..]),
            (SUMMARIES_BEFORE, cursor),
        ] {
            let plan = plan(&conn, sql, params);
            for index in [
                "sessions_by_start",
                "session_entries_by_session",
                "sets_by_entry",
            ] {
                assert!(plan.contains(index), "{index} isn't used: {plan}");
            }
        }
    }
}
