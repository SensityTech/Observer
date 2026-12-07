import type { LogFilter } from '../api/logs';
import { defined, oneOf, text } from '../lib/search';

// The page keeps its channel, player, search and period in the address, so that a profile or the
// audit log can link to a narrowed view: `/logs?player=license:…`.

export const PERIODS = ['hour', 'day', 'week', 'custom'] as const;
export type Period = (typeof PERIODS)[number];

/** The period the page opens on. */
export const DEFAULT_PERIOD: Period = 'day';

const SPANS: Record<Exclude<Period, 'custom'>, number> = {
    hour: 3_600_000,
    day: 86_400_000,
    week: 7 * 86_400_000,
};

/** The least serious a line may be, past any: a success says no more than an information. */
export const LEVELS = ['warning', 'error'] as const;
export type LevelFilter = (typeof LEVELS)[number];

/** The longest search the API takes, in characters. */
export const MAX_SEARCH = 200;

export type LogsSearch = {
    /** One of Observer's channels or a resource's. */
    channel?: string;
    /** A licence. */
    player?: string;
    search?: string;
    level?: LevelFilter;
    period?: Exclude<Period, 'day'>;
    /** RFC 3339, with `custom` only. */
    since?: string;
    until?: string;
};

const CHANNEL = /^(observer\.[a-z]+|[a-z0-9][a-z0-9_-]{0,31})$/;
const LICENSE = /^license:[0-9a-z]{1,56}$/;

const instant = (value: unknown) => {
    const written = text(value);
    return written !== undefined && !Number.isNaN(Date.parse(written))
        ? new Date(written).toISOString()
        : undefined;
};

/** The address as the page reads it: what does not read is left out rather than refused. */
export const parseLogsSearch = (raw: Record<string, unknown>): LogsSearch => {
    const channel = text(raw.channel);
    const player = text(raw.player)?.toLowerCase();
    const search = text(raw.search);
    const period = oneOf(PERIODS, raw.period);
    const custom = period === 'custom';
    return defined({
        channel: channel !== undefined && CHANNEL.test(channel) ? channel : undefined,
        player: player !== undefined && LICENSE.test(player) ? player : undefined,
        search: search === undefined ? undefined : [...search].slice(0, MAX_SEARCH).join(''),
        level: oneOf(LEVELS, raw.level),
        period: period === DEFAULT_PERIOD ? undefined : period,
        since: custom ? instant(raw.since) : undefined,
        until: custom ? instant(raw.until) : undefined,
    });
};

export const periodOf = (search: LogsSearch): Period => search.period ?? DEFAULT_PERIOD;

/** What the API is asked for, the period counted back from `now`. */
export const filterOf = (search: LogsSearch, now: number): LogFilter => {
    const period = periodOf(search);
    return defined({
        channels: search.channel,
        player: search.player,
        search: search.search,
        level: search.level,
        from: period === 'custom' ? search.since : new Date(now - SPANS[period]).toISOString(),
        to: period === 'custom' ? search.until : undefined,
    });
};

/** Whether new lines can join the page as they come: a search is the database's to match. */
export const followsLive = (search: LogsSearch) =>
    search.search === undefined && (periodOf(search) !== 'custom' || search.until === undefined);
