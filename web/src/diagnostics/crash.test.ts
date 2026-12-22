import { describe, expect, it } from 'vitest';

import type { Alert } from '../api/generated/Alert';
import type { RunMarker } from '../api/generated/RunMarker';
import type { ServerStatus } from '../api/generated/ServerStatus';
import { crashAt, crashNow, crashOf } from './crash';
import { CRASH_ALERT, HANG_ALERT, SHELL_ALERT } from './fixtures';

const at = (time: string) => `2026-10-29T${time}Z`;
const crash = (id: number, time: string): Alert => ({
    ...CRASH_ALERT,
    key: `crash:${id}`,
    at: at(time),
    lastAt: at(time),
});
const status = (overrides: Partial<ServerStatus>): ServerStatus => ({
    state: 'crashed',
    cause: { kind: 'exited', description: 'exit code 1' },
    since: at('14:02:07.350'),
    startedAt: null,
    generation: 4,
    problems: [],
    build: null,
    players: null,
    restartAt: null,
    launch: 'ready',
    name: null,
    port: null,
    start: null,
    stopHolders: [],
    stop: null,
    ...overrides,
});
const marker = (kind: RunMarker['kind'], time: string): RunMarker => ({
    at: Math.floor(Date.parse(at(time)) / 1000),
    kind,
    backOnlineAt: null,
});

describe('crashOf', () => {
    it('should read the number of the record from the alerts of a crash and of a hang alone', () => {
        expect(crashOf(crash(12, '14:00:00'))).toBe(12);
        expect(crashOf(HANG_ALERT)).toBe(3);
        expect(crashOf(SHELL_ALERT)).toBeNull();
        expect(crashOf({ ...SHELL_ALERT, key: 'listing:4', kind: 'notListed' })).toBeNull();
    });
});

describe('crashNow', () => {
    it('should find the crash the server is down for, not an older one', () => {
        const last = crash(9, '14:02:07.400');
        const older = crash(8, '13:58:00');

        expect(crashNow([SHELL_ALERT, last, older], status({}))).toBe(last);
        expect(crashNow([last, older], status({ state: 'crashLoop' }))).toBe(last);
        // A port already in use has no record of its own.
        expect(crashNow([older], status({}))).toBeNull();
    });

    it('should find it still while the server starts again after it, and no longer once it runs', () => {
        const last = crash(9, '14:02:07');
        const again = { cause: { kind: 'recovery' }, since: at('14:03:08') } as const;

        expect(crashNow([last], status({ state: 'starting', ...again }))).toBe(last);
        expect(crashNow([last], status({ state: 'online', ...again }))).toBeNull();
        expect(
            crashNow(
                [last],
                status({ state: 'starting', ...again, cause: { kind: 'requested', by: 'ada' } }),
            ),
        ).toBeNull();
        expect(crashNow([crash(8, '13:50:00')], status({ state: 'starting', ...again }))).toBeNull();
        expect(crashNow([last], null)).toBeNull();
    });
});

describe('crashAt', () => {
    it('should give each crash of the day its own record, however close they came', () => {
        const markers = [
            marker('crash', '14:02:07'),
            marker('crash', '14:02:20'),
            marker('start', '10:00:00'),
        ];
        const alerts = [crash(10, '14:02:20.100'), crash(9, '14:02:07.900'), crash(4, '09:00:00')];

        expect(markers.map((each) => crashAt(alerts, markers, each))).toEqual([9, 10, null]);
        expect(crashAt([crash(4, '09:00:00')], markers, markers[0]!)).toBeNull();
    });
});
