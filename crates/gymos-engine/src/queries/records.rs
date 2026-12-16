/*!
 * Records and medals, computed on read (PROMPT-8 R-2, §5.4).
 *
 * Every query reads the history in a fixed number of statements
 * ([`ReadTx::training_history`], [`ReadTx::activities`]) and ranks it with
 * the domain's rules. Nothing is stored, so a record can never be stale: an
 * edit, a deletion, a backdated workout, an import or a new
 * `RECORDS_VERSION` is right on the next read.
 *
 * - **The board counts finished sessions only.** A session in progress
 *   shows what it *would* earn now, through [`medals_of_sessions`] and the
 *   entry guide, and its medals aren't settled.
 * - **Deleted data never counts:** the store doesn't return it.
 * - **Views carry what explains them**: each attempt comes with the set or
 *   run behind it, so the UI writes "100 kg × 8" and "5.02 km in 24:30"
 *   without another read.
 */

use std::collections::BTreeMap;

use gymos_domain::{
    Activity, ActivityId, ActivityKind, Attempt, AttemptSource, Award, Category, Distance,
    ElapsedTime, Exercise, ExerciseId, Honour, LiftSession, LiftSet, Load, Medal, RECORDS_VERSION,
    RecordKind, Reps, SessionId, SetId, Subject, Timestamp, honours, lift_categories,
    overall_categories, run_categories,
};

use crate::error::EngineError;
use crate::ports::{ReadTx, TrainingHistory};

/** What did an attempt, in enough detail to explain it. */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feat {
    /** One set. */
    Set {
        /** The session it was logged in. */
        session: SessionId,
        /** The set. */
        set: SetId,
        /** The exercise. */
        exercise: ExerciseId,
        /** The load, as entered. */
        load: Load,
        /** The reps done. */
        reps: Reps,
    },
    /** A whole session, or one exercise's sets in it. */
    Session(SessionId),
    /** A run. */
    Run {
        /** The run. */
        activity: ActivityId,
        /** Its real distance, if recorded. */
        distance: Option<Distance>,
        /** Its full elapsed time: what fastest-time records rank. */
        elapsed: ElapsedTime,
        /** Its moving time, if recorded: what its pace uses. */
        moving: Option<ElapsedTime>,
        /** Whether it was on a treadmill. */
        treadmill: bool,
    },
    /** A week, a month or a streak: [`Attempt::source`] says which. */
    Period,
}

/** An attempt with what did it. */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Achievement {
    /** The attempt: its value, date and source. */
    pub attempt: Attempt,
    /** What did it. */
    pub feat: Feat,
}

/** A medal or a mention one attempt earned on its day (PROMPT-8 §5.3). */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Medalled {
    /** What it is about. */
    pub subject: Subject,
    /** Which record; for a rep-max mention, the highest rep count named. */
    pub kind: RecordKind,
    /** The place it entered at, 1 to 3. */
    pub place: usize,
    /** The medal; `None` for a mention. */
    pub medal: Option<Medal>,
    /** The attempt that earned it. */
    pub achievement: Achievement,
    /** What it went above for its place: "Before: 95 kg on 3 Nov". */
    pub before: Option<Achievement>,
}

/** One category's standing today, as the records wall shows it. */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordSummary {
    /** What it is about. */
    pub subject: Subject,
    /** Which record. */
    pub kind: RecordKind,
    /** What beating something earns here. */
    pub award: Award,
    /** The best today: number 1 on the board. */
    pub best: Achievement,
    /**
     * The medal the best earned on its day: gold, or `None` if it was the
     * first result and beat nothing ("First result", R-3).
     */
    pub best_medal: Option<Medal>,
    /** What the best beat to become the best; `None` for a first result. */
    pub beat: Option<Achievement>,
    /**
     * How the best climbed, oldest first: the first result, then every
     * attempt that beat the best before it. The last one is [`Self::best`].
     */
    pub climb: Vec<Achievement>,
    /** How many attempts the category has. */
    pub attempts: usize,
    /** When the latest attempt was done. */
    pub last_attempt: Timestamp,
}

/** Medal counts. Mentions are never counted. */
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MedalCounts {
    /** Golds. */
    pub gold: u32,
    /** Silvers. */
    pub silver: u32,
    /** Bronzes. */
    pub bronze: u32,
}

