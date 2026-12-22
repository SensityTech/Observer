import { describe, expect, it } from 'vitest';

import type { ArtifactNotice } from '../api/generated/ArtifactNotice';
import type { ServerStatus } from '../api/generated/ServerStatus';
import { FAILED, RUN, runsPage, STORED } from '../backups/fixtures';
import { en } from '../i18n/english';
import { diskSample, GB } from '../metrics/fixtures';
import { backupEvent, buildEvent, diskEvent, serverEvent, stateCopyEvent } from './events';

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

describe('backupEvent', () => {
    const now = Date.parse('2026-11-02T15:00:00Z');

    it('should name a backup that failed or stopped short, once, and nothing the first read says', () => {
        const before = runsPage([STORED]);

        expect(backupEvent(before, runsPage([RUN, STORED]), now)).toMatchObject({
            kind: 'backupPartial',
            tag: 'observer:backupPartial:41',
            copies: { stored: 2, total: 3 },
            problem: 'authentication',
        });
        expect(backupEvent(before, runsPage([FAILED, STORED]), now)).toMatchObject({
            kind: 'backupFailed',
            problem: 'dumpFailed',
        });
        expect(backupEvent(null, runsPage([FAILED]), now)).toBeNull();
        expect(backupEvent(runsPage([FAILED]), runsPage([FAILED, STORED]), now)).toBeNull();
        expect(backupEvent(runsPage([FAILED]), runsPage([{ ...STORED, id: 43 }, FAILED]), now)).toBeNull();
    });

    it('should say how many destinations hold the new copy, in the singular too', () => {
        const partial = backupEvent(runsPage([STORED]), runsPage([RUN, STORED]), now)!;
        const said = (stored: number, total: number) =>
            en.notify.bodies.backupPartial({ ...partial, copies: { stored, total } });

        expect(said(2, 3)).toBe('2 of 3 destinations hold the new copy.');
        expect(said(1, 2)).toBe('1 of 2 destinations holds the new copy.');
    });

    it('should name one that was under way when last read', () => {
        const running = { ...FAILED, finishedAt: null, outcome: null, error: null };

        expect(backupEvent(runsPage([STORED]), runsPage([running, STORED]), now)).toBeNull();
        expect(backupEvent(runsPage([running, STORED]), runsPage([FAILED, STORED]), now)?.kind).toBe(
            'backupFailed',
        );
    });
});

describe('stateCopyEvent', () => {
    it("should name Observer's own copy as it becomes late, not while it stays so", () => {
        const late = runsPage([], { late: true });

        expect(stateCopyEvent(runsPage([]), late)).toMatchObject({
            kind: 'stateCopyLate',
            tag: 'observer:stateCopyLate:2026-11-02T04:00:00Z',
        });
        expect(stateCopyEvent(late, late)).toBeNull();
        expect(stateCopyEvent(null, late)).toBeNull();
    });
});

describe('diskEvent', () => {
    it('should name the disk as it fills up, again only once room came back', () => {
        const free = [30, null, 9, 11, 9, 13, 8];
        let full: boolean | null = null;
        const told = free.map((left, index) => {
            const weighed = diskEvent(full, diskSample(index, left));
            full = weighed.full;
            return weighed.event?.free ?? null;
        });

        expect(told).toEqual([null, null, 9 * GB, null, null, null, 8 * GB]);
        expect(diskEvent(null, diskSample(1, 9))).toEqual({ event: null, full: true });
    });
});
