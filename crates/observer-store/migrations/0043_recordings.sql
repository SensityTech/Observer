-- Death recordings: the players the staff mark keep the last minutes of their view in their game, and
-- a death where one of them is the victim or the killer leaves a recording, whose parts are files
-- under the server's data folder, `recordings/<id>/<role>.pov`.

CREATE TABLE recording_marks (
    server_id      TEXT    NOT NULL,
    license        TEXT    NOT NULL CHECK (license GLOB 'license:*'),
    -- The account that marked them, and its username then.
    marked_by      INTEGER,
    marked_by_name TEXT    NOT NULL,
    marked_at      TEXT    NOT NULL,
    note           TEXT    CHECK (note IS NULL OR length(note) <= 500),
    PRIMARY KEY (server_id, license)
) STRICT;

CREATE TABLE recordings (
    id             TEXT    NOT NULL PRIMARY KEY
        CHECK (length(id) BETWEEN 1 AND 64 AND id NOT GLOB '*[^0-9a-zA-Z_-]*'),
    server_id      TEXT    NOT NULL,
    at             TEXT    NOT NULL,
    victim_license TEXT,
    victim_name    TEXT,
    killer_license TEXT,
    killer_name    TEXT,
    cause          TEXT,
    seconds        INTEGER NOT NULL DEFAULT 0 CHECK (seconds >= 0),
    bytes          INTEGER NOT NULL DEFAULT 0 CHECK (bytes >= 0),
    -- The parts received, `victim`, `killer`, or both separated by a comma.
    parts          TEXT    NOT NULL DEFAULT '',
    kept           INTEGER NOT NULL DEFAULT 0 CHECK (kept IN (0, 1)),
    complete       INTEGER NOT NULL DEFAULT 0 CHECK (complete IN (0, 1))
) STRICT;

CREATE INDEX recordings_by_server ON recordings (server_id, at);
