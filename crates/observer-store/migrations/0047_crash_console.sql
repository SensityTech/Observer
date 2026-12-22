-- The last lines the console showed of a run before a crash or a hang ended it, its secrets masked
-- already. They go with the crash's record, or before it: the console may show players' addresses.
CREATE TABLE crash_console (
    crash INTEGER PRIMARY KEY REFERENCES crash (id) ON DELETE CASCADE,
    -- [[seq, ts, generation, kind, actor, text, flags]], as the console sends its lines.
    lines TEXT NOT NULL CHECK (json_valid(lines) AND json_type(lines) = 'array')
) STRICT;
