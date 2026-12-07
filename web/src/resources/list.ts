import type { ResourceOrigin } from '../api/generated/ResourceOrigin';
import type { ResourceRow } from '../api/generated/ResourceRow';

export const FILTERS = ['all', 'started', 'stopped', 'failed', 'warned'] as const;
export type Filter = (typeof FILTERS)[number];

/** FXServer said it could not start the resource, and has not started it since. */
export const didNotStart = (row: ResourceRow) => row.failedAt !== null && row.state !== 'started';

/**
 * Whether a resource shows under a filter. One FXServer could not start is not counted with the
 * stopped ones: someone stopped those, or nothing ever started them.
 */
export const passes = (row: ResourceRow, filter: Filter) => {
    switch (filter) {
        case 'all':
            return true;
        case 'started':
            return row.state === 'started';
        case 'stopped':
            return row.state === 'stopped' && !didNotStart(row);
        case 'failed':
            return didNotStart(row);
        case 'warned':
            return row.warnings !== null;
    }
};

/** How many resources each filter shows. */
export const countByFilter = (rows: readonly ResourceRow[]): Record<Filter, number> => {
    const counts: Record<Filter, number> = { all: 0, started: 0, stopped: 0, failed: 0, warned: 0 };
    for (const row of rows) {
        for (const filter of FILTERS) {
            if (passes(row, filter)) {
                counts[filter] += 1;
            }
        }
    }
    return counts;
};

/** How the list goes: by folder, or every folder together with the costliest first. */
export const ORDERS = ['folder', 'cost'] as const;
export type ListOrder = (typeof ORDERS)[number];

/** Whether a row shows under the search, `needle` already lowered. */
const found = (row: { name: string }, needle: string) => row.name.toLowerCase().includes(needle);

/** The resources the filter and the search keep, in the order they came. */
export const keptRows = (rows: readonly ResourceRow[], filter: Filter, find: string): ResourceRow[] => {
    const needle = find.trim().toLowerCase();
    return rows.filter((row) => passes(row, filter) && found(row, needle));
};

/** What a list groups by folder: a resource FXServer lists, or one read from its folder. */
type Foldered = { name: string; folder: string; origin: ResourceOrigin };

/** The resources of one folder. */
export type Group<Row extends Foldered = ResourceRow> = {
    /** What tells the group from the others, for a list's key and a remembered fold. */
    key: string;
    /** The folder as it reads on disk: `resources`, `[core]/[ox]`, `system_resources`. */
    folder: string;
    origin: ResourceOrigin;
    /** Those the filter and the search keep, in name order. */
    rows: Row[];
    /** Of every resource of the folder, whatever is shown: started, or that the cfg starts. */
    started: number;
    total: number;
};

/** The folder that holds the build's own resources, and the server's at their root. */
const ROOTS: Record<ResourceOrigin, string> = { server: 'resources', build: 'system_resources' };

const folderOf = (row: Foldered) =>
    row.origin === 'build'
        ? row.folder === ''
            ? ROOTS.build
            : `${ROOTS.build}/${row.folder}`
        : row.folder === ''
          ? ROOTS.server
          : row.folder;

/**
 * The rows by folder, as `keep` and the search leave them: the root of the server's `resources`
 * first, its categories by name, then the build's own. A folder left with nothing to show is left
 * out.
 */
export const groupRows = <Row extends Foldered>(
    rows: readonly Row[],
    keep: (row: Row) => boolean,
    started: (row: Row) => boolean,
    find: string,
): Group<Row>[] => {
    const needle = find.trim().toLowerCase();
    const groups = new Map<string, Group<Row>>();
    for (const row of rows) {
        const key = `${row.origin}:${row.folder}`;
        let group = groups.get(key);
        if (group === undefined) {
            group = { key, folder: folderOf(row), origin: row.origin, rows: [], started: 0, total: 0 };
            groups.set(key, group);
        }
        group.total += 1;
        group.started += started(row) ? 1 : 0;
        if (keep(row) && found(row, needle)) {
            group.rows.push(row);
        }
    }
    const rank = (group: Group<Row>) =>
        group.origin === 'build' ? 2 : group.folder === ROOTS.server ? 0 : 1;
    return [...groups.values()]
        .filter((group) => group.rows.length > 0)
        .toSorted(
            (a, b) => rank(a) - rank(b) || a.folder.localeCompare(b.folder, 'en', { sensitivity: 'base' }),
        );
};

/** FXServer's list by folder, as the filter and the search leave it. */
export const groupByFolder = (rows: readonly ResourceRow[], filter: Filter, find: string): Group[] =>
    groupRows(
        rows,
        (row) => passes(row, filter),
        (row) => row.state === 'started',
        find,
    );
