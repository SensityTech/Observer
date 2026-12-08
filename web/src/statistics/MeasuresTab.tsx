import { Suspense } from 'react';

import { ChartFailed, ChartPlaceholder } from '../charts/ChartFallback';
import { ErrorBoundary } from '../components/ErrorBoundary';
import { useI18n } from '../i18n/I18nProvider';
import { lazyCode } from '../lib/lazyCode';
import { ThreadsCard } from '../overview/ThreadsCard';
import { Tiles } from '../overview/Tiles';
import { TreeCard } from '../overview/TreeCard';
import '../i18n/en/statistics';

const TickChart = lazyCode(() => import('../charts/TickChart'));

/** Every measure of FXServer, the host and Observer as the latest samples have them. */
export function MeasuresTab() {
    const { t } = useI18n();
    return (
        <div className="flex flex-col gap-3">
            <p className="text-small text-ink-3">{t.statistics.measures.about}</p>
            <Tiles />
            <div className="grid grid-cols-1 gap-3 2xl:grid-cols-3">
                <div className="flex min-w-0 flex-col 2xl:col-span-2">
                    <ErrorBoundary
                        fallback={
                            <ChartFailed title={t.charts.tick.title} text={t.charts.tick.unavailable} />
                        }
                    >
                        <Suspense
                            fallback={<ChartPlaceholder label={t.charts.tick.loading} height="h-[240px]" />}
                        >
                            <TickChart />
                        </Suspense>
                    </ErrorBoundary>
                </div>
                <div className="flex min-w-0 flex-col gap-3">
                    <ThreadsCard />
                    <TreeCard />
                </div>
            </div>
        </div>
    );
}
