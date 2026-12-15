/*! `StartSession`: starts a session, empty or repeating a past one. */

use gymos_domain::{
    Name, Session, SessionExercise, SessionExerciseId, SessionId, Source, TemplateId, Timestamp,
};

use crate::command::{CommandId, CommandOutcome};
use crate::error::EngineError;
use crate::gymos::GymOs;
use crate::load;
use crate::ports::{Clock, IdGen, Ports, WriteTx};

/**
 * Starts a session. The engine generates its ID and returns it in
 * [`CommandOutcome::SessionStarted`].
 */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartSession {
    /**
     * When it started. `None` means now, from the clock port; an importer
     * passes the original time.
     */
    pub started_at: Option<Timestamp>,
    /** The template it was started from, which decides "last time" (D-1). */
    pub template: Option<TemplateId>,
    /**
     * An optional title, such as "Heavy legs". When repeating a session,
     * `None` uses that session's title.
     */
    pub title: Option<Name>,
    /**
     * A session to repeat: its exercises are copied, in order, as empty
     * entries with new IDs, and so is its title. Its sets are not, because
     * nobody did them yet, nor its note, its deload mark or its template.
     * The session itself doesn't change.
     */
    pub repeat: Option<SessionId>,
    /** Typed in, or imported. */
    pub source: Source,
}

pub(super) fn run<P: Ports>(
    os: &GymOs<P>,
    id: CommandId,
    command: StartSession,
) -> Result<CommandOutcome, EngineError> {
    super::write(os, id, |tx| {
        let started_at = command.started_at.unwrap_or_else(|| os.clock.now());
        let mut session = Session::start(
            SessionId::from_uuid(os.ids.next_id()),
            started_at,
            command.source,
        );
        session.set_template(command.template);
        session.set_title(command.title);
        if let Some(repeat) = command.repeat {
            let source = load::session(tx, repeat)?;
            if session.title().is_none() {
                session.set_title(source.title().cloned());
            }
            for entry in source.exercises() {
                let exercise = load::exercise(tx, entry.exercise())?;
                let id = SessionExerciseId::from_uuid(os.ids.next_id());
                session.add_exercise(SessionExercise::new(id, &exercise))?;
            }
        }
        tx.save_session(&session)?;
        Ok(CommandOutcome::SessionStarted(session.id()))
    })
}
