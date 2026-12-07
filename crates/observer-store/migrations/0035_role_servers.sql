-- The servers a role holds on: every server while `every_server` is 1, else those listed. Removing a
-- server takes it out of the lists and never widens a role to every server.
ALTER TABLE roles ADD COLUMN every_server INTEGER NOT NULL DEFAULT 1 CHECK (every_server IN (0, 1));

CREATE TABLE role_servers (
    role_id   INTEGER NOT NULL REFERENCES roles (id) ON DELETE CASCADE,
    server_id TEXT    NOT NULL,
    PRIMARY KEY (role_id, server_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX role_servers_server ON role_servers (server_id);
