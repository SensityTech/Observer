-- The crash knowledge base: what the staff, or a file someone shared, says about crash signatures.
-- An entry's words and what it matches are one JSON document, read and checked by the service.
CREATE TABLE crash_note (
    id        INTEGER PRIMARY KEY,
    -- 32 hex digits, the same on every server the entry travels to.
    key       TEXT    NOT NULL UNIQUE CHECK (length(key) = 32),
    origin    TEXT    NOT NULL CHECK (origin IN ('server', 'imported')),
    note      TEXT    NOT NULL CHECK (length(CAST(note AS BLOB)) <= 65536),
    author    TEXT    NOT NULL,
    written   TEXT    NOT NULL,
    edited_by TEXT,
    edited    TEXT,
    version   INTEGER NOT NULL DEFAULT 1
) STRICT;

-- A player's crash the staff looked into, and what they found. Forgetting the player forgets it.
CREATE TABLE crash_finding (
    id     INTEGER PRIMARY KEY,
    note   INTEGER NOT NULL REFERENCES crash_note (id) ON DELETE CASCADE,
    player INTEGER REFERENCES player (id) ON DELETE CASCADE,
    text   TEXT    NOT NULL,
    by     TEXT    NOT NULL,
    at     TEXT    NOT NULL
) STRICT;

CREATE INDEX crash_finding_note ON crash_finding (note, at);
CREATE INDEX crash_finding_player ON crash_finding (player) WHERE player IS NOT NULL;
