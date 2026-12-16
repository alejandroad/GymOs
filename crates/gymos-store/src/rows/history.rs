/*!
 * The training history the records read (PROMPT-8 §5.4): every live
 * weight × reps set with its session and exercise, in two statements however
 * long the history is.
 *
 * Only what a record needs crosses: no rating, so a record can never come
 * from how a set felt (R-7).
 */

use gymos_domain::{ExerciseId, LiftSet, Reps, SessionId, SetId};
use gymos_engine::{RepoError, TrainingHistory};
use rusqlite::{Connection, Row};

use super::exercise::exercise_id;
use super::session::{session_headers, sessions_containing};
use super::{blob, codes, load, uuid};
use crate::error::{IntoRepo, corrupt};

const TABLE: &str = "sets";

/**
 * Every weight × reps set of a live entry of a live session. The CROSS JOINs
 * fix the join order: entries in `session_entries_by_session` order, then
 * each entry's sets through `sets_by_entry`, so the rows come out nearly in
 * order instead of through a sort of every set (R-2's budget).
 */
const ALL_SETS: &str = "SELECT e.session_id, e.exercise_id, s.id, s.set_type,
            s.load_hundredths, s.load_unit, s.load_ng, s.reps
     FROM session_entries AS e
     CROSS JOIN sessions AS ss
     CROSS JOIN sets AS s
     WHERE ss.id = e.session_id AND s.entry_id = e.id
       AND e.deleted = 0 AND ss.deleted = 0 AND s.deleted = 0
       AND s.mode = 'weight_reps'
     ORDER BY e.session_id, e.position, s.position";

/** The same, for one exercise: through its entries' index. */
const EXERCISE_SETS: &str = "SELECT e.session_id, e.exercise_id, s.id, s.set_type,
            s.load_hundredths, s.load_unit, s.load_ng, s.reps
     FROM session_entries AS e
     JOIN sessions AS ss ON ss.id = e.session_id AND ss.deleted = 0
     JOIN sets AS s ON s.entry_id = e.id AND s.deleted = 0
     WHERE e.exercise_id = ?1 AND e.deleted = 0 AND s.mode = 'weight_reps'
     ORDER BY e.session_id, e.position, s.position";

/** Reads the history, for one exercise or for all of them. */
pub(crate) fn training_history(
    conn: &Connection,
    exercise: Option<ExerciseId>,
) -> Result<TrainingHistory, RepoError> {
    let (sessions, mut statement) = match exercise {
        None => (
            session_headers(conn)?,
            conn.prepare_cached(ALL_SETS).repo()?,
        ),
        Some(id) => (
            sessions_containing(conn, id)?,
            conn.prepare_cached(EXERCISE_SETS).repo()?,
        ),
    };
    let rows = match exercise {
        None => statement.query_map([], Raw::read).repo()?,
        Some(id) => statement
            .query_map([blob(id.as_uuid())], Raw::read)
            .repo()?,
    };
    let mut sets = Vec::new();
    for raw in rows {
        sets.push(raw.repo()?.into_set()?);
    }
    Ok(TrainingHistory { sessions, sets })
}

/** One row, before validation. */
struct Raw {
    session: Vec<u8>,
    exercise: Vec<u8>,
    id: Vec<u8>,
    set_type: String,
    load_hundredths: Option<i64>,
    load_unit: Option<String>,
    load_ng: Option<i64>,
    reps: Option<i64>,
}

