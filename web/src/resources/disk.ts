import type { DiskResource } from '../api/generated/DiskResource';
import type { DiskStart } from '../api/generated/DiskStart';
import { groupRows, type Group } from './list';

export const DISK_FILTERS = ['all', 'starts', 'notStarted', 'problems'] as const;
export type DiskFilter = (typeof DISK_FILTERS)[number];

/** FXServer would not load it, or would refuse to start it. */
const PROBLEMS: ReadonlySet<DiskStart> = new Set(['refused', 'noManifest', 'duplicate'] as const);

export const passesDisk = (row: DiskResource, filter: DiskFilter) => {
    switch (filter) {
        case 'all':
            return true;
        case 'starts':
            return row.start === 'starts';
        case 'notStarted':
            return row.start === 'notStarted';
        case 'problems':
            return PROBLEMS.has(row.start);
    }
};

export const isProblem = (row: DiskResource) => PROBLEMS.has(row.start);

/** How many resources each filter shows. */
export const countDisk = (rows: readonly DiskResource[]): Record<DiskFilter, number> => {
    const counts: Record<DiskFilter, number> = { all: 0, starts: 0, notStarted: 0, problems: 0 };
    for (const row of rows) {
        for (const filter of DISK_FILTERS) {
            if (passesDisk(row, filter)) {
                counts[filter] += 1;
            }
        }
    }
    return counts;
};

export type DiskRow = DiskResource & { origin: 'server' };

/**
 * The folder's resources by folder, as the filter and the search leave them. They are all the
 * server's: the build's own show once FXServer runs.
 */
export const groupDisk = (
    rows: readonly DiskResource[],
    filter: DiskFilter,
    find: string,
): Group<DiskRow>[] =>
    groupRows(
        rows.map((row): DiskRow => ({ ...row, origin: 'server' })),
        (row) => passesDisk(row, filter),
        (row) => row.start === 'starts',
        find,
    );
