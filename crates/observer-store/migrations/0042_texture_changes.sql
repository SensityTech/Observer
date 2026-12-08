-- The texture optimiser changes texture dictionaries through the tools' journal: a change's file may
-- now be a `.ytd`, whose entries are its textures, each halved some times rather than taken out.
-- SQLite changes no CHECK in place: the table is made again, its rows and indexes as they were.

CREATE TABLE tool_changes_new (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    server_id         TEXT    NOT NULL,
    tool              TEXT    NOT NULL CHECK (length(tool) BETWEEN 1 AND 64),
    -- The server folder's final path when the record opened, and its identity (volume and file
    -- id), which heal and undo go by: a folder moved, or reached by another path, is the same one.
    folder_path       TEXT    NOT NULL,
    folder_id         TEXT    NOT NULL CHECK (length(folder_id) > 0),
    -- Relative to the server folder, with '/'.
    path              TEXT    NOT NULL CHECK (length(path) > 0),
    resource          TEXT    NOT NULL,
    format            TEXT    NOT NULL CHECK (format IN ('ytyp', 'modelInfo', 'ytd')),
    original_sha256   TEXT    NOT NULL
        CHECK (length(original_sha256) = 64 AND original_sha256 NOT GLOB '*[^0-9a-f]*'),
    -- What the file holds while the change is applied; NULL until the first write lands.
    patched_sha256    TEXT    CHECK (patched_sha256 IS NULL
        OR (length(patched_sha256) = 64 AND patched_sha256 NOT GLOB '*[^0-9a-f]*')),
    -- [{ "index", "hash", "name", "keeper": { "path", "format", "index", "sha256" }, "run" }], or for
    -- a texture dictionary [{ "index", "hash", "name", "keeper": null, "levels", "run" }].
    removals          TEXT    NOT NULL DEFAULT '[]'
        CHECK (json_valid(removals) AND json_type(removals) = 'array'),
    state             TEXT    NOT NULL CHECK (state IN ('pending', 'applied', 'closed')),
    -- While a write is under way: the temporary file's name in the changed file's folder (also in
    -- file_uploads, so that a start removes a leftover), what the file holds once the rename
    -- lands, every entry out by then, and the run writing.
    pending_temporary TEXT    CHECK (pending_temporary IS NULL OR length(pending_temporary) > 0),
    pending_sha256    TEXT    CHECK (pending_sha256 IS NULL
        OR (length(pending_sha256) = 64 AND pending_sha256 NOT GLOB '*[^0-9a-f]*')),
    pending_removals  TEXT    CHECK (pending_removals IS NULL
        OR (json_valid(pending_removals) AND json_type(pending_removals) = 'array')),
    pending_run       INTEGER REFERENCES tool_runs (id),
    close_reason      TEXT    CHECK (close_reason IN ('undone', 'healed', 'stale', 'restored', 'abandoned')),
    opened_run        INTEGER NOT NULL REFERENCES tool_runs (id),
    -- The run of the latest write that landed.
    changed_run       INTEGER REFERENCES tool_runs (id),
    closed_run        INTEGER REFERENCES tool_runs (id),
    opened_at         TEXT    NOT NULL,
    changed_at        TEXT,
    closed_at         TEXT,
    CHECK ((pending_temporary IS NULL) = (pending_sha256 IS NULL)
        AND (pending_sha256 IS NULL) = (pending_removals IS NULL)
        AND (pending_removals IS NULL) = (pending_run IS NULL)),
    CHECK ((state = 'pending') = (pending_temporary IS NOT NULL)),
    CHECK ((state = 'closed') = (close_reason IS NOT NULL)
        AND (close_reason IS NULL) = (closed_run IS NULL)
        AND (closed_run IS NULL) = (closed_at IS NULL)),
    CHECK ((changed_run IS NULL) = (changed_at IS NULL)),
    CHECK ((patched_sha256 IS NULL) = (changed_run IS NULL)),
    CHECK (state <> 'applied' OR patched_sha256 IS NOT NULL)
) STRICT;

INSERT INTO tool_changes_new (
    id, server_id, tool, folder_path, folder_id, path, resource, format, original_sha256,
    patched_sha256, removals, state, pending_temporary, pending_sha256, pending_removals,
    pending_run, close_reason, opened_run, changed_run, closed_run, opened_at, changed_at,
    closed_at)
SELECT
    id, server_id, tool, folder_path, folder_id, path, resource, format, original_sha256,
    patched_sha256, removals, state, pending_temporary, pending_sha256, pending_removals,
    pending_run, close_reason, opened_run, changed_run, closed_run, opened_at, changed_at,
    closed_at
FROM tool_changes;

DROP TABLE tool_changes;
ALTER TABLE tool_changes_new RENAME TO tool_changes;

CREATE UNIQUE INDEX tool_changes_open ON tool_changes (server_id, tool, folder_id, path)
    WHERE state IN ('pending', 'applied');
CREATE INDEX tool_changes_state ON tool_changes (state, closed_at);
-- The foreign keys' own: a run is deleted only once no change names it.
CREATE INDEX tool_changes_opened_run ON tool_changes (opened_run);
CREATE INDEX tool_changes_changed_run ON tool_changes (changed_run);
CREATE INDEX tool_changes_closed_run ON tool_changes (closed_run);
CREATE INDEX tool_changes_pending_run ON tool_changes (pending_run);
