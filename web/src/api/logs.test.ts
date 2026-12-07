import { describe, expect, it } from 'vitest';

import type { LogLine } from './generated/LogLine';
import { logSearch, matchesLog, withLive } from './logs';

const line = (id: number, changes: Partial<LogLine> = {}): LogLine => ({
    id,
    at: '2026-12-06T20:00:00Z',
    channel: 'bank',
    event: null,
    text: 'Deposit',
    fields: [],
    player: { license: 'license:ab', name: 'Ada', serverId: 1, profile: null, label: null },
    level: 'info',
    target: null,
    actor: null,
    resource: 'sensity',
    private: false,
    ...changes,
});

describe('the log lines API', () => {
    it('should ask for the filter without its empty fields', () => {
        expect(logSearch({})).toBe('');
        expect(logSearch({ channels: 'bank', search: '', before: 40, limit: 100 })).toBe(
            '?channels=bank&before=40&limit=100',
        );
    });

    it('should let a live line join the page when the API would list it there', () => {
        expect(matchesLog(line(1), {})).toBe(true);
        expect(matchesLog(line(1), { channels: 'garage,bank', player: 'license:ab' })).toBe(true);
        expect(matchesLog(line(1), { channels: 'garage' })).toBe(false);
        expect(matchesLog(line(1), { player: 'license:cd' })).toBe(false);
        expect(matchesLog(line(1), { from: '2026-12-06T20:00:01Z' })).toBe(false);
        expect(matchesLog(line(1), { to: '2026-12-06T20:00:00Z' })).toBe(false);
        expect(matchesLog(line(1), { search: 'deposit' })).toBe(false);
    });

    it('should match a player as the target too, and a level at least as serious', () => {
        const kill = line(1, {
            level: 'warning',
            target: { license: 'license:cd', name: 'Bob', serverId: 2, profile: null, label: 'Victim' },
        });
        expect(matchesLog(kill, { player: 'license:cd' })).toBe(true);
        expect(matchesLog(kill, { level: 'warning' })).toBe(true);
        expect(matchesLog(kill, { level: 'error' })).toBe(false);
        expect(matchesLog(line(2, { level: 'success' }), { level: 'warning' })).toBe(false);
    });

    it('should put the live lines above the pages without repeating what they hold', () => {
        const pages = [line(5), line(4)];

        expect(withLive([line(7), line(6), line(5)], pages).map((each) => each.id)).toEqual([7, 6, 5, 4]);
    });
});
