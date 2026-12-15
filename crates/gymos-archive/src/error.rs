/*! Why an archive was refused. */

use thiserror::Error;

/**
 * Why an archive could not be read or written.
 *
 * No message repeats a value from the file: it may be someone's private
 * note, and errors end up in logs.
 */
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ArchiveError {
    /** More than [`MAX_BYTES`](crate::MAX_BYTES). */
    #[error("the archive is larger than 64 MiB")]
    TooLarge,
    /** Written in a later version of the format than this one knows. */
    #[error("the archive uses a newer format version than this GymOs can read")]
    TooNew {
        /** The version the file declares. */
        version: u64,
    },
    /**
     * Not JSON, cut short, or not the format's shape: a wrong type, or an
     * unknown, missing or duplicate field.
     */
    #[error("the archive is malformed at line {line}, column {column}")]
    Malformed {
        /** The line, from 1. */
        line: usize,
        /** The column in bytes, from 1; 0 is the start of the line. */
        column: usize,
    },
    /** The right shape, but a value the format's rules reject. */
    #[error("{path} {reason}")]
    Invalid {
        /** The field, such as `sessions[3].entries[0].sets[2].reps`. */
        path: String,
        /** What is wrong with it, worded to follow the path. */
        reason: &'static str,
    },
}
