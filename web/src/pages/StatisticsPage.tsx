import { useNavigate, useSearch } from '@tanstack/react-router';
import { useMemo } from 'react';

import { LiveMetricsProvider } from '../metrics/live';
import { InsightsTab } from '../statistics/InsightsTab';
import { MeasuresTab } from '../statistics/MeasuresTab';
import { parseStatisticsSearch, type StatisticsSearch } from '../statistics/search';
import { StatisticsHead } from '../statistics/StatisticsHead';
import { TimelineTab } from '../statistics/TimelineTab';

/**
 * Statistics: the timeline, every lane on one time axis with what happened along it, every measure
 * as it is now, and the insights drawn from weeks of it. The view, ranges, zoom and lanes live in the
 * address; the stability view is a page of its own under it, the players' view the Players page.
 */
export function StatisticsPage() {
    const navigate = useNavigate();
    const raw = useSearch({ strict: false });
    const search = useMemo(() => parseStatisticsSearch(raw as Record<string, unknown>), [raw]);
    const tab = search.tab ?? 'timeline';
    const go = (next: StatisticsSearch, replace = false) =>
        void navigate({ to: '/statistics', search: next, replace, resetScroll: false });

    return (
        <LiveMetricsProvider>
            <div className="flex flex-col gap-4">
                <StatisticsHead view={tab} search={search} />
                {tab === 'timeline' && <TimelineTab search={search} go={go} />}
                {tab === 'measures' && <MeasuresTab />}
                {tab === 'insights' && <InsightsTab search={search} go={go} />}
            </div>
        </LiveMetricsProvider>
    );
}
