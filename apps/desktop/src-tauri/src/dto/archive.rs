/*! What the Data screen shows about an export or an import (DD-16). */

use gymos_domain::{ActivityKind, Name, Timestamp};
use gymos_engine::{ImportCounts, ImportItem};
use serde::Serialize;
use specta::Type;

use super::TimestampDto;

/** A finished export. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExportedDto {
    /** The name of the file, without its folder. */
    pub file: String,
    /** How many exercises it holds. */
    pub exercises: u32,
    /** How many sessions it holds. */
    pub sessions: u32,
    /** How many runs and other activities it holds. */
    pub activities: u32,
}

/** What importing a file would do. Nothing has been written yet. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreviewDto {
    /** Names this preview when the user confirms it. */
    pub preview: u32,
    /** The name of the file, without its folder. */
    pub file: String,
    /** When the file was written. */
    pub exported_at: TimestampDto,
    /** What would happen to its exercises. */
    pub exercises: ImportCountsDto,
    /** What would happen to its sessions. */
    pub sessions: ImportCountsDto,
    /** What would happen to its runs and other activities. */
    pub activities: ImportCountsDto,
    /** The first item that differs from the one stored here. If set, nothing can be imported. */
    pub conflict: Option<ImportItemDto>,
}

/** What would happen to one kind of item. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImportCountsDto {
    /** Would be added. */
    pub new: u32,
    /** Already here, exactly the same. */
    pub identical: u32,
    /** Deleted here, so it would be skipped. */
    pub deleted: u32,
}

/** An item of the file, with what the user would recognise it by. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ImportItemDto {
    /** An exercise. */
    Exercise {
        /** Its name. */
        name: String,
    },
    /** A session. */
    Session {
        /** When it started. */
        started_at: TimestampDto,
        /** Its title. */
        title: Option<String>,
    },
    /** A run. */
    Run {
        /** When it started. */
        started_at: TimestampDto,
        /** Its title. */
        title: Option<String>,
    },
    /** An activity of any other kind. */
    Activity {
        /** When it started. */
        started_at: TimestampDto,
        /** Its title. */
        title: Option<String>,
    },
}

/** A count for the UI. An archive can't hold anywhere near `u32::MAX` items. */
pub(crate) fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

impl From<ImportCounts> for ImportCountsDto {
    fn from(counts: ImportCounts) -> Self {
        Self {
            new: count(counts.new),
            identical: count(counts.identical),
            deleted: count(counts.deleted),
        }
    }
}

impl From<ImportItem> for ImportItemDto {
    fn from(item: ImportItem) -> Self {
        let when = |at: Timestamp| TimestampDto::from(at);
        let text = |title: Option<Name>| title.map(|t| t.as_str().to_owned());
        match item {
            ImportItem::Exercise { id: _, name } => Self::Exercise {
                name: name.as_str().to_owned(),
            },
            ImportItem::Session {
                id: _,
                started_at,
                title,
            } => Self::Session {
                started_at: when(started_at),
                title: text(title),
            },
            ImportItem::Activity {
                id: _,
                kind,
                started_at,
                title,
            } => {
                let (started_at, title) = (when(started_at), text(title));
                if kind == ActivityKind::Run {
                    Self::Run { started_at, title }
                } else {
                    Self::Activity { started_at, title }
                }
            }
        }
    }
}
