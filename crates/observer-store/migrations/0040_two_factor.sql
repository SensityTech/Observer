-- An account's second factor: an RFC 6238 key in base32, read and written only by the functions
-- named for it, and never sent back once its setup is shown. A key no first code has confirmed yet
-- has no `enabled_at`. `last_step` is the last 30-second step a code was taken for: no code works
-- twice.
CREATE TABLE user_two_factor (
    user_id    INTEGER PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    secret     TEXT    NOT NULL,
    enabled_at TEXT,
    last_step  INTEGER NOT NULL DEFAULT 0,
    created_at TEXT    NOT NULL
) STRICT;

-- The account's recovery codes, kept as their SHA-256 only. A code is deleted as it is used.
CREATE TABLE user_recovery_codes (
    user_id   INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    code_hash BLOB    NOT NULL CHECK (length(code_hash) = 32),
    PRIMARY KEY (user_id, code_hash)
) STRICT, WITHOUT ROWID;
