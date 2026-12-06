-- GymOs schema v2 (DD-04, PROMPT-5 C-2).
--
-- v1 listed the allowed outcome kinds in a CHECK, so every new command would
-- need a migration. SQLite can't alter a CHECK, so the table is rebuilt
-- without the list: create, copy, drop, rename. No other table references
-- it. Which kinds exist, and which of them carry an ID, is checked by
-- src/rows/codes.rs on every read, as for any other value.

CREATE TABLE applied_commands_v2 (
    id           BLOB NOT NULL PRIMARY KEY CHECK (length(id) = 16),
    outcome_kind TEXT NOT NULL,
    outcome_id   BLOB CHECK (outcome_id IS NULL OR length(outcome_id) = 16)
) STRICT;

INSERT INTO applied_commands_v2 (id, outcome_kind, outcome_id)
SELECT id, outcome_kind, outcome_id FROM applied_commands;

DROP TABLE applied_commands;

ALTER TABLE applied_commands_v2 RENAME TO applied_commands;
