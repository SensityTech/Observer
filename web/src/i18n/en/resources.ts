import type { ReactNode } from 'react';
import type { DiskCfg } from '../../api/generated/DiskCfg';
import type { DiskProblem } from '../../api/generated/DiskProblem';
import type { DiskStart } from '../../api/generated/DiskStart';
import type { LiveChangeKind } from '../../api/generated/LiveChangeKind';
import type { ResourceState } from '../../api/generated/ResourceState';
import type { ResourceVerb } from '../../api/resources';
import type { DiskFilter } from '../../resources/disk';
import type { Filter as ResourceFilter, ListOrder } from '../../resources/list';
import { addWords } from '../catalog';
import { count, list } from '../en';
import { formatNumber } from '../format';

export const resources = {
    title: 'Resources',
    lead: 'Every resource FXServer knows, as it stands now. What is started or stopped here lasts until the next restart: the cfg decides what starts with the server.',
    rescan: 'Rescan',
    filtersLabel: 'Which resources show',
    filters: {
        all: 'All',
        started: 'Started',
        stopped: 'Stopped',
        failed: 'Did not start',
        warned: 'With warnings',
    } satisfies Record<ResourceFilter, string>,
    find: 'Find a resource',
    noMatch: 'No resource matches.',
    none: 'FXServer knows no resource.',
    orderLabel: 'Order of the list',
    orders: { folder: 'By folder', cost: 'By server time' } satisfies Record<ListOrder, string>,
    cost: {
        about: (span: string) =>
            `Server time is how long the Lua threads of each started resource ran themselves, a second, over the last ${span}, as Debug times them.`,
        aboutCapture: (at: string) =>
            ` A resource whose threads Debug does not time shows its time in the profiler's capture of ${at}.`,
        threadsPage: 'Threads',
        figure: (ms: string) => `${ms} ms/s`,
        fromCapture: 'profiler',
        threads: (ms: string, span: string) =>
            `Its Lua threads ran ${ms} ms a second themselves, over the last ${span}.`,
        capture: (ms: string, at: string, ticks: string) =>
            `In the profiler's capture of ${at}, over ${ticks} ticks: ${ms} ms a second, its ticks and its events.`,
        paused: 'Its timing paused for a while: its threads ran at least that long.',
        doubt: 'A report of it held more time than its second could: the figure is in doubt.',
        ranked: 'Every folder',
        label: 'Server time',
    },
    states: {
        started: 'Started',
        starting: 'Starting',
        stopped: 'Stopped',
        stopping: 'Stopping',
        unknown: 'State unknown',
    } satisfies Record<ResourceState, string>,
    didNotStart: 'Did not start',
    folder: {
        started: (started: number, total: number) =>
            `${formatNumber('en', started)} of ${formatNumber('en', total)} started`,
        build: 'FXServer’s own',
    },
    verbs: { start: 'Start', stop: 'Stop', restart: 'Restart' } satisfies Record<ResourceVerb, string>,
    actionsOn: (name: string) => `Actions on ${name}`,
    consoleOnly: 'Console only',
    consoleOnlyTip:
        'Observer names a resource in a console command only by letters, digits, _, . and -. Start and stop this one from the console.',
    ago: (duration: string | null) => (duration === null ? 'just now' : `${duration} ago`),
    last: {
        started: 'started',
        stopped: 'stopped',
        restarted: 'restarted',
    } satisfies Record<LiveChangeKind, string>,
    // `stopped with ox_lib, 2 min ago`: the resource it depends on, which FXServer stopped first.
    happened: (what: string, by: string | null, along: string | null, ago: string) => {
        const how = [along !== null && `with ${along}`, by !== null && `by ${by}`]
            .filter((part) => part !== false)
            .join(' ');
        return how === '' ? `${what} ${ago}` : `${what} ${how}, ${ago}`;
    },
    couldNotStart: (ago: string) => `FXServer could not start it, ${ago}`,
    asked: {
        start: (by: string) => `start asked by ${by}`,
        stop: (by: string) => `stop asked by ${by}`,
        restart: (by: string) => `restart asked by ${by}`,
    } satisfies Record<ResourceVerb, (by: string) => string>,
    warnings: (value: number) => count(value, { one: 'warning', other: 'warnings' }),
    warned: (times: number) =>
        times === 1
            ? 'FXServer warned once as it started it:'
            : `FXServer warned ${formatNumber('en', times)} times as it started it:`,
    heavy: (files: number, oversized: number) => {
        const streamed = count(files, { one: 'streamed file is', other: 'streamed files are' });
        if (oversized >= files) {
            return `${streamed} oversized`;
        }
        return oversized === 0
            ? `${streamed} heavy`
            : `${streamed} heavy, ${formatNumber('en', oversized)} of them oversized`;
    },
    missing: (files: number) =>
        `${count(files, { one: 'file its manifest names is', other: 'files its manifest names are' })} missing`,
    otherWarnings: (value: number) =>
        `${count(value, { one: 'other warning', other: 'other warnings' })}, in the console`,
    restartTitle: (name: ReactNode): ReactNode => ['Restart ', name, '?'],
    stopTitle: (name: ReactNode): ReactNode => ['Stop ', name, '?'],
    restartStops: (dependants: number, name: ReactNode): ReactNode => [
        'When FXServer stops a resource, it stops every resource that depends on it too, and does not start them again. ',
        count(dependants, { one: 'started resource depends', other: 'started resources depend' }),
        ' on ',
        name,
        ':',
    ],
    stopStops: (dependants: number, name: ReactNode): ReactNode => [
        'When FXServer stops a resource, it stops every resource that depends on it too. ',
        count(dependants, { one: 'started resource depends', other: 'started resources depend' }),
        ' on ',
        name,
        dependants === 1 ? ' and stops with it:' : ' and stop with it:',
    ],
    again: (dependants: number, name: string) =>
        dependants === 1 ? `Start it again once ${name} is back` : `Start them again once ${name} is back`,
    againHint: (dependants: number) =>
        dependants === 1
            ? 'Without it the resource stays stopped until someone starts it, or the server restarts.'
            : 'Without it they stay stopped until someone starts them, or the server restarts.',
    stayStopped: (dependants: number) =>
        dependants === 1
            ? 'It stays stopped until someone starts it, or the server restarts.'
            : 'They stay stopped until someone starts them, or the server restarts.',
    confirmRestart: (name: string, total: number) =>
        total > 1 ? `Restart ${formatNumber('en', total)} resources` : `Restart ${name}`,
    confirmStop: (name: string, total: number) =>
        total > 1 ? `Stop ${formatNumber('en', total)} resources` : `Stop ${name}`,
    rescanned: {
        nothing: 'FXServer read its folders again: nothing new.',
        found: (what: ReactNode): ReactNode => ['FXServer read its folders again: ', what, '.'],
        added: (value: number) => count(value, { one: 'new resource', other: 'new resources' }),
        more: (value: number) => `${formatNumber('en', value)} more`,
        changed: (value: number) => count(value, { one: 'changed manifest', other: 'changed manifests' }),
        and: ', and ',
    },
    ordering: {
        start: (name: string) => `Starting ${name}`,
        stop: (name: string) => `Stopping ${name}`,
        restart: (name: string) => `Restarting ${name}`,
    } satisfies Record<ResourceVerb, (name: string) => string>,
    rescanning: 'The rescan',
    orderFailed: (what: string, why: string) => `${what} did not go through. ${why}`,
    truncated: (listed: number) =>
        `FXServer knows more resources than the ${formatNumber('en', listed)} listed here.`,
    unavailable: 'The resources show again once the live link is back.',
    disk: {
        lead: 'FXServer is stopped. This is its server folder as FXServer would read it at its next start: none of these resources runs.',
        build: 'The build’s own resources show once it runs.',
        readAgain: 'Read again',
        readFailed: 'The server folder could not be read.',
        filters: {
            all: 'All',
            starts: 'Start with the cfg',
            notStarted: 'Not started',
            problems: 'Problems',
        } satisfies Record<DiskFilter, string>,
        notRunning: 'Not running',
        starts: {
            starts: 'Starts with the cfg',
            notStarted: 'The cfg does not start it',
            refused: 'FXServer refuses its manifest',
            noManifest: 'No fxmanifest.lua: FXServer does not load it',
            duplicate: 'Another folder has its name: FXServer loads the one it finds first',
        } satisfies Record<DiskStart, string>,
        folder: (starts: number, total: number) =>
            `${formatNumber('en', starts)} of ${formatNumber('en', total)} start`,
        cfg: {
            incomplete: 'The cfg runs a file Observer could not read: more may start than this list says.',
            unreadable: 'The cfg could not be read, so what starts is not known.',
        } satisfies Record<Exclude<DiskCfg, 'read'>, string>,
        missing: (names: string[]) =>
            `The cfg starts ${list(names)}, which no folder holds: FXServer will say it cannot find ${names.length === 1 ? 'it' : 'them'}.`,
        truncated: (listed: number) =>
            `The folder holds more resources than the ${formatNumber('en', listed)} listed here.`,
        none: 'The server folder holds no resource.',
        problems: {
            launchNotConfigured:
                'Set the server up first: its resources show here once Observer knows its folder.',
            folderUnreadable: 'The server folder could not be read: its resources show once FXServer runs.',
            unsupportedGame:
                'Observer reads the folders of GTA V servers only: this server’s resources show once FXServer runs.',
        } satisfies Record<DiskProblem, string>,
    },
    empty: {
        stopped: {
            title: 'The server is not running',
            text: 'Its resources show here once it has started and run its cfg.',
        },
        starting: {
            title: 'The server is starting',
            text: (up: number | null, total: number | null) => {
                if (up === null) {
                    return 'Its resources show here once its cfg has run.';
                }
                return total === null
                    ? `Its resources show here once its cfg has run: ${count(up, { one: 'is', other: 'are' })} up so far.`
                    : `Its resources show here once its cfg has run: ${formatNumber('en', up)} of ${formatNumber('en', total)} are up so far.`;
            },
        },
        unreported: {
            title: 'FXServer has not listed its resources',
            text: 'The list comes from Observer’s bridge once the cfg has run. If it stays away, the bridge is not reporting: the Overview says what the server is doing.',
        },
    },
};

addWords({ resources });
