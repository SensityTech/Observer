import type { DropsRange } from '../api/generated/DropsRange';
import type { Range } from '../api/generated/Range';
import type { Series } from '../api/generated/Series';

/** What the Overview's figures, cards and charts cover: the last day, or the last week. */
export type Period = Extract<DropsRange & Range, '24h' | '7d'>;

export const PERIODS: readonly Period[] = ['24h', '7d'];

export const DEFAULT_PERIOD: Period = '24h';

export type OverviewSearch = { period?: Period };

/** The address keeps the period only when it is not the default. */
export const parseOverviewSearch = (raw: Record<string, unknown>): OverviewSearch =>
    raw.period === '7d' ? { period: '7d' } : {};

export const periodSeconds = (period: Period) => (period === '24h' ? 86_400 : 7 * 86_400);

/** The series the figures and the availability read over the period, in one request. */
export const PERIOD_SERIES = [
    'players',
    'pingAvg',
    'pingP95',
    'degraded',
    'mainThreadStalled',
    'heartbeatLate',
    'watchdogBark',
    'httpLate',
] as const satisfies readonly Series[];
