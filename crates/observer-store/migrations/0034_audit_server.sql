-- The server an entry is about: its id as it was, kept once the server is removed, since the log is
-- append-only. NULL for what concerns Observer itself, and for the entries written before.
-- Not `server_id`: removing a server deletes the rows of every table with that column.
ALTER TABLE audit_log ADD COLUMN server TEXT CHECK (server IS NULL OR length(server) BETWEEN 1 AND 32);

CREATE INDEX audit_log_server ON audit_log (server, id) WHERE server IS NOT NULL;
