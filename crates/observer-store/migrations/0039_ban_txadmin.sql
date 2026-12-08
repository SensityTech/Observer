-- The id txAdmin gave a ban taken in from its players database, so that importing the file again
-- finds it rather than making it twice. Bans made in Observer have none.
ALTER TABLE ban ADD COLUMN txadmin_id TEXT CHECK (txadmin_id IS NULL OR length(txadmin_id) = 9);
CREATE UNIQUE INDEX ban_by_txadmin_id ON ban (txadmin_id) WHERE txadmin_id IS NOT NULL;
