-- The edition the owner picked at setup: FiveM Legacy, FiveM Enhanced or RedM. Every server saved
-- before ran FXServer; which game it ran was the cfg's to say, as it still is, and the setup tells
-- a RedM owner to pick RedM.
ALTER TABLE launch_settings ADD COLUMN edition TEXT NOT NULL DEFAULT 'fivemLegacy'
    CHECK (edition IN ('fivemLegacy', 'fivemEnhanced', 'redm'));