impl MedalCounts {
    fn add(&mut self, medal: Medal) {
        match medal {
            Medal::Gold => self.gold += 1,
            Medal::Silver => self.silver += 1,
            Medal::Bronze => self.bronze += 1,
        }
    }
}

/** Every record you own, from one read (PROMPT-8 §5.5 "One query fills the wall"). */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordsBoard {
    /**
     * The current best of every category with an attempt, lifts by
     * exercise, then runs, then training as a whole.
     */
    pub records: Vec<RecordSummary>,
    /** The exercises the lift records name, so a tile needs no other read. */
    pub exercises: Vec<Exercise>,
    /** Settled medals over the whole history. */
    pub medals: MedalCounts,
    /** The newest settled gold, with what it beat. */
    pub spotlight: Option<Medalled>,
    /** The rule version the board was computed with. */
    pub version: u32,
}

/** One attempt in a ranked list. */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RankedRow {
    /** Its place today, from 1. */
    pub place: usize,
    /**
     * The medal it earned on its day (R-4): 3rd today can carry a gold.
     * `None` in a category without medals.
     */
    pub earned: Option<Medal>,
    /** The attempt. */
    pub achievement: Achievement,
}

/** One category's ranked attempts, a page at a time. */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordPage {
    /** The category's standing, or `None` if it has no attempt yet. */
    pub summary: Option<RecordSummary>,
    /** How many attempts there are in all. */
    pub total: usize,
    /** The requested page, in today's order. */
    pub rows: Vec<RankedRow>,
    /** The rule version the page was computed with. */
    pub version: u32,
}

/** The history as the record rules take it, with lookups to explain attempts. */
struct Loaded {
    sessions: Vec<LiftSession>,
    sets: BTreeMap<SetId, (SessionId, LiftSet)>,
    runs: Vec<Activity>,
    run_index: BTreeMap<ActivityId, usize>,
}

impl Loaded {
    fn new(
        sessions: Vec<LiftSession>,
        sets: BTreeMap<SetId, (SessionId, LiftSet)>,
        runs: Vec<Activity>,
    ) -> Self {
        let run_index = runs
            .iter()
            .enumerate()
            .map(|(i, run)| (run.id(), i))
            .collect();
        Self {
            sessions,
            sets,
            runs,
            run_index,
        }
    }
}

/**
 * Turns the store's history into sessions to rank: the finished ones, and
 * the unfinished ones named in `open`, which rank as what they would earn
 * now.
 */
fn to_sessions(
    history: TrainingHistory,
    open: &[SessionId],
) -> (Vec<LiftSession>, BTreeMap<SetId, (SessionId, LiftSet)>) {
    let mut by_session: BTreeMap<SessionId, Vec<LiftSet>> = BTreeMap::new();
    let mut lookup = BTreeMap::new();
    for (session, set) in history.sets {
        lookup.insert(set.set, (session, set));
        by_session.entry(session).or_default().push(set);
    }
    let sessions = history
        .sessions
        .into_iter()
        .filter(|header| header.ended_at.is_some() || open.contains(&header.id))
        .map(|header| LiftSession {
            id: header.id,
            started_at: header.started_at,
            finished: header.ended_at.is_some(),
            sets: by_session.remove(&header.id).unwrap_or_default(),
        })
        .collect();
    (sessions, lookup)
}

/** Reads everything, or one exercise's lifts with no runs. */
fn load(
    tx: &impl ReadTx,
    exercise: Option<ExerciseId>,
    open: &[SessionId],
    with_runs: bool,
) -> Result<Loaded, EngineError> {
    let (sessions, sets) = to_sessions(tx.training_history(exercise)?, open);
    let runs = if with_runs {
        tx.activities()?
            .into_iter()
            .filter(|activity| activity.kind() == ActivityKind::Run)
            .collect()
    } else {
        Vec::new()
    };
    Ok(Loaded::new(sessions, sets, runs))
}

impl Loaded {
    fn all_categories(&self, now: Timestamp) -> Vec<Category> {
        let mut categories = lift_categories(&self.sessions);
        categories.extend(run_categories(&self.runs, now));
        categories.extend(overall_categories(&self.sessions, &self.runs, now));
        categories
    }

