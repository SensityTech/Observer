import { copiesOf } from '../api/backups';
import type { ArtifactNotice } from '../api/generated/ArtifactNotice';
import type { BackupError } from '../api/generated/BackupError';
import type { BackupRunsPage } from '../api/generated/BackupRunsPage';
import type { LiveSample } from '../api/generated/LiveSample';
import type { ServerStatus } from '../api/generated/ServerStatus';
import type { StateCause } from '../api/generated/StateCause';
import { backupTrouble } from '../backups/trouble';
import { diskOf, nearlyFull } from '../metrics/disk';

/** What staff away from the panel hear of. */
export type NotifyKind =
    | 'crash'
    | 'hang'
    | 'restartFailed'
    | 'unreachable'
    | 'probationFailed'
    | 'backupFailed'
    | 'backupPartial'
    | 'stateCopyLate'
    | 'diskFull';

export type NotifyEvent = {
    kind: NotifyKind;
    /** The same for every tab that sees the event, so that the browser shows it once. */
    tag: string;
    /** `sv_projectName`, as of the last run that set it. */
    server: string | null;
    /** For a crash loop: the crashes in a row. */
    failures: number | null;
    /** For a build: the one that failed, and the one FXServer went back to. */
    build: number | null;
    other: number | null;
    /** For a backup: how many destinations hold it, and what went wrong. */
    copies: { stored: number; total: number } | null;
    problem: BackupError | null;
    /** For a disk: the bytes left on it. */
    free: number | null;
};

/** The ends of a start that never got FXServer running. */
const FAILED_STARTS = new Set<StateCause['kind']>(['spawnFailed', 'bindError', 'licenceRejected']);

const event = (kind: NotifyKind, tag: string, fields: Partial<NotifyEvent> = {}): NotifyEvent => ({
    kind,
    tag: `observer:${kind}:${tag}`,
    server: null,
    failures: null,
    build: null,
    other: null,
    copies: null,
    problem: null,
    free: null,
    ...fields,
});

/**
 * What FXServer's move from `previous` to `next` tells staff, if anything. The first status seen
 * is not news, nor is one that only repeats the state it was in.
 */
export const serverEvent = (previous: ServerStatus | null, next: ServerStatus): NotifyEvent | null => {
    if (previous === null || (previous.state === next.state && previous.since === next.since)) {
        return null;
    }
    const entered = previous.state !== next.state;
    const fields = { server: next.name };
    switch (next.state) {
        case 'crashed':
            return entered ? event('crash', next.since, fields) : null;
        case 'hung':
            return entered ? event('hang', next.since, fields) : null;
        case 'crashLoop':
            return entered
                ? event('restartFailed', next.since, {
                      ...fields,
                      failures: next.cause?.kind === 'crashLoop' ? next.cause.failures : null,
                  })
                : null;
        case 'stopped':
            return next.cause !== null && FAILED_STARTS.has(next.cause.kind)
                ? event('restartFailed', next.since, fields)
                : null;
        case 'degraded':
            return entered ? event('unreachable', next.since, fields) : null;
        default:
            return null;
    }
};

/**
 * A build that failed its probation, once: the notice stays until someone picks a build, and the
 * first one seen is not news.
 */
export const buildEvent = (
    previous: ArtifactNotice | null | undefined,
    next: ArtifactNotice | null,
): NotifyEvent | null => {
    if (previous === undefined || next === null) {
        return null;
    }
    if (next.kind !== 'rolledBack' && next.kind !== 'probationFailed') {
        return null;
    }
    if (previous !== null && previous.kind === next.kind && previous.at === next.at) {
        return null;
    }
    return event('probationFailed', next.at, { build: next.build, other: next.other });
};

/** The last backup of the database, once it ended without reaching every destination. */
export const backupEvent = (
    previous: BackupRunsPage | null,
    next: BackupRunsPage,
    now: number,
): NotifyEvent | null => {
    const run = backupTrouble(next.runs, now);
    if (
        previous === null ||
        run === null ||
        previous.runs.some((seen) => seen.id === run.id && seen.outcome !== null)
    ) {
        return null;
    }
    return event(run.outcome === 'partial' ? 'backupPartial' : 'backupFailed', String(run.id), {
        copies: copiesOf(run),
        problem: run.error,
    });
};

/** Observer's own daily copy, once it is late. */
export const stateCopyEvent = (previous: BackupRunsPage | null, next: BackupRunsPage): NotifyEvent | null =>
    previous !== null && next.stateCopy.late && !previous.stateCopy.late
        ? event('stateCopyLate', next.stateCopy.at ?? 'never')
        : null;

/**
 * The disk, as a sample finds it nearly full while the one before did not. `full` is what the next
 * sample is weighed against: `was` again when this one measured no disk.
 */
export const diskEvent = (
    was: boolean | null,
    sample: LiveSample,
): { event: NotifyEvent | null; full: boolean | null } => {
    const disk = diskOf(sample);
    if (disk === null) {
        return { event: null, full: was };
    }
    const full = nearlyFull(disk, was === true);
    return {
        event: was === false && full ? event('diskFull', String(sample.ts), { free: disk.free }) : null,
        full,
    };
};
