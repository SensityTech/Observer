-- Following the latest build: the newest build Cfx.re lists is downloaded and applied at the next
-- scheduled restart, under the probation. Off until the owner turns it on.
ALTER TABLE artifact_settings ADD COLUMN follow_latest INTEGER NOT NULL DEFAULT 0
    CHECK (follow_latest IN (0, 1));
