import { describe, expect, it } from 'vitest';

import { filterOf, followsLive, parseLogsSearch } from './search';

const NOW = Date.parse('2026-12-06T20:00:00Z');

describe('the Logs address', () => {
    it('should keep a channel, a licence, a search and a period, and leave out what does not read', () => {
        expect(
            parseLogsSearch({
                channel: 'bank',
                player: 'LICENSE:ABC123',
                search: '  ada 500 ',
                period: 'week',
                since: '2026-12-01T00:00:00Z',
                colour: 'red',
            }),
        ).toEqual({ channel: 'bank', player: 'license:abc123', search: 'ada 500', period: 'week' });
        expect(parseLogsSearch({ channel: 'Bank', player: 'steam:1', period: 'day' })).toEqual({});
        expect(parseLogsSearch({ channel: 'observer.bans' })).toEqual({ channel: 'observer.bans' });
        expect(parseLogsSearch({ period: 'custom', since: '2026-12-01T10:00:00Z', until: 'never' })).toEqual({
            period: 'custom',
            since: '2026-12-01T10:00:00.000Z',
        });
    });

    it('should count a period back from now, and take dates as they are', () => {
        expect(filterOf({}, NOW)).toEqual({ from: '2026-12-05T20:00:00.000Z' });
        expect(filterOf({ period: 'hour', channel: 'bank' }, NOW)).toEqual({
            channels: 'bank',
            from: '2026-12-06T19:00:00.000Z',
        });
        expect(
            filterOf(
                { period: 'custom', since: '2026-12-01T00:00:00.000Z', until: '2026-12-02T00:00:00.000Z' },
                NOW,
            ),
        ).toEqual({ from: '2026-12-01T00:00:00.000Z', to: '2026-12-02T00:00:00.000Z' });
    });

    it('should follow new lines but under a search or a period that has ended', () => {
        expect(followsLive({ channel: 'bank', player: 'license:ab' })).toBe(true);
        expect(followsLive({ search: 'ada' })).toBe(false);
        expect(followsLive({ period: 'custom', since: '2026-12-01T00:00:00.000Z' })).toBe(true);
        expect(followsLive({ period: 'custom', until: '2026-12-02T00:00:00.000Z' })).toBe(false);
    });
});
