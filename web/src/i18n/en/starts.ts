import type { StartKind } from '../../api/generated/StartKind';
import { addWords } from '../catalog';
import { count } from '../en';
import { formatNumber } from '../format';

export const starts = {
    title: 'Starts',
    lead: 'How long FXServer took to start, start by start, and what each resource took of it. The latest sixty starts are kept, each set beside the one before.',
    none: 'No start is recorded yet. Observer keeps the times of each start of FXServer from the next one.',
    tiles: {
        last: 'Last start',
        lastNone: 'not ready yet',
        lastAbout: (change: string) => `${change} on the one before`,
        lastFirst: 'the first one kept',
        median: 'Median start',
        medianAbout: (total: number) => `over the last ${formatNumber('en', total)}`,
        slowest: 'Slowest resource',
        slowestAbout: (resource: string) => `${resource}, in the last start`,
        slowestNone: 'none timed',
        failed: 'Did not start',
        failedUnit: (resources: number) => (resources === 1 ? 'resource' : 'resources'),
        failedAbout: 'in the last start',
    },
    seconds: 's',
    chart: 'Each start, oldest to newest',
    chartRestarted: 'Started or restarted',
    chartRecovery: 'After a crash',
    chartShown: 'Shown below',
    chartLabel: (total: number, last: string) =>
        `${count(total, { one: 'start', other: 'starts' })}, the last one ${last}`,
    kinds: { requested: 'Started', restart: 'Restart', recovery: 'After a crash' } satisfies Record<
        StartKind,
        string
    >,
    list: 'Starts',
    kept: (total: number) => `${formatNumber('en', total)} kept`,
    showAll: (total: number) => `Show all ${formatNumber('en', total)}`,
    show: (when: string) => `Show the start of ${when}`,
    columns: {
        when: 'When',
        kind: 'How',
        build: 'Build',
        took: 'Took',
        resources: 'Resources',
        slowest: 'Slowest',
    },
    failedChip: (resources: number) => `${formatNumber('en', resources)} failed`,
    didNotStartChip: (resources: number) => `${formatNumber('en', resources)} did not start`,
    resources: (resources: number) => count(resources, { one: 'resource', other: 'resources' }),
    heading: (when: string) => `Start of ${when}`,
    meta: {
        build: (build: number) => `build ${build}`,
        started: (resources: number, failed: number) =>
            failed === 0
                ? count(resources, { one: 'resource', other: 'resources' })
                : `${count(resources, { one: 'resource', other: 'resources' })}, ${formatNumber('en', failed)} did not start`,
        cut: 'more resources started than are kept',
    },
    compare: 'Compared with',
    before: (when: string) => `${when} (before it)`,
    nothingBefore: 'No start before it is kept.',
    sort: 'Sort',
    sorts: { change: 'By change', time: 'By time', order: 'In start order' },
    cols: { resource: 'Resource', time: 'Time', before: 'Before', change: 'Change' },
    didNotStart: 'Did not start',
    new: 'New',
    failedBefore: 'Failed before',
    same: '±0',
    slower: (change: string) => `${change} slower`,
    faster: (change: string) => `${change} faster`,
    beforeAt: (time: string) => `before ${time}`,
    gone: 'Gone since that start:',
    footnote:
        "A resource's time is what FXServer's console showed: from what it said before to the line that says the resource started. Resources start one after the other; one with no server script starts almost at once.",
};

addWords({ starts });
