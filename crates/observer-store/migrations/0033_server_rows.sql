-- The rows of the state database that belong to one server name it: the credit of a session not
-- closed yet, and the processes, crashes and connections of its tree. Every row there was belongs
-- to the default server.

ALTER TABLE player_open_session ADD COLUMN server_id TEXT NOT NULL DEFAULT 'default';
CREATE INDEX player_open_session_by_server ON player_open_session (server_id);

ALTER TABLE tree_process ADD COLUMN server_id TEXT NOT NULL DEFAULT 'default';
DROP INDEX tree_process_program;
CREATE UNIQUE INDEX tree_process_program
    ON tree_process (server_id, run_started, generation, coalesce(image, ''), coalesce(command_line, ''));

ALTER TABLE crash ADD COLUMN server_id TEXT NOT NULL DEFAULT 'default';
CREATE INDEX crash_by_server ON crash (server_id, at);

CREATE TABLE connection_seen_next (
    server_id  TEXT    NOT NULL,
    protocol   TEXT    NOT NULL CHECK (protocol IN ('tcp', 'udp')),
    address    TEXT    NOT NULL,
    port       INTEGER NOT NULL CHECK (port BETWEEN 0 AND 65535),
    process    TEXT    NOT NULL,
    first_seen TEXT    NOT NULL,
    last_seen  TEXT    NOT NULL,
    peak       INTEGER NOT NULL CHECK (peak >= 0),
    PRIMARY KEY (server_id, protocol, address, port, process)
) STRICT, WITHOUT ROWID;
INSERT INTO connection_seen_next (server_id, protocol, address, port, process, first_seen, last_seen, peak)
    SELECT 'default', protocol, address, port, process, first_seen, last_seen, peak FROM connection_seen;
DROP TABLE connection_seen;
ALTER TABLE connection_seen_next RENAME TO connection_seen;
CREATE INDEX connection_seen_last ON connection_seen (last_seen);
