-- The servers an account's own permissions hold on: every server while `every_server` is 1, else
-- those listed. Removing a server takes it out of the lists and never widens an account to every
-- server.
ALTER TABLE users ADD COLUMN every_server INTEGER NOT NULL DEFAULT 1 CHECK (every_server IN (0, 1));

CREATE TABLE user_servers (
    user_id   INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    server_id TEXT    NOT NULL,
    PRIMARY KEY (user_id, server_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX user_servers_server ON user_servers (server_id);
