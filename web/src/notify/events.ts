import type { ArtifactNotice } from '../api/generated/ArtifactNotice';
import type { ServerStatus } from '../api/generated/ServerStatus';
import type { StateCause } from '../api/generated/StateCause';

/** What staff away from the panel hear of. */
export type NotifyKind = 'crash' | 'hang' | 'restartFailed' | 'unreachable' | 'probationFailed';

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
