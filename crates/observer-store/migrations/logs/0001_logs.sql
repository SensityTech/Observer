-- The log channels, apart from Observer's state: the lines the server's resources write through
-- the bridge and those Observer writes itself. Timestamps are Unix milliseconds.

CREATE TABLE line (
    id          INTEGER PRIMARY KEY,
    at          INTEGER NOT NULL,
    channel     TEXT    NOT NULL,
    -- What one of Observer's lines says, as JSON; NULL on a resource's line.
    event       TEXT,
    text        TEXT    NOT NULL,
    -- A JSON array of {"key", "value"}.
    fields      TEXT    NOT NULL,
    license     TEXT,
    player_name TEXT,
    server_id   INTEGER,
    actor       TEXT,
    resource    TEXT,
    -- The resource asked for the line to be private, whatever its channel.
    private     INTEGER NOT NULL CHECK (private IN (0, 1))
) STRICT;

CREATE INDEX line_channel ON line (channel, id);
CREATE INDEX line_license ON line (license, id) WHERE license IS NOT NULL;
CREATE INDEX line_at ON line (at);

-- Every channel that holds lines, with how many and the newest.
CREATE TABLE channel (
    name    TEXT    PRIMARY KEY,
    lines   INTEGER NOT NULL,
    last_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

-- The words of each line, under its id: its text, fields, player, staff member and resource.
CREATE VIRTUAL TABLE line_words USING fts5 (
    words,
    content = '',
    contentless_delete = 1,
    tokenize = 'unicode61 remove_diacritics 2'
);
