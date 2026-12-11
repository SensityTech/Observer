-- The seconds of each slot the server was degraded, and those of each health problem behind it:
-- the main thread stalled, the bridge's heartbeat late, FXServer's watchdog barking, its HTTP
-- endpoint late. NULL while the server was neither online nor degraded. Summed by the rollups like
-- every count, so that a week still says how long the server ran slow.
ALTER TABLE sample_5s ADD COLUMN degraded_s INTEGER;
ALTER TABLE sample_5s ADD COLUMN stalled_s INTEGER;
ALTER TABLE sample_5s ADD COLUMN heartbeat_late_s INTEGER;
ALTER TABLE sample_5s ADD COLUMN watchdog_s INTEGER;
ALTER TABLE sample_5s ADD COLUMN http_late_s INTEGER;

ALTER TABLE sample_1m ADD COLUMN degraded_s_sum INTEGER;
ALTER TABLE sample_1m ADD COLUMN degraded_s_n INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sample_1m ADD COLUMN stalled_s_sum INTEGER;
ALTER TABLE sample_1m ADD COLUMN stalled_s_n INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sample_1m ADD COLUMN heartbeat_late_s_sum INTEGER;
ALTER TABLE sample_1m ADD COLUMN heartbeat_late_s_n INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sample_1m ADD COLUMN watchdog_s_sum INTEGER;
ALTER TABLE sample_1m ADD COLUMN watchdog_s_n INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sample_1m ADD COLUMN http_late_s_sum INTEGER;
ALTER TABLE sample_1m ADD COLUMN http_late_s_n INTEGER NOT NULL DEFAULT 0;

ALTER TABLE sample_1h ADD COLUMN degraded_s_sum INTEGER;
ALTER TABLE sample_1h ADD COLUMN degraded_s_n INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sample_1h ADD COLUMN stalled_s_sum INTEGER;
ALTER TABLE sample_1h ADD COLUMN stalled_s_n INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sample_1h ADD COLUMN heartbeat_late_s_sum INTEGER;
ALTER TABLE sample_1h ADD COLUMN heartbeat_late_s_n INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sample_1h ADD COLUMN watchdog_s_sum INTEGER;
ALTER TABLE sample_1h ADD COLUMN watchdog_s_n INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sample_1h ADD COLUMN http_late_s_sum INTEGER;
ALTER TABLE sample_1h ADD COLUMN http_late_s_n INTEGER NOT NULL DEFAULT 0;
