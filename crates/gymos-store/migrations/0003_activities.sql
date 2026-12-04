-- GymOs schema v3 (DD-04, DD-14): runs, rides and other activities.
--
-- The conventions are those of 0001_initial.sql. `kind` and `environment`
-- have no list of allowed codes: src/rows/codes.rs rejects an unknown one on
-- read, and a new kind then needs no rebuild of this table (the lesson of
-- schema v2).

CREATE TABLE activities (
    id                 BLOB    NOT NULL PRIMARY KEY CHECK (length(id) = 16),
    kind               TEXT    NOT NULL,
    started_utc_ms     INTEGER NOT NULL,
    started_offset_min INTEGER NOT NULL,
    elapsed_s          INTEGER NOT NULL,
    -- Every detail is optional.
    title              TEXT,
    environment        TEXT,
    -- The logged workout this activity summarizes.
    linked_session_id  BLOB    REFERENCES sessions (id),
    moving_s           INTEGER,
    distance_mm        INTEGER,
    elevation_gain_m   INTEGER,
    average_hr_bpm     INTEGER,
    max_hr_bpm         INTEGER,
    energy_kcal        INTEGER,
    effort             INTEGER,
    note               TEXT,
    source_kind        TEXT    NOT NULL,
    import_format      TEXT,
    importer_version   INTEGER,
    hlc_updated        TEXT    NOT NULL DEFAULT '',
    field_clocks       TEXT    NOT NULL DEFAULT '{}',
    deleted            INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
    schema_version     INTEGER NOT NULL
) STRICT;

-- A kind's history, newest first. Partial, so deleted rows cost nothing.
CREATE INDEX activities_by_start ON activities (kind, started_utc_ms, id) WHERE deleted = 0;
