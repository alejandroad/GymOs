/*!
 * A record category: one ranked list of efforts, such as "bench press,
 * heaviest load" or "runs, fastest 5K on the road" (PROMPT-8 §5.2).
 */

use crate::ids::{ActivityId, SessionId, SetId};
use crate::metric::Better;
use crate::records::calendar::{CalendarDay, CalendarMonth};
use crate::records::rank::{Medal, Placing, Ranking, rank};
use crate::records::{Quantity, RecordKind, Subject};
use crate::time::Timestamp;

/**
 * What a category gives the efforts that beat something (R-11 A).
 *
 * Every category is kept, ranked and shown either way. Only the award
 * differs, so gold stays rare enough to mean something.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Award {
    /** Gold, silver and bronze. */
    Medal,
    /** Named in plain text ("Best 8-rep max"), with no medal and no count. */
    Mention,
    /** Nothing: a fact on the board, such as the training-week streak. */
    Fact,
}

impl Award {
    /**
     * What a category earns. Every kind is named, never matched with `_`,
     * so a new kind or a new tracking mode's records point here.
     */
    pub const fn of(subject: Subject, kind: RecordKind) -> Self {
        match kind {
            RecordKind::HeaviestLoad
            | RecordKind::EstimatedOneRepMax
            | RecordKind::FastestDistance(_)
            | RecordKind::FastestOnTreadmill(_)
            | RecordKind::LongestDistance
            | RecordKind::LongestDuration
            | RecordKind::BiggestWeek
            | RecordKind::BiggestMonth
            | RecordKind::MostSessionsInMonth => Self::Medal,
            /* An exercise's session volume is a mention; training's as a
             * whole is one of the overall records. */
            RecordKind::BestSessionVolume => match subject {
                Subject::Overall => Self::Medal,
                Subject::Exercise(_) | Subject::Activity(_) | Subject::Measurement(_) => {
                    Self::Mention
                }
            },
            RecordKind::RepMax(_) | RecordKind::BestSetVolume => Self::Mention,
            /* The streak: no medal and no warning (§5.2). Most reps at each
             * load would hand out medals for trivia (§5.2). The rest belong
             * to tracking modes and series that have no form yet (§3 "Out");
             * they have no categories. */
            RecordKind::LongestStreakWeeks
            | RecordKind::MaxRepsAtLoad(_)
            | RecordKind::MaxRepsInSet
            | RecordKind::MaxRepsInSession
            | RecordKind::LeastAssistance(_)
            | RecordKind::LongestHold
            | RecordKind::BestValue => Self::Fact,
        }
    }
}

/** A span of training that holds a record. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Period {
    /** The week starting on this Monday. */
    Week(CalendarDay),
    /** A calendar month. */
    Month(CalendarMonth),
    /** `weeks` training weeks in a row, the first starting on `first`. */
    Weeks {
        /** The Monday of the first week. */
        first: CalendarDay,
        /** How many weeks in a row. */
        weeks: u32,
    },
}

/** What did an effort, so the UI can link back to it. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AttemptSource {
    /** One set of a session. */
    Set {
        /** The session it was logged in. */
        session: SessionId,
        /** The set. */
        set: SetId,
    },
    /** A whole session, or an exercise's sets in it. */
    Session(SessionId),
    /** A run or other activity. */
    Activity(ActivityId),
    /** A week, a month or a streak. */
    Period(Period),
}

impl AttemptSource {
    /** The session behind a set or session effort. */
    pub const fn session(self) -> Option<SessionId> {
        match self {
            Self::Set { session, .. } | Self::Session(session) => Some(session),
            Self::Activity(_) | Self::Period(_) => None,
        }
    }
}

/** One attempt in a category: the best value of one session, run or period. */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attempt {
    /** Its value. */
    pub value: Quantity,
    /** When it was done; for a period, its last training. */
    pub at: Timestamp,
    /** What did it. */
    pub source: AttemptSource,
    /**
     * False while it can still change: an unfinished session, or a week or
     * month that isn't over. Its medal then reads "so far".
     */
    pub settled: bool,
}

/** One category's efforts, in date order, with their ranking. */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    subject: Subject,
    kind: RecordKind,
    better: Better,
    efforts: Vec<Attempt>,
    ranking: Ranking,
}

impl Category {
    /** Ranks `efforts`, which must be in date order. */
    pub(crate) fn ranked(subject: Subject, kind: RecordKind, efforts: Vec<Attempt>) -> Self {
        /* Every kind with a category has a fixed direction. */
        let better = kind.fixed_better().unwrap_or(Better::Higher);
        let values: Vec<Quantity> = efforts.iter().map(|effort| effort.value).collect();
        let ranking = rank(&values, better);
        Self {
            subject,
            kind,
            better,
            efforts,
            ranking,
        }
    }

    /** What it is about. */
    pub const fn subject(&self) -> Subject {
        self.subject
    }

    /** Which record it is. */
    pub const fn kind(&self) -> RecordKind {
        self.kind
    }

    /** Which direction wins. */
    pub const fn better(&self) -> Better {
        self.better
    }

    /** What beating something earns here. */
    pub const fn award(&self) -> Award {
        Award::of(self.subject, self.kind)
    }

    /** Every effort, in date order. */
    pub fn efforts(&self) -> &[Attempt] {
        &self.efforts
    }

    /** The ranking of the efforts. */
    pub const fn ranking(&self) -> &Ranking {
        &self.ranking
    }

    /** The placing of the effort at `index` on its day. */
    pub fn placing(&self, index: usize) -> Option<Placing> {
        self.ranking.placings().get(index).copied()
    }

    /** The medal the effort at `index` earned on its day, if this category gives medals. */
    pub fn medal(&self, index: usize) -> Option<Medal> {
        match self.award() {
            Award::Medal => self.placing(index)?.medal(),
            Award::Mention | Award::Fact => None,
        }
    }

    /** The current best, number 1 on the board today, by index. */
    pub fn best(&self) -> Option<usize> {
        self.ranking.board().first().copied()
    }

    /**
     * How the best climbed: every effort that entered at place 1, in date
     * order. The first is the first result; each later one beat the best
     * before it.
     */
    pub fn climb(&self) -> impl Iterator<Item = usize> + '_ {
        self.ranking
            .placings()
            .iter()
            .enumerate()
            .filter(|(_, placing)| placing.place() == 1)
            .map(|(index, _)| index)
    }
}
