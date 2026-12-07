-- A line's level, a second player it is about, and what each player is to it. The retention of a
-- channel reads its old lines by time.

-- 0 info, 1 success, 2 warning, 3 error.
ALTER TABLE line ADD COLUMN level INTEGER NOT NULL DEFAULT 0 CHECK (level BETWEEN 0 AND 3);
ALTER TABLE line ADD COLUMN player_label TEXT;
ALTER TABLE line ADD COLUMN target_license TEXT;
ALTER TABLE line ADD COLUMN target_name TEXT;
ALTER TABLE line ADD COLUMN target_server_id INTEGER;
ALTER TABLE line ADD COLUMN target_label TEXT;

CREATE INDEX line_target ON line (target_license, id) WHERE target_license IS NOT NULL;
CREATE INDEX line_channel_at ON line (channel, at);
