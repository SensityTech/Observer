// What the Diagnostics page's address may hold: the crash a link sends there.

/** The page's address; a field left out is the page as it opens. */
export type DiagnosticsSearch = {
    /** A crash or a hang, by its number: its details are open, and the page goes to it. */
    crash?: number;
};

/** The address as the page reads it: what is not a number of a record is left out rather than refused. */
export const parseDiagnosticsSearch = (raw: Record<string, unknown>): DiagnosticsSearch => {
    const crash = typeof raw.crash === 'string' && /^\d+$/.test(raw.crash) ? Number(raw.crash) : raw.crash;
    return typeof crash === 'number' && Number.isSafeInteger(crash) && crash > 0 ? { crash } : {};
};