    fn explain(&self, attempt: Attempt) -> Achievement {
        let feat = match attempt.source {
            AttemptSource::Set { session, set } => match self.sets.get(&set) {
                Some((_, lift)) => Feat::Set {
                    session,
                    set,
                    exercise: lift.exercise,
                    load: lift.load,
                    reps: lift.reps,
                },
                /* Every set attempt comes from this history. */
                None => Feat::Session(session),
            },
            AttemptSource::Session(session) => Feat::Session(session),
            AttemptSource::Activity(id) => self
                .run_index
                .get(&id)
                .and_then(|&index| self.runs.get(index))
                .map_or(Feat::Period, |run| Feat::Run {
                    activity: id,
                    distance: run.details().distance,
                    elapsed: run.elapsed(),
                    moving: run.details().moving,
                    treadmill: matches!(
                        run.details().environment,
                        Some(gymos_domain::Environment::Indoor)
                    ),
                }),
            AttemptSource::Period(_) => Feat::Period,
        };
        Achievement { attempt, feat }
    }

    fn medalled(&self, honour: Honour) -> Medalled {
        Medalled {
            subject: honour.subject,
            kind: honour.kind,
            place: honour.place,
            medal: honour.medal,
            achievement: self.explain(honour.effort),
            before: honour.before.map(|before| self.explain(before)),
        }
    }

    fn summary(&self, category: &Category) -> Option<RecordSummary> {
        let best_index = category.best()?;
        let best = *category.efforts().get(best_index)?;
        let placing = category.placing(best_index)?;
        let climb = category
            .climb()
            .filter_map(|index| category.efforts().get(index))
            .map(|attempt| self.explain(*attempt))
            .collect();
        let last_attempt = category
            .efforts()
            .iter()
            .map(|attempt| attempt.at)
            .max_by_key(|at| at.unix_millis())
            .unwrap_or(best.at);
        Some(RecordSummary {
            subject: category.subject(),
            kind: category.kind(),
            award: category.award(),
            best: self.explain(best),
            best_medal: placing.medal(),
            beat: placing
                .displaced()
                .and_then(|index| category.efforts().get(index))
                .map(|attempt| self.explain(*attempt)),
            climb,
            attempts: category.efforts().len(),
            last_attempt,
        })
    }
}

