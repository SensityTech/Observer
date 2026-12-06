-- Named sets of permissions. An account holds its own permissions and those of its roles.
CREATE TABLE roles (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT    NOT NULL COLLATE NOCASE UNIQUE,
    -- The same big-endian bitset as `users.permissions`.
    permissions BLOB    NOT NULL DEFAULT x'',
    version     INTEGER NOT NULL DEFAULT 1,
    created_at  TEXT    NOT NULL
) STRICT;

-- Who holds which role, and why: given by hand, or read from the account's roles on Discord.
CREATE TABLE user_roles (
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    role_id INTEGER NOT NULL REFERENCES roles (id) ON DELETE CASCADE,
    source  TEXT    NOT NULL CHECK (source IN ('manual', 'discord')),
    PRIMARY KEY (user_id, role_id, source)
) STRICT, WITHOUT ROWID;

CREATE INDEX user_roles_role ON user_roles (role_id);
