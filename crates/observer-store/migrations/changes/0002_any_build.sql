-- cfx-server, the server of FiveM for GTAV Enhanced, numbers its builds from its own start: build
-- 180 on 2026-12-06. A start of it is kept as FXServer's are. The table is made again, as SQLite
-- changes a CHECK: the opening runs this with foreign keys off, then checks them.

CREATE TABLE snapshot_new (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    server_id      TEXT    NOT NULL,
    kind           TEXT    NOT NULL CHECK (kind IN ('start', 'check')),
    -- The run as the state database names it (tree_process, crash): its start and generation.
    run_started    TEXT,
    generation     INTEGER,
    start_cause    TEXT    CHECK (start_cause IN ('requested', 'restart', 'scheduled', 'recovery')),
    started_by     TEXT,
    build          INTEGER CHECK (build BETWEEN 1 AND 9999999),
    build_sha256   TEXT,
    game           TEXT    CHECK (game IN ('gta5', 'rdr3')),
    game_build     INTEGER,
    -- OneSync, auto start, txAdmin events, the cfg file, extra argument names with value tags; no
    -- argument value.
    launch         TEXT    NOT NULL CHECK (json_valid(launch)),
    -- The files of the cfg exec chain with their digests, and the resources the chain starts.
    cfg            TEXT    NOT NULL CHECK (json_valid(cfg)),
    -- The resources the bridge reported started after `ready`; NULL until it did.
    started        TEXT    CHECK (started IS NULL OR json_valid(started)),
    -- The complete snapshot holding the resource rows when they all equal its own; never a chain.
    same_as        INTEGER REFERENCES snapshot (id) ON DELETE RESTRICT,
    baseline       INTEGER NOT NULL CHECK (baseline IN (0, 1)),
    state          TEXT    NOT NULL CHECK (state IN ('listing', 'hashing', 'complete', 'partial', 'failed')),
    partial_reason TEXT    CHECK (partial_reason IN ('limit', 'cancelled', 'diskFloor', 'unreadable')),
    -- Why a failed snapshot has no listing, in English, for the log and the panel's detail.
    failure        TEXT,
    files          INTEGER,
    bytes          INTEGER,
    taken_at       TEXT    NOT NULL,
    listed_at      TEXT,
    hashed_at      TEXT,
    UNIQUE (server_id, run_started, generation)
) STRICT;

INSERT INTO snapshot_new SELECT * FROM snapshot;
DROP TABLE snapshot;
ALTER TABLE snapshot_new RENAME TO snapshot;

CREATE INDEX snapshot_taken ON snapshot (server_id, kind, taken_at);
CREATE INDEX snapshot_same_as ON snapshot (same_as) WHERE same_as IS NOT NULL;
