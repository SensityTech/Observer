-- The game servers this Observer runs, in the order the panel lists them. The id goes in the API's
-- paths and in every table that keeps a row per server, so it never changes; the name does.
-- `default` is the first server of every database, the one everything kept before this table
-- belongs to.
CREATE TABLE servers (
    id          TEXT    PRIMARY KEY CHECK (length(id) BETWEEN 1 AND 32 AND id NOT GLOB '*[^a-z0-9-]*'
                                           AND id NOT GLOB '-*' AND id NOT GLOB '*-'),
    name        TEXT    NOT NULL COLLATE NOCASE UNIQUE CHECK (length(name) BETWEEN 1 AND 64),
    position    INTEGER NOT NULL,
    version     INTEGER NOT NULL DEFAULT 1,
    created_at  TEXT    NOT NULL
) STRICT;

INSERT INTO servers (id, name, position, created_at)
SELECT 'default', 'Server', 0, created_at FROM instance;
