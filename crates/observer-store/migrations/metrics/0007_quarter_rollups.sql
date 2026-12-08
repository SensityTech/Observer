-- Drops and time played per quarter of an hour, so that a day of a time zone that is not on whole
-- hours (India, Newfoundland, Nepal) starts where it does. `quarter` is its start in Unix seconds.
-- An hour is still rolled up whole: `drop_rolled` keeps hours.
CREATE TABLE drop_15m (
    quarter        INTEGER NOT NULL,
    category       TEXT    NOT NULL,
    kind           TEXT    NOT NULL,
    subject        INTEGER NOT NULL DEFAULT 0,
    drops          INTEGER NOT NULL,
    incident_drops INTEGER NOT NULL,
    incidents      INTEGER NOT NULL,
    phased         INTEGER NOT NULL,
    loading        INTEGER NOT NULL,
    PRIMARY KEY (quarter, category, kind, subject)
) STRICT, WITHOUT ROWID;

CREATE TABLE exposure_15m (
    quarter   INTEGER PRIMARY KEY,
    player_ms INTEGER NOT NULL CHECK (player_ms >= 0),
    sessions  INTEGER NOT NULL CHECK (sessions >= 0)
) STRICT;

-- An hour rolled up before keeps its counts on its first quarter: its sessions may be gone.
INSERT INTO drop_15m (quarter, category, kind, subject, drops, incident_drops, incidents, phased, loading)
    SELECT hour, category, kind, subject, drops, incident_drops, incidents, phased, loading FROM drop_1h;
INSERT INTO exposure_15m (quarter, player_ms, sessions) SELECT hour, player_ms, sessions FROM exposure_1h;

-- The hours whose every session is still kept are rolled up again, quarter by quarter.
DELETE FROM drop_rolled
WHERE hour >= coalesce((SELECT (cut_ms + 3599999) / 3600000 * 3600 FROM drop_kept WHERE id = 1), 0);

DROP TABLE drop_1h;
DROP TABLE exposure_1h;
