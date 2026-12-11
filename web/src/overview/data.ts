import { keepPreviousData, useQuery } from '@tanstack/react-query';

import type { MetricsSeries } from '../api/generated/MetricsSeries';
import type { Series } from '../api/generated/Series';
import type { TimelineEvent } from '../api/generated/TimelineEvent';
import { seriesQuery } from '../api/metrics';
import { eventsQuery } from '../api/statistics';
import { useNow } from '../lib/useNow';
import { PERIOD_SERIES, periodSeconds, type Period } from './period';

/** The period's series, which the figures and the availability share in one request. */
export const usePeriodSeries = (period: Period) =>
    useQuery({ ...seriesQuery(period, PERIOD_SERIES), placeholderData: keepPreviousData });

/**
 * The period as Unix seconds, ending with the minute under way: a window that moved at every render
 * would be read again each time, one that ended at the minute would leave out its last seconds.
 */
export const usePeriodWindow = (period: Period) => {
    const now = useNow(60_000);
    const to = (Math.floor(now / 60_000) + 1) * 60;
    return { from: to - periodSeconds(period), to };
};

/** What happened to the server's runs over the period: starts, restarts, stops and crashes. */
export const usePeriodEvents = (period: Period) => {
    const { from, to } = usePeriodWindow(period);
    return useQuery({ ...eventsQuery(from, to, true), placeholderData: keepPreviousData });
};

export const valuesOf = (page: MetricsSeries, series: Series) =>
    page.series.find((each) => each.series === series)?.values ?? [];

/** The average of the values measured, `null` when none was. */
export const meanOf = (values: readonly (number | null)[]) => {
    const measured = values.filter((value): value is number => value !== null);
    return measured.length === 0 ? null : measured.reduce((sum, value) => sum + value, 0) / measured.length;
};

/** The share of the samples taken while the server was online, `null` when Observer took none. */
export const onlineShare = (page: MetricsSeries) => {
    const observed = page.observed.reduce((sum, count) => sum + count, 0);
    const online = page.online.reduce((sum, count) => sum + count, 0);
    return observed === 0 ? null : online / observed;
};

export type RunCounts = { restarts: number; crashes: number; hangs: number; stops: number };

/** The restarts, crashes, hangs and stops among the period's events. */
export const runCounts = (events: readonly TimelineEvent[]): RunCounts => {
    const counts: RunCounts = { restarts: 0, crashes: 0, hangs: 0, stops: 0 };
    for (const { detail } of events) {
        if (detail.kind === 'restart') {
            counts.restarts += 1;
        } else if (detail.kind === 'stop') {
            counts.stops += 1;
        } else if (detail.kind === 'crash') {
            if (detail.hang) {
                counts.hangs += 1;
            } else {
                counts.crashes += 1;
            }
        }
    }
    return counts;
};