/** The `records_board` query. */
pub(crate) fn records_board(tx: &impl ReadTx, now: Timestamp) -> Result<RecordsBoard, EngineError> {
    let loaded = load(tx, None, &[], true)?;
    let categories = loaded.all_categories(now);
    let mut medals = MedalCounts::default();
    let mut spotlight: Option<Honour> = None;
    for honour in honours(&categories, |_| true) {
        let (Some(medal), true) = (honour.medal, honour.effort.settled) else {
            continue;
        };
        medals.add(medal);
        let newer = spotlight
            .is_none_or(|current| honour.effort.at.unix_millis() > current.effort.at.unix_millis());
        if medal == Medal::Gold && newer {
            spotlight = Some(honour);
        }
    }
    let records: Vec<RecordSummary> = categories
        .iter()
        .filter_map(|category| loaded.summary(category))
        .collect();
    let named: std::collections::BTreeSet<ExerciseId> = records
        .iter()
        .filter_map(|record| match record.subject {
            Subject::Exercise(id) => Some(id),
            Subject::Activity(_) | Subject::Measurement(_) | Subject::Overall => None,
        })
        .collect();
    let mut exercises: Vec<Exercise> = tx
        .exercises()?
        .into_iter()
        .filter(|exercise| named.contains(&exercise.id))
        .collect();
    exercises.sort_by(|a, b| {
        let (a_name, b_name) = (a.name.as_str(), b.name.as_str());
        a_name
            .to_lowercase()
            .cmp(&b_name.to_lowercase())
            .then_with(|| a_name.cmp(b_name))
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(RecordsBoard {
        records,
        exercises,
        medals,
        spotlight: spotlight.map(|honour| loaded.medalled(honour)),
        version: RECORDS_VERSION,
    })
}

/** The `record_page` query: one category, in today's order, a page at a time. */
pub(crate) fn record_page(
    tx: &impl ReadTx,
    subject: Subject,
    kind: RecordKind,
    offset: usize,
    limit: usize,
    now: Timestamp,
) -> Result<RecordPage, EngineError> {
    let loaded = match subject {
        Subject::Exercise(id) => load(tx, Some(id), &[], false)?,
        Subject::Activity(_) | Subject::Measurement(_) | Subject::Overall => {
            load(tx, None, &[], true)?
        }
    };
    let categories = match subject {
        Subject::Exercise(_) => lift_categories(&loaded.sessions),
        Subject::Activity(_) | Subject::Measurement(_) | Subject::Overall => {
            loaded.all_categories(now)
        }
    };
    let Some(category) = categories
        .iter()
        .find(|c| c.subject() == subject && c.kind() == kind)
    else {
        return Ok(RecordPage {
            summary: None,
            total: 0,
            rows: Vec::new(),
            version: RECORDS_VERSION,
        });
    };
    let board = category.ranking().board();
    let rows = board
        .iter()
        .enumerate()
        .skip(offset)
        .take(limit)
        .filter_map(|(place, &index)| {
            Some(RankedRow {
                place: place + 1,
                earned: category.medal(index),
                achievement: loaded.explain(*category.efforts().get(index)?),
            })
        })
        .collect();
    Ok(RecordPage {
        summary: loaded.summary(category),
        total: board.len(),
        rows,
        version: RECORDS_VERSION,
    })
}

/**
 * The `medals_of_sessions` query: each session's medals and mentions, best
 * first. A session in progress shows what it would earn now.
 */
pub(crate) fn medals_of_sessions(
    tx: &impl ReadTx,
    sessions: &[SessionId],
    now: Timestamp,
) -> Result<Vec<(SessionId, Vec<Medalled>)>, EngineError> {
    let loaded = load(tx, None, sessions, false)?;
    let mut categories = lift_categories(&loaded.sessions);
    categories.extend(overall_categories(&loaded.sessions, &[], now));
    /* One session at a time: rep maxes collapse within a session, never across two. */
    Ok(sessions
        .iter()
        .map(|id| {
            let medals = honours(&categories, |source| source.session() == Some(*id))
                .into_iter()
                .map(|honour| loaded.medalled(honour))
                .collect();
            (*id, medals)
        })
        .collect())
}

/** The `medals_of_runs` query: each run's medals, best first. */
pub(crate) fn medals_of_runs(
    tx: &impl ReadTx,
    runs: &[ActivityId],
    now: Timestamp,
) -> Result<Vec<(ActivityId, Vec<Medalled>)>, EngineError> {
    let all: Vec<Activity> = tx
        .activities()?
        .into_iter()
        .filter(|activity| activity.kind() == ActivityKind::Run)
        .collect();
    let loaded = Loaded::new(Vec::new(), BTreeMap::new(), all);
    let categories = run_categories(&loaded.runs, now);
    let mut found: BTreeMap<ActivityId, Vec<Medalled>> = BTreeMap::new();
    for honour in honours(
        &categories,
        |source| matches!(source, AttemptSource::Activity(id) if runs.contains(id)),
    ) {
        if let AttemptSource::Activity(id) = honour.effort.source {
            found.entry(id).or_default().push(loaded.medalled(honour));
        }
    }
    Ok(runs
        .iter()
        .map(|id| (*id, found.remove(id).unwrap_or_default()))
        .collect())
}

/** The `recent_medals` query: the newest settled medals, newest first. */
pub(crate) fn recent_medals(
    tx: &impl ReadTx,
    limit: usize,
    now: Timestamp,
) -> Result<Vec<Medalled>, EngineError> {
    let loaded = load(tx, None, &[], true)?;
    let categories = loaded.all_categories(now);
    let mut medals: Vec<Honour> = honours(&categories, |_| true)
        .into_iter()
        .filter(|honour| honour.medal.is_some() && honour.effort.settled)
        .collect();
    /* Newest first; on one day, the better medal first. */
    medals.sort_by_key(|honour| {
        (
            std::cmp::Reverse(honour.effort.at.unix_millis()),
            honour.medal,
        )
    });
    Ok(medals
        .into_iter()
        .take(limit)
        .map(|honour| loaded.medalled(honour))
        .collect())
}

/**
 * The medals and mentions of one exercise in one session, for its card
 * while it is logged. The session ranks as what it would earn now.
 */
pub(crate) fn medals_of_entry(
    tx: &impl ReadTx,
    session: SessionId,
    exercise: ExerciseId,
) -> Result<Vec<Medalled>, EngineError> {
    let loaded = load(tx, Some(exercise), &[session], false)?;
    let categories = lift_categories(&loaded.sessions);
    Ok(
        honours(&categories, |source| source.session() == Some(session))
            .into_iter()
            .filter(|honour| honour.subject == Subject::Exercise(exercise))
            .map(|honour| loaded.medalled(honour))
            .collect(),
    )
}
