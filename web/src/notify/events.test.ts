import { describe, expect, it } from 'vitest';

import type { ArtifactNotice } from '../api/generated/ArtifactNotice';
import type { ServerStatus } from '../api/generated/ServerStatus';
import { buildEvent, serverEvent } from './events';

const ONLINE: ServerStatus = {
    state: 'online',
    cause: { kind: 'ready' },
    since: '2026-12-07T08:00:00Z',
    startedAt: '2026-12-07T07:59:00Z',
    generation: 1,
    problems: [],
    build: 35245,
    players: null,
    restartAt: null,
    launch: 'ready',
    name: 'Lab RP',
    port: 30120,
    start: null,
    stopHolders: [],
    stop: null,
};

const moved = (state: ServerStatus['state'], cause: ServerStatus['cause'], since: string): ServerStatus => ({
    ...ONLINE,
    state,
    cause,
    since,
});

const ROLLED_BACK: ArtifactNotice = {
    kind: 'rolledBack',
    build: 38435,
    other: 35245,
    reason: 'crashed',
    at: '2026-12-07T09:00:00Z',
};

describe('serverEvent', () => {
    it('should name a crash, a hang, a crash loop and a server that stops answering, once each', () => {
        const crash = moved('crashed', { kind: 'exited', description: '0xC0000005' }, '2026-12-07T09:00:00Z');
        const hung = moved('hung', { kind: 'hang', cause: 'noHeartbeat' }, '2026-12-07T09:01:00Z');
        const loop = moved('crashLoop', { kind: 'crashLoop', failures: 5 }, '2026-12-07T09:02:00Z');
        const late = moved('degraded', { kind: 'unhealthy', problems: ['httpLate'] }, '2026-12-07T09:03:00Z');

        expect(serverEvent(ONLINE, crash)).toMatchObject({ kind: 'crash', server: 'Lab RP' });
        expect(serverEvent(ONLINE, hung)?.kind).toBe('hang');
        expect(serverEvent(crash, loop)).toMatchObject({ kind: 'restartFailed', failures: 5 });
        expect(serverEvent(ONLINE, late)?.kind).toBe('unreachable');
        expect(serverEvent(crash, { ...crash, players: { online: 0, max: 32 } })).toBeNull();
    });

    it('should name a start that never ran, and say nothing of a stop someone asked for', () => {
        const starting = moved('starting', { kind: 'restart', by: 'ada' }, '2026-12-07T09:00:00Z');
        const port = moved(
            'stopped',
            { kind: 'bindError', address: '0.0.0.0:30120' },
            '2026-12-07T09:00:05Z',
        );
        const asked = moved('stopped', { kind: 'requested', by: 'ada' }, '2026-12-07T09:00:05Z');

        expect(serverEvent(starting, port)?.kind).toBe('restartFailed');
        expect(serverEvent(ONLINE, asked)).toBeNull();
        expect(serverEvent(ONLINE, starting)).toBeNull();
    });

    it('should say nothing of the first status seen, and tag an event the same in every tab', () => {
        const crash = moved('crashed', { kind: 'exited', description: '0x1' }, '2026-12-07T09:00:00Z');

        expect(serverEvent(null, crash)).toBeNull();
        expect(serverEvent(ONLINE, crash)?.tag).toBe(serverEvent({ ...ONLINE, generation: 4 }, crash)?.tag);
        expect(serverEvent(ONLINE, crash)?.tag).not.toBe(
            serverEvent(ONLINE, { ...crash, since: '2026-12-07T10:00:00Z' })?.tag,
        );
    });
});

describe('buildEvent', () => {
    it('should name a build that failed its trial once, and nothing the first notice seen says', () => {
        expect(buildEvent(null, ROLLED_BACK)).toMatchObject({
            kind: 'probationFailed',
            build: 38435,
            other: 35245,
        });
        expect(buildEvent(ROLLED_BACK, ROLLED_BACK)).toBeNull();
        expect(buildEvent(undefined, ROLLED_BACK)).toBeNull();
        expect(buildEvent(null, { ...ROLLED_BACK, kind: 'pendingDropped' })).toBeNull();
        expect(
            buildEvent(ROLLED_BACK, { ...ROLLED_BACK, kind: 'probationFailed', other: null }),
        ).toMatchObject({ kind: 'probationFailed', other: null });
    });
});
