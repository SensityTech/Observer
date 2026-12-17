-- The owner's LiveKit server, which carries the player views. The API secret is only read by the
-- function named for it.
CREATE TABLE livekit_settings (
    id         INTEGER PRIMARY KEY CHECK (id = 1),
    -- Such as `wss://live.example.com`.
    url        TEXT    NOT NULL,
    api_key    TEXT    NOT NULL,
    api_secret TEXT    NOT NULL,
    version    INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT    NOT NULL
) STRICT;
