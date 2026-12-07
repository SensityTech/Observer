-- The language each account reads the panel in, once it picks one. Until then the panel keeps the
-- browser's choice, English by default.
ALTER TABLE users ADD COLUMN language TEXT CHECK (language IN ('en', 'fr'));
