-- Whether Discord said, at the account's last sign-in or confirmation through it, that the Discord
-- user has two-factor authentication on. Discord tells only then: 0 until a sign-in says so.
ALTER TABLE users ADD COLUMN discord_two_factor INTEGER NOT NULL DEFAULT 0
    CHECK (discord_two_factor IN (0, 1));
