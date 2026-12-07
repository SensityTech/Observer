-- Each server keeps its players apart: a licence has a profile on every server it came to, with its
-- own names, identifiers, play time and labels, and forgetting it forgets it there. The values of
-- identifiers stay shared. A ban holds on every server unless it names one. The allowlist's
-- approvals and requests and the maintenance passes belong to one server. Every row there was
-- belongs to the default server. Run with foreign keys off: the profiles keep their ids, and what
-- points at them is left as it is.

CREATE TABLE player_next (
    id           INTEGER PRIMARY KEY,
    server_id    TEXT    NOT NULL,
    license      TEXT    NOT NULL CHECK (license GLOB 'license:*'),
    pseudonym    BLOB    NOT NULL CHECK (length(pseudonym) = 16),
    name         TEXT    NOT NULL CHECK (length(CAST(name AS BLOB)) <= 256),
    first_seen   TEXT    NOT NULL,
    last_seen    TEXT    NOT NULL,
    play_ms      INTEGER NOT NULL DEFAULT 0 CHECK (play_ms >= 0),
    imported_ms  INTEGER NOT NULL DEFAULT 0 CHECK (imported_ms >= 0),
    sessions     INTEGER NOT NULL DEFAULT 0 CHECK (sessions >= 0),
    longest_ms   INTEGER NOT NULL DEFAULT 0 CHECK (longest_ms >= 0),
    crashes      INTEGER NOT NULL DEFAULT 0 CHECK (crashes >= 0),
    timeouts     INTEGER NOT NULL DEFAULT 0 CHECK (timeouts >= 0),
    kicks        INTEGER NOT NULL DEFAULT 0 CHECK (kicks >= 0),
    imported_at  TEXT,
    UNIQUE (server_id, license),
    UNIQUE (server_id, pseudonym)
) STRICT;
INSERT INTO player_next (id, server_id, license, pseudonym, name, first_seen, last_seen, play_ms, imported_ms,
        sessions, longest_ms, crashes, timeouts, kicks, imported_at)
    SELECT id, 'default', license, pseudonym, name, first_seen, last_seen, play_ms, imported_ms, sessions,
        longest_ms, crashes, timeouts, kicks, imported_at
    FROM player;
DROP TABLE player;
ALTER TABLE player_next RENAME TO player;

CREATE INDEX player_by_play ON player (server_id, (play_ms + imported_ms), id);
CREATE INDEX player_by_first_seen ON player (server_id, first_seen, id);
CREATE INDEX player_by_last_seen ON player (server_id, last_seen, id);
CREATE INDEX player_by_sessions ON player (server_id, sessions, id);
CREATE INDEX player_by_name ON player (server_id, name COLLATE NOCASE, id);

CREATE TABLE player_forgotten_next (
    server_id    TEXT    NOT NULL,
    fingerprint  BLOB    NOT NULL CHECK (length(fingerprint) = 16),
    at           TEXT    NOT NULL,
    PRIMARY KEY (server_id, fingerprint)
) STRICT, WITHOUT ROWID;
INSERT INTO player_forgotten_next (server_id, fingerprint, at)
    SELECT 'default', fingerprint, at FROM player_forgotten;
DROP TABLE player_forgotten;
ALTER TABLE player_forgotten_next RENAME TO player_forgotten;

-- NULL: every server.
ALTER TABLE ban ADD COLUMN server_id TEXT CHECK (server_id IS NULL OR length(server_id) BETWEEN 1 AND 32);
CREATE INDEX ban_by_server ON ban (server_id) WHERE server_id IS NOT NULL;

CREATE TABLE allowlist_approval_next (
    id           INTEGER PRIMARY KEY,
    server_id    TEXT    NOT NULL,
    license      TEXT    NOT NULL CHECK (license GLOB 'license:*'),
    name         TEXT    CHECK (length(CAST(name AS BLOB)) <= 256),
    note         TEXT    CHECK (length(note) <= 64),
    request      TEXT,
    by_user      INTEGER,
    by_name      TEXT    NOT NULL,
    approved_at  TEXT    NOT NULL,
    UNIQUE (server_id, license)
) STRICT;
INSERT INTO allowlist_approval_next (id, server_id, license, name, note, request, by_user, by_name, approved_at)
    SELECT id, 'default', license, name, note, request, by_user, by_name, approved_at FROM allowlist_approval;
DROP TABLE allowlist_approval;
ALTER TABLE allowlist_approval_next RENAME TO allowlist_approval;

CREATE TABLE allowlist_request_next (
    id           INTEGER PRIMARY KEY,
    server_id    TEXT    NOT NULL,
    code         TEXT    NOT NULL UNIQUE CHECK (length(code) = 7),
    license      TEXT    NOT NULL CHECK (license GLOB 'license:*'),
    name         TEXT    CHECK (length(CAST(name AS BLOB)) <= 256),
    first_at     TEXT    NOT NULL,
    last_at      TEXT    NOT NULL,
    tries        INTEGER NOT NULL DEFAULT 1 CHECK (tries >= 1),
    UNIQUE (server_id, license)
) STRICT;
INSERT INTO allowlist_request_next (id, server_id, code, license, name, first_at, last_at, tries)
    SELECT id, 'default', code, license, name, first_at, last_at, tries FROM allowlist_request;
DROP TABLE allowlist_request;
ALTER TABLE allowlist_request_next RENAME TO allowlist_request;
CREATE INDEX allowlist_request_by_last ON allowlist_request (server_id, last_at, id);

CREATE TABLE maintenance_pass_next (
    id        INTEGER PRIMARY KEY,
    server_id TEXT    NOT NULL,
    license   TEXT    NOT NULL CHECK (license GLOB 'license:*'),
    note      TEXT    CHECK (length(note) <= 64),
    by_user   INTEGER,
    by_name   TEXT    NOT NULL,
    added_at  TEXT    NOT NULL,
    UNIQUE (server_id, license)
) STRICT;
INSERT INTO maintenance_pass_next (id, server_id, license, note, by_user, by_name, added_at)
    SELECT id, 'default', license, note, by_user, by_name, added_at FROM maintenance_pass;
DROP TABLE maintenance_pass;
ALTER TABLE maintenance_pass_next RENAME TO maintenance_pass;
