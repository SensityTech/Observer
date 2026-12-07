-- The nodes a hub shows: Observers on other hosts that connect to the hub's own port. The id goes in
-- the API's paths, as a server's does, so it never changes. A node has no key until its pairing
-- string is used; the string's code is kept as its SHA-256 only, until it is used or replaced.
CREATE TABLE hub_nodes (
    id                 TEXT    PRIMARY KEY CHECK (length(id) BETWEEN 1 AND 32 AND id NOT GLOB '*[^a-z0-9-]*'
                                                  AND id NOT GLOB '-*' AND id NOT GLOB '*-'),
    name               TEXT    NOT NULL COLLATE NOCASE UNIQUE CHECK (length(name) BETWEEN 1 AND 64),
    public_key         BLOB    UNIQUE CHECK (public_key IS NULL OR length(public_key) = 32),
    pairing_hash       BLOB    UNIQUE CHECK (pairing_hash IS NULL OR length(pairing_hash) = 32),
    pairing_expires_at TEXT,
    created_at         TEXT    NOT NULL,
    paired_at          TEXT,
    last_seen_at       TEXT,
    version            TEXT,
    servers            TEXT    NOT NULL DEFAULT '[]' CHECK (json_valid(servers)),
    -- The highest entry of the node's audit log copied here, all below it included.
    audit_seq          INTEGER NOT NULL DEFAULT 0,
    CHECK ((pairing_hash IS NULL) = (pairing_expires_at IS NULL))
) STRICT;

-- The node's audit log as it sends it, under its own entry ids. Copies are never changed, and go
-- only with their node.
CREATE TABLE hub_node_audit (
    node_id     TEXT    NOT NULL,
    seq         INTEGER NOT NULL,
    at          TEXT    NOT NULL,
    actor_kind  TEXT    NOT NULL,
    actor_id    INTEGER,
    actor_name  TEXT,
    ip          TEXT,
    user_agent  TEXT,
    action      TEXT    NOT NULL,
    target      TEXT,
    outcome     TEXT    NOT NULL,
    details     TEXT    NOT NULL DEFAULT '{}' CHECK (json_valid(details)),
    server      TEXT,
    received_at TEXT    NOT NULL,
    PRIMARY KEY (node_id, seq)
) STRICT;

CREATE TRIGGER hub_node_audit_append_only BEFORE UPDATE ON hub_node_audit
BEGIN
    SELECT RAISE(ABORT, 'copied audit entries are append-only');
END;

CREATE TRIGGER hub_node_audit_kept_with_node BEFORE DELETE ON hub_node_audit
WHEN EXISTS (SELECT 1 FROM hub_nodes WHERE id = OLD.node_id)
BEGIN
    SELECT RAISE(ABORT, 'copied audit entries go only with their node');
END;

-- The hub this Observer paired with, as a node: one at most. The hub's key and certificate are
-- pinned here. This Observer's own key lives in a file outside the backups; `node_key` is the public
-- half the hub knows, so that a database restored without that file reads as unpaired.
CREATE TABLE node_hub (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    url         TEXT    NOT NULL,
    node_id     TEXT    NOT NULL,
    hub_key     BLOB    NOT NULL CHECK (length(hub_key) = 32),
    certificate BLOB    CHECK (certificate IS NULL OR length(certificate) = 32),
    node_key    BLOB    NOT NULL CHECK (length(node_key) = 32),
    paired_at   TEXT    NOT NULL,
    -- The highest entry of this Observer's audit log the hub acknowledged.
    audit_acked INTEGER NOT NULL DEFAULT 0
) STRICT;

-- A hub's users act on a node as `hub` actors. SQLite cannot change a CHECK, so the audit log is
-- rebuilt as 0008 did: every row copied with its id, then its indexes and triggers made again.
CREATE TABLE audit_log_rebuilt (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    at         TEXT    NOT NULL,
    actor_kind TEXT    NOT NULL CHECK (actor_kind IN ('user', 'local', 'cli', 'system', 'anonymous', 'service', 'hub')),
    actor_id   INTEGER,
    actor_name TEXT,
    ip         TEXT,
    user_agent TEXT    CHECK (length(CAST(user_agent AS BLOB)) <= 256),
    action     TEXT    NOT NULL,
    target     TEXT,
    outcome    TEXT    NOT NULL CHECK (outcome IN ('success', 'failure', 'denied')),
    details    TEXT    NOT NULL DEFAULT '{}' CHECK (json_valid(details)),
    expires_at TEXT    NOT NULL,
    server     TEXT    CHECK (server IS NULL OR length(server) BETWEEN 1 AND 32)
) STRICT;

INSERT INTO audit_log_rebuilt (id, at, actor_kind, actor_id, actor_name, ip, user_agent, action, target, outcome, details, expires_at, server)
SELECT id, at, actor_kind, actor_id, actor_name, ip, user_agent, action, target, outcome, details, expires_at, server
FROM audit_log ORDER BY id;

DELETE FROM sqlite_sequence WHERE name = 'audit_log_rebuilt';
INSERT INTO sqlite_sequence (name, seq) SELECT 'audit_log_rebuilt', seq FROM sqlite_sequence WHERE name = 'audit_log';

DROP TABLE audit_log;
ALTER TABLE audit_log_rebuilt RENAME TO audit_log;

CREATE INDEX audit_log_action ON audit_log (action, id);
CREATE INDEX audit_log_actor ON audit_log (actor_name COLLATE NOCASE, id);
CREATE INDEX audit_log_expires ON audit_log (expires_at);
CREATE INDEX audit_log_server ON audit_log (server, id) WHERE server IS NOT NULL;

CREATE TRIGGER audit_log_append_only BEFORE UPDATE ON audit_log
BEGIN
    SELECT RAISE(ABORT, 'audit entries are append-only');
END;

CREATE TRIGGER audit_log_kept_until_purged BEFORE DELETE ON audit_log
WHEN OLD.expires_at > (SELECT cutoff FROM audit_purge WHERE id = 1)
BEGIN
    SELECT RAISE(ABORT, 'audit entries are kept until their retention ends');
END;
