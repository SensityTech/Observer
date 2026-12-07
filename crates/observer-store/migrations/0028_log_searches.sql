-- The Logs page's searches the staff keep: each an account's own, some shown to everyone who reads
-- the log channels.
CREATE TABLE log_searches (
    id         INTEGER PRIMARY KEY,
    user_id    INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name       TEXT    NOT NULL,
    -- The page's filters, as JSON.
    view       TEXT    NOT NULL,
    shared     INTEGER NOT NULL CHECK (shared IN (0, 1)),
    created_at TEXT    NOT NULL
) STRICT;

CREATE INDEX log_searches_user ON log_searches (user_id);
CREATE INDEX log_searches_shared ON log_searches (shared) WHERE shared = 1;
