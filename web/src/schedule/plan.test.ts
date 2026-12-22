import { describe, expect, it } from 'vitest';

import type { Occurrence } from '../api/generated/Occurrence';
import type { ScheduleStatus } from '../api/generated/ScheduleStatus';
import { replaceable, replacing, standingOf } from './plan';

const FOUR = '2026-10-29T03:00:00Z';
const SIXTEEN = '2026-10-29T15:00:00Z';
const SOON = '2026-10-28T22:05:00Z';

const occurrence = (at: string, skipped: Occurrence['skipped'] = null): Occurrence => ({
    at,
    time: null,
    skipped,
    delayed: null,
});
const byHand: Occurrence['skipped'] = { kind: 'manual', by: 'grace' };

const schedule = (change: Partial<ScheduleStatus> = {}): ScheduleStatus => ({
    settings: {
        enabled: true,
        mode: 'fixedTimes',
        times: ['04:00', '16:00'],
        intervalMinutes: 360,
        timeZone: 'Europe/Paris',
        warnings: [5, 1],
        skipAfterStart: 120,
        skipWhenEmpty: false,
        memoryLimitMb: 0,
    },
    version: 4,
    zone: 'Europe/Paris',
    next: { at: FOUR, source: 'schedule', by: null, delayedFrom: null },
    upcoming: [occurrence(FOUR), occurrence(SIXTEEN)],
    oneOff: null,
    ...change,
});

const single = (replaces: string | null, at = SOON): Pick<ScheduleStatus, 'next' | 'oneOff'> => ({
    next: { at, source: 'oneOff', by: 'kenji', delayedFrom: null },
    oneOff: { at, by: 'kenji', memory: null, replaces, message: null },
});

const interval = (change: Partial<ScheduleStatus> = {}) => {
    const fixed = schedule(change);
    return { ...fixed, settings: { ...fixed.settings, mode: 'interval' as const } };
};

describe('replaceable', () => {
    it('should be the next restart of the schedule', () => {
        expect(replaceable(schedule())?.at).toBe(FOUR);
    });

    it('should be nothing when the next one will not happen, or there is none', () => {
        const recent = { kind: 'recentStart' as const, startedAt: '2026-10-29T01:30:00Z' };
        expect(replaceable(schedule({ upcoming: [] }))).toBeNull();
        expect(
            replaceable(schedule({ upcoming: [occurrence(FOUR, byHand), occurrence(SIXTEEN)] })),
        ).toBeNull();
        expect(
            replaceable(schedule({ upcoming: [occurrence(FOUR, recent), occurrence(SIXTEEN)] })),
        ).toBeNull();
    });

    it('should be nothing while a later one is skipped by hand, one being skipped at a time', () => {
        expect(
            replaceable(schedule({ upcoming: [occurrence(FOUR), occurrence(SIXTEEN, byHand)] })),
        ).toBeNull();
    });

    it('should still be the one the single restart planned now replaces', () => {
        const upcoming = [occurrence(FOUR, byHand), occurrence(SIXTEEN)];
        expect(replaceable(schedule({ ...single(FOUR), upcoming }))?.at).toBe(FOUR);
    });
});

describe('replacing', () => {
    it('should say what becomes of the next restart, which would be skipped soon after a start', () => {
        const replaced = schedule({
            ...single(FOUR),
            upcoming: [occurrence(FOUR, byHand), occurrence(SIXTEEN)],
        });
        expect(replacing(schedule(), true, true)).toEqual({ replaceNext: true });
        expect(replacing(schedule(), false, true)).toEqual({ replaceNext: false });
        expect(replacing(replaced, true, true)).toEqual({ replaceNext: true });
        expect(replacing(replaced, false, true)).toEqual({ replaceNext: false });
    });

    it('should ask nothing of the schedule for an account that cannot change it', () => {
        expect(replacing(schedule(), true, false)).toEqual({});
        expect(replacing(interval(), true, false)).toEqual({});
    });

    it('should always take the place of the next restart of an interval', () => {
        expect(replacing(interval(), false, true)).toEqual({ replaceNext: true });
    });
});

describe('standingOf', () => {
    it('should name the restart replaced, though another is ahead', () => {
        const replaced = schedule({
            ...single(FOUR),
            upcoming: [occurrence(FOUR, byHand), occurrence(SIXTEEN)],
        });
        expect(standingOf(replaced)).toMatchObject({ standing: 'instead', other: { at: FOUR } });
    });

    it('should tell a restart that still happens from one that comes first', () => {
        const late = single(null, '2026-10-29T05:00:00Z');
        expect(standingOf(schedule(single(null)))).toMatchObject({ standing: 'before', other: { at: FOUR } });
        expect(standingOf(schedule({ oneOff: late.oneOff }))).toMatchObject({
            standing: 'after',
            other: { at: FOUR },
        });
        expect(standingOf(interval(single(null)))).toMatchObject({ standing: 'startsOver' });
    });

    it('should have nothing to say without a single restart, or without a schedule', () => {
        expect(standingOf(schedule())).toBeNull();
        expect(standingOf(schedule({ ...single(null), upcoming: [] }))).toBeNull();
    });
});
