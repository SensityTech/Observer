-- The occurrence of the schedule a single restart was planned in place of: skipped for it, and back
-- should the single one be cancelled or missed.
ALTER TABLE schedule_plan ADD COLUMN one_off_replaces TEXT
    CHECK (one_off_replaces IS NULL OR one_off_at IS NOT NULL);
-- Whether the schedule's next restart was asked for besides it, however soon after.
ALTER TABLE schedule_plan ADD COLUMN one_off_keeps_next INTEGER NOT NULL DEFAULT 0
    CHECK (one_off_keeps_next = 0 OR (one_off_keeps_next = 1 AND one_off_at IS NOT NULL));
-- Why the single restart happens, as the players are told.
ALTER TABLE schedule_plan ADD COLUMN one_off_message TEXT
    CHECK (one_off_message IS NULL OR one_off_at IS NOT NULL);
