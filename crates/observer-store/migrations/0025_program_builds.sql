-- cfx-server, the server of FiveM for GTAV Enhanced, has builds of its own and a numbering of its
-- own: build 182 on 2026-12-06. What Observer keeps about builds is kept for each server program
-- apart, FXServer's rows being those there were. Cfx.re's CDN names no commit and no branch.

CREATE TABLE artifact_state_by_program (
    server_id         TEXT    NOT NULL,
    program           TEXT    NOT NULL CHECK (program IN ('fxServer', 'cfxServer')),
    selected_build    INTEGER CHECK (selected_build BETWEEN 1 AND 9999999),
    pending_build     INTEGER CHECK (pending_build BETWEEN 1 AND 9999999),
    pending_by        TEXT,
    pending_at        TEXT,
    last_healthy      INTEGER CHECK (last_healthy BETWEEN 1 AND 9999999),
    last_healthy_at   TEXT,
    probation_build   INTEGER CHECK (probation_build BETWEEN 1 AND 9999999),
    probation_from    INTEGER CHECK (probation_from BETWEEN 1 AND 9999999),
    highest_run       INTEGER CHECK (highest_run BETWEEN 1 AND 9999999),
    notice_kind       TEXT    CHECK (notice_kind IN ('rolledBack', 'probationFailed', 'pendingDropped')),
    notice_build      INTEGER CHECK (notice_build BETWEEN 1 AND 9999999),
    notice_other      INTEGER CHECK (notice_other BETWEEN 1 AND 9999999),
    notice_reason     TEXT,
    notice_at         TEXT,
    -- FXServer's alone: the folder of the launch settings from before builds lived in Observer's.
    legacy_build_path TEXT    CHECK (program = 'fxServer' OR legacy_build_path IS NULL),
    version           INTEGER NOT NULL DEFAULT 1,
    updated_at        TEXT    NOT NULL,
    PRIMARY KEY (server_id, program),
    CHECK ((pending_build IS NULL) = (pending_by IS NULL) AND (pending_by IS NULL) = (pending_at IS NULL)),
    CHECK ((last_healthy IS NULL) = (last_healthy_at IS NULL)),
    CHECK (probation_build IS NOT NULL OR probation_from IS NULL),
    CHECK ((notice_kind IS NULL) = (notice_build IS NULL) AND (notice_build IS NULL) = (notice_reason IS NULL)
        AND (notice_reason IS NULL) = (notice_at IS NULL)),
    CHECK (notice_kind IS NOT NULL OR notice_other IS NULL)
) STRICT, WITHOUT ROWID;

INSERT INTO artifact_state_by_program (server_id, program, selected_build, pending_build, pending_by,
        pending_at, last_healthy, last_healthy_at, probation_build, probation_from, highest_run,
        notice_kind, notice_build, notice_other, notice_reason, notice_at, legacy_build_path, version,
        updated_at)
    SELECT server_id, 'fxServer', selected_build, pending_build, pending_by, pending_at, last_healthy,
        last_healthy_at, probation_build, probation_from, highest_run, notice_kind, notice_build,
        notice_other, notice_reason, notice_at, legacy_build_path, version, updated_at
    FROM artifact_state;
DROP TABLE artifact_state;
ALTER TABLE artifact_state_by_program RENAME TO artifact_state;

CREATE TABLE artifact_builds_by_program (
    program        TEXT    NOT NULL CHECK (program IN ('fxServer', 'cfxServer')),
    platform       TEXT    NOT NULL CHECK (platform IN ('windows', 'linux')),
    build          INTEGER NOT NULL CHECK (build BETWEEN 1 AND 9999999),
    commit_sha     TEXT    CHECK (commit_sha IS NULL OR length(commit_sha) = 40),
    branch         TEXT    CHECK (branch IS NULL OR length(branch) BETWEEN 1 AND 200),
    url            TEXT    NOT NULL,
    published_at   TEXT,
    size           INTEGER CHECK (size >= 0),
    first_seen_at  TEXT    NOT NULL,
    last_listed_at TEXT    NOT NULL,
    PRIMARY KEY (program, platform, build)
) STRICT, WITHOUT ROWID;

INSERT INTO artifact_builds_by_program (program, platform, build, commit_sha, branch, url, published_at,
        size, first_seen_at, last_listed_at)
    SELECT 'fxServer', platform, build, commit_sha, branch, url, published_at, size, first_seen_at,
        last_listed_at
    FROM artifact_builds;
DROP TABLE artifact_builds;
ALTER TABLE artifact_builds_by_program RENAME TO artifact_builds;

CREATE TABLE artifact_fingerprints_by_program (
    program        TEXT    NOT NULL CHECK (program IN ('fxServer', 'cfxServer')),
    platform       TEXT    NOT NULL CHECK (platform IN ('windows', 'linux')),
    build          INTEGER NOT NULL CHECK (build BETWEEN 1 AND 9999999),
    archive_sha256 TEXT    NOT NULL
        CHECK (length(archive_sha256) = 64 AND archive_sha256 NOT GLOB '*[^0-9a-f]*'),
    first_at       TEXT    NOT NULL,
    PRIMARY KEY (program, platform, build)
) STRICT, WITHOUT ROWID;

INSERT INTO artifact_fingerprints_by_program (program, platform, build, archive_sha256, first_at)
    SELECT 'fxServer', platform, build, archive_sha256, first_at FROM artifact_fingerprints;
DROP TABLE artifact_fingerprints;
ALTER TABLE artifact_fingerprints_by_program RENAME TO artifact_fingerprints;
