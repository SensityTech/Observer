-- A drop FXServer reported whose player its next player list still showed, under the same net id
-- and licence: the drop may not have happened. Counted per quarter like the drops themselves.
ALTER TABLE player_session ADD COLUMN still_listed INTEGER NOT NULL DEFAULT 0 CHECK (still_listed IN (0, 1));
ALTER TABLE drop_15m ADD COLUMN still_listed INTEGER NOT NULL DEFAULT 0;