impl Raw {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            session: row.get(0)?,
            exercise: row.get(1)?,
            id: row.get(2)?,
            set_type: row.get(3)?,
            load_hundredths: row.get(4)?,
            load_unit: row.get(5)?,
            load_ng: row.get(6)?,
            reps: row.get(7)?,
        })
    }

    fn into_set(self) -> Result<(SessionId, LiftSet), RepoError> {
        let id = uuid(&self.id)
            .map(SetId::from_uuid)
            .ok_or_else(|| corrupt(TABLE, &"<invalid id>", "id"))?;
        let bad = |field| corrupt(TABLE, &id, field);
        let session = uuid(&self.session)
            .map(SessionId::from_uuid)
            .ok_or_else(|| bad("entry's session_id"))?;
        let exercise = exercise_id(&self.exercise).ok_or_else(|| bad("entry's exercise_id"))?;
        let load = match (
            self.load_hundredths,
            self.load_unit.as_deref(),
            self.load_ng,
        ) {
            (Some(h), Some(u), Some(n)) => load(h, u, n),
            _ => None,
        }
        .ok_or_else(|| bad("load"))?;
        let reps = self
            .reps
            .and_then(|n| Reps::new(u16::try_from(n).ok()?).ok())
            .ok_or_else(|| bad("reps"))?;
        let set_type = codes::set_type(&self.set_type).ok_or_else(|| bad("set_type"))?;
        Ok((
            session,
            LiftSet {
                exercise,
                set: id,
                set_type,
                load,
                reps,
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use gymos_domain::{ExerciseId, SessionId, TrackingMode, Uuid};
    use gymos_testkit::SeqIds;
    use gymos_testkit::{SessionBuilder, at, exercise, kg, working};
    use rusqlite::trace::{TraceEvent, TraceEventCodes};

    use super::*;
    use crate::open;
    use crate::rows::{save_exercise, save_session};

    /** Statements `training_history` runs over a history of `sessions` workouts. */
    fn statements_for(sessions: u128) -> (usize, usize) {
        let mut conn = open::memory().unwrap();
        let ids = SeqIds::new();
        let bench = exercise(
            ExerciseId::from_uuid(Uuid::from_u128(1)),
            "Bench",
            TrackingMode::WeightReps,
        );
        save_exercise(&conn, &bench).unwrap();
        for n in 0..sessions {
            let start = i64::try_from(n).unwrap() * 100_000;
            let session =
                SessionBuilder::new(SessionId::from_uuid(Uuid::from_u128(1_000 + n)), at(start))
                    .entry(
                        gymos_domain::SessionExerciseId::from_uuid(Uuid::from_u128(5_000 + n)),
                        &bench,
                        vec![working(kg(100, 0), 5); 3],
                    )
                    .finished_at(at(start + 1_000))
                    .build(&ids);
            save_session(&conn, &session).unwrap();
        }
        let count = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&count);
        conn.trace_v2(
            TraceEventCodes::SQLITE_TRACE_STMT,
            Some(move |event: TraceEvent<'_>| {
                if matches!(event, TraceEvent::Stmt(..)) {
                    counter.fetch_add(1, Ordering::Relaxed);
                }
            }),
        )
        .unwrap();
        let all = training_history(&conn, None).unwrap();
        assert_eq!(all.sets.len(), usize::try_from(sessions * 3).unwrap());
        let for_all = count.swap(0, Ordering::Relaxed);
        training_history(&conn, Some(bench.id)).unwrap();
        (for_all, count.load(Ordering::Relaxed))
    }

    #[test]
    fn one_exercise_is_read_through_its_index() {
        let conn = open::memory().unwrap();
        let mut statement = conn
            .prepare(&format!("EXPLAIN QUERY PLAN {EXERCISE_SETS}"))
            .unwrap();
        let plan = statement
            .query_map([[0_u8; 16]], |row| row.get::<_, String>(3))
            .unwrap()
            .map(Result::unwrap)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(plan.contains("session_entries_by_exercise"), "{plan}");
        assert!(plan.contains("sets_by_entry"), "{plan}");
    }

    #[test]
    fn the_whole_history_needs_no_sort_of_every_set() {
        let conn = open::memory().unwrap();
        let mut statement = conn
            .prepare(&format!("EXPLAIN QUERY PLAN {ALL_SETS}"))
            .unwrap();
        let plan = statement
            .query_map([], |row| row.get::<_, String>(3))
            .unwrap()
            .map(Result::unwrap)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(plan.contains("session_entries_by_session"), "{plan}");
        assert!(plan.contains("sets_by_entry"), "{plan}");
        assert!(!plan.contains("TEMP B-TREE FOR ORDER BY"), "{plan}");
    }

    #[test]
    fn the_history_takes_a_fixed_number_of_statements() {
        let small = statements_for(1);
        let large = statements_for(60);
        assert_eq!(small, large, "statements must not grow with the history");
        assert_eq!(small, (2, 2));
    }
}
