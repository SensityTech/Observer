-- How long FXServer took to start each resource, start by start, as its console showed it: from
-- what it said last to the line that says the resource started. Only the latest starts are kept.

-- A start whose times were written, by its run (`server_run.id`).
CREATE TABLE start_record (
    run         INTEGER PRIMARY KEY,
    recorded_ms INTEGER NOT NULL,
    -- More resources started than were kept.
    cut         INTEGER NOT NULL CHECK (cut IN (0, 1))
) STRICT;

-- The resources of a start in the order FXServer started them, then those it could not start,
-- whose time is NULL.
CREATE TABLE start_time (
    run      INTEGER NOT NULL,
    position INTEGER NOT NULL CHECK (position >= 0),
    resource TEXT    NOT NULL,
    ms       INTEGER CHECK (ms >= 0),
    PRIMARY KEY (run, position)
) STRICT, WITHOUT ROWID;
