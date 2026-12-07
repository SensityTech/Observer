-- Two rules of the restart schedule: a restart whose time comes while no one is online does not
-- happen, and FXServer's memory past a limit, in megabytes, plans a restart. Both start off.
ALTER TABLE schedule_settings ADD COLUMN skip_when_empty INTEGER NOT NULL DEFAULT 0
    CHECK (skip_when_empty IN (0, 1));
ALTER TABLE schedule_settings ADD COLUMN memory_limit_mb INTEGER NOT NULL DEFAULT 0
    CHECK (memory_limit_mb = 0 OR memory_limit_mb BETWEEN 512 AND 1048576);
