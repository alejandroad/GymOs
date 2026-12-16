/*!
 * Records and medals, computed on read (PROMPT-8 R-2, DD-18). Each handler
 * makes one engine call; the engine ranks the whole history in a fixed
 * number of statements.
 */

use gymos_domain::{ActivityId, RecordKind, SessionId, Subject};
use gymos_engine::{GymOs, Ports};

use super::invalid;
use crate::dto::{
    self, MedalledDto, RecordKindDto, RecordPageDto, RecordsBoardDto, RunMedalsDto,
    SessionMedalsDto, SubjectDto,
};
use crate::error::{self, IpcError};

/**
 * Every record you hold: the current best of every category, with how it
 * climbed, your medal counts and the newest gold.
 *
 * # Errors
 *
 * `DATA_CORRUPT` or `STORAGE_FAILED` if the store fails.
 */
pub fn records_board<P: Ports>(os: &GymOs<P>) -> Result<RecordsBoardDto, IpcError> {
    const COMMAND: &str = "records_board";
    let board = os.records_board().map_err(|e| error::report(COMMAND, &e))?;
    Ok(RecordsBoardDto::from(&board))
}

/**
 * One category's attempts in today's order, from `offset`, at most `limit`
 * of them (the UI asks for 10 first).
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed subject or kind, or a `limit` outside
 * 1–200; `DATA_CORRUPT` or `STORAGE_FAILED` if the store fails.
 */
pub fn record_page<P: Ports>(
    os: &GymOs<P>,
    subject: SubjectDto,
    kind: RecordKindDto,
    offset: u32,
    limit: u32,
) -> Result<RecordPageDto, IpcError> {
    const COMMAND: &str = "record_page";
    let parse = || {
        Ok::<_, dto::Invalid>((
            Subject::try_from(subject).map_err(|e| e.within("subject"))?,
            RecordKind::try_from(kind).map_err(|e| e.within("kind"))?,
            dto::page_limit(limit)?,
        ))
    };
    let (subject, kind, limit) = parse().map_err(|e| invalid(COMMAND, &e))?;
    let offset = usize::try_from(offset).unwrap_or(usize::MAX);
    let page = os
        .record_page(subject, kind, offset, usize::from(limit))
        .map_err(|e| error::report(COMMAND, &e))?;
    Ok(RecordPageDto::from(&page))
}

/** The most IDs one medals request takes: a page of history. */
fn ids<T>(
    raw: &[String],
    parse: impl Fn(&str, &str) -> Result<T, dto::Invalid>,
    field: &str,
) -> Result<Vec<T>, dto::Invalid> {
    if raw.len() > usize::from(dto::MAX_PAGE) {
        return Err(dto::Invalid::new(
            field,
            format!("at most {} at a time", dto::MAX_PAGE),
        ));
    }
    raw.iter().map(|id| parse(id, field)).collect()
}

/**
 * Each session's medals and mentions, best first: for the finish screen and
 * the history. A session in progress shows what it would earn now.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID or more than 200 of them;
 * `DATA_CORRUPT` or `STORAGE_FAILED` if the store fails.
 */
pub fn medals_of_sessions<P: Ports>(
    os: &GymOs<P>,
    sessions: &[String],
) -> Result<Vec<SessionMedalsDto>, IpcError> {
    const COMMAND: &str = "medals_of_sessions";
    let sessions: Vec<SessionId> =
        ids(sessions, dto::session_id, "sessions").map_err(|e| invalid(COMMAND, &e))?;
    let found = os
        .medals_of_sessions(&sessions)
        .map_err(|e| error::report(COMMAND, &e))?;
    Ok(found
        .iter()
        .map(|(session, medals)| SessionMedalsDto {
            session: session.to_string(),
            medals: medals.iter().map(MedalledDto::from).collect(),
        })
        .collect())
}

/**
 * Each run's medals, best first.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID or more than 200 of them;
 * `DATA_CORRUPT` or `STORAGE_FAILED` if the store fails.
 */
pub fn medals_of_runs<P: Ports>(
    os: &GymOs<P>,
    runs: &[String],
) -> Result<Vec<RunMedalsDto>, IpcError> {
    const COMMAND: &str = "medals_of_runs";
    let runs: Vec<ActivityId> =
        ids(runs, dto::activity_id, "runs").map_err(|e| invalid(COMMAND, &e))?;
    let found = os
        .medals_of_runs(&runs)
        .map_err(|e| error::report(COMMAND, &e))?;
    Ok(found
        .iter()
        .map(|(run, medals)| RunMedalsDto {
            run: run.to_string(),
            medals: medals.iter().map(MedalledDto::from).collect(),
        })
        .collect())
}

/**
 * The newest settled medals, newest first, at most `limit`.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a `limit` outside 1–200; `DATA_CORRUPT` or
 * `STORAGE_FAILED` if the store fails.
 */
pub fn recent_medals<P: Ports>(os: &GymOs<P>, limit: u32) -> Result<Vec<MedalledDto>, IpcError> {
    const COMMAND: &str = "recent_medals";
    let limit = dto::page_limit(limit).map_err(|e| invalid(COMMAND, &e))?;
    let medals = os
        .recent_medals(usize::from(limit))
        .map_err(|e| error::report(COMMAND, &e))?;
    Ok(medals.iter().map(MedalledDto::from).collect())
}
