-- Signing in with Discord. An account made by a Discord sign-in is found again by its Discord user
-- id, and has no password of its own: its `password_hash` is empty.
ALTER TABLE users ADD COLUMN discord_id TEXT;

CREATE UNIQUE INDEX users_discord ON users (discord_id) WHERE discord_id IS NOT NULL;

-- The owner's Discord application, and the community's server whose roles give access. The client
-- secret and the bot token are only read by the functions named for them.
CREATE TABLE discord_settings (
    id            INTEGER PRIMARY KEY CHECK (id = 1),
    client_id     TEXT    NOT NULL,
    guild_id      TEXT    NOT NULL,
    -- Such as `https://panel.example.com`: where Discord sends the browser back to.
    panel_address TEXT    NOT NULL,
    client_secret TEXT    NOT NULL,
    bot_token     TEXT    NOT NULL,
    version       INTEGER NOT NULL DEFAULT 1,
    updated_at    TEXT    NOT NULL
) STRICT;

-- The roles on the Discord server that give an Observer role.
CREATE TABLE role_discord_links (
    role_id         INTEGER NOT NULL REFERENCES roles (id) ON DELETE CASCADE,
    discord_role_id TEXT    NOT NULL,
    PRIMARY KEY (role_id, discord_role_id)
) STRICT, WITHOUT ROWID;
