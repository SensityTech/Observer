import { useQuery } from '@tanstack/react-query';
import { Link, useNavigate, useSearch } from '@tanstack/react-router';
import { ArrowRight } from 'lucide-react';
import { Suspense, useState, type ComponentProps } from 'react';

import type { ChartCategory } from '../api/generated/ChartCategory';
import { Permission } from '../api/generated/Permission';
import type { Range } from '../api/generated/Range';
import type { ServerState } from '../api/generated/ServerState';
import type { ServerStatus } from '../api/generated/ServerStatus';
import { summaryQuery } from '../api/drops';
import type { DropsChart as DropsChartCode } from '../drops/DropsChart';
import { chartRate } from '../drops/words';
import { launchQuery } from '../api/launch';
import { allows, useMe } from '../auth/me';
import { ChartFailed, ChartPlaceholder } from '../charts/ChartFallback';
import { ErrorBoundary } from '../components/ErrorBoundary';
import { Segmented } from '../components/Segmented';
import { useI18n } from '../i18n/I18nProvider';
import { useLinkState } from '../live/context';
import { cn } from '../lib/cn';
import { lazyCodeOf } from '../lib/lazyCode';
import { useNow } from '../lib/useNow';
import { LiveMetricsProvider } from '../metrics/live';
import { ComingUp, Recent } from '../overview/Agenda';
import { Attention, useAttention } from '../overview/Attention';
import { Availability } from '../overview/Availability';
import { PlayerFigures, StabilityFigures } from '../overview/KeyFigures';
import { DEFAULT_PERIOD, PERIODS, type OverviewSearch, type Period } from '../overview/period';
import { StartCard } from '../overview/StartCard';
import { ZoneNote } from '../players/words';
import { useSchedule } from '../schedule/context';
import { useServerStatus } from '../server/context';
import { HangAdvice } from '../server/HangAdvice';
import { STATE_INK, STATE_LED, causeText } from '../server/state';

// The chart library is the heaviest part of the panel: it loads after the page has painted.
const PlayersChart = lazyCodeOf<{ range?: Range }>()(() => import('../charts/PlayersChart'));
const TickChart = lazyCodeOf<{ range?: Range }>()(() => import('../charts/TickChart'));
const DropsChart = lazyCodeOf<ComponentProps<typeof DropsChartCode>>()(() =>
    import('../drops/DropsChart').then((module) => ({ default: module.DropsChart })),
);

/** States that are a problem in themselves, whatever caused them. */
const TROUBLED: ReadonlySet<ServerState> = new Set(['degraded', 'hung', 'crashed', 'crashLoop']);

/** The server's state needs a notice above the figures: a troubled state, or launch settings to fix. */
const needsNotice = (status: ServerStatus | null) =>
    status !== null && (TROUBLED.has(status.state) || status.launch !== 'ready');

/**
 * The server at a glance over the last day or week: its players, how it held up, what needs a look,
 * hour by hour whether it was online, then the players, drops and tick charts.
 */
export function OverviewPage() {
    const { t } = useI18n();
    const me = useMe();
    const { status } = useServerStatus();
    const zone = useSchedule().zone;
    const search: OverviewSearch = useSearch({ strict: false });
    const navigate = useNavigate();
    const period: Period = search.period ?? DEFAULT_PERIOD;
    const notice = needsNotice(status);

    return (
        <LiveMetricsProvider>
            <div className="page-head">
                <h1 className="page-title">
                    {t.overview.title} <Verdict period={period} />
                </h1>
                <div className="flex flex-wrap items-center gap-x-3.5 gap-y-2.5 max-md:w-full">
                    <Segmented
                        label={t.overview.period.label}
                        choices={PERIODS}
                        value={period}
                        words={t.overview.period.choices}
                        onChange={(choice) =>
                            void navigate({
                                to: '/',
                                search: choice === DEFAULT_PERIOD ? {} : { period: choice },
                                replace: true,
                            })
                        }
                        className="max-md:w-full max-md:[&>button]:flex-1"
                    />
                    {zone !== null && <ZoneNote zone={zone} />}
                </div>
            </div>
            {status !== null && notice && <StateNotice status={status} />}
            {status !== null && status.state === 'starting' && status.start !== null && (
                <StartCard status={status} start={status.start} />
            )}
            <PlayerFigures period={period} />
            <StabilityFigures period={period} />
            <Attention period={period} />
            <Availability period={period} />
            <ErrorBoundary
                fallback={<ChartFailed title={t.charts.players.title} text={t.charts.players.unavailable} />}
            >
                <Suspense fallback={<ChartPlaceholder label={t.charts.players.loading} height="h-[260px]" />}>
                    <PlayersChart range={period} />
                </Suspense>
            </ErrorBoundary>
            {allows(me, Permission.DropsView) && <DropRate period={period} />}
            <ErrorBoundary
                fallback={<ChartFailed title={t.charts.tick.title} text={t.charts.tick.unavailable} />}
            >
                <Suspense fallback={<ChartPlaceholder label={t.charts.tick.loading} height="h-[240px]" />}>
                    <TickChart range={period} />
                </Suspense>
            </ErrorBoundary>
            <div className="grid grid-cols-1 gap-3 lg:grid-cols-2">
                <ComingUp />
                <Recent causeShown={notice} />
            </div>
            <Link
                to="/statistics"
                search={{ tab: 'measures' }}
                className="inline-flex items-center gap-1.5 self-start text-ui font-medium text-ink-2 underline-offset-2 hover:text-ink hover:underline max-md:min-h-11"
            >
                {t.overview.measures}
                <ArrowRight size={14} strokeWidth={1.5} aria-hidden="true" />
            </Link>
        </LiveMetricsProvider>
    );
}

/** The Stability page's drop rate over the period, its category chosen here. */
function DropRate({ period }: { period: Period }) {
    const { t } = useI18n();
    const [category, setCategory] = useState<ChartCategory>('unexpected');
    const summary = useQuery(summaryQuery(period));
    const zone = useSchedule().zone ?? summary.data?.zone ?? 'UTC';
    return (
        <ErrorBoundary
            fallback={<ChartFailed title={t.drops.chart.title} text={t.overview.dropsChart.unavailable} />}
        >
            <Suspense
                fallback={<ChartPlaceholder label={t.overview.dropsChart.loading} height="h-[260px]" />}
            >
                <DropsChart
                    range={period}
                    category={category}
                    onCategory={setCategory}
                    rate={chartRate(summary.data, category)}
                    zone={zone}
                />
            </Suspense>
        </ErrorBoundary>
    );
}

/**
 * The page title's gloss: everything is fine, how many things need a look (what the attention card
 * lists, a troubled state, launch settings to fix), or the state the server is passing through.
 */
function Verdict({ period }: { period: Period }) {
    const { t } = useI18n();
    const words = t.overview.verdict;
    const { status } = useServerStatus();
    const attention = useAttention(period);

    let gloss: string = words.unknown;
    if (status !== null) {
        const things =
            attention.length + Number(TROUBLED.has(status.state)) + Number(status.launch !== 'ready');
        if (things > 0) {
            gloss = words.look(things);
        } else if (status.state === 'stopped' || status.state === 'starting' || status.state === 'stopping') {
            gloss = words[status.state];
        } else {
            gloss = words.fine;
        }
    }
    return <span className="gloss">· {gloss}</span>;
}

/**
 * A troubled state or launch settings to fix, above the figures: the state in a word and why, the
 * restart under way, and what to do about it.
 */
function StateNotice({ status }: { status: ServerStatus }) {
    const { t, format } = useI18n();
    const me = useMe();
    const now = useNow();
    const link = useLinkState();
    // Only the owner reads the launch settings, and can change the delay a hang names.
    const launchSettings = useQuery({ ...launchQuery, enabled: me.isOwner });
    const cause = causeText(t, status);

    const launch =
        status.launch === 'ready'
            ? null
            : status.launch === 'notConfigured'
              ? [
                    t.overview.notConfigured,
                    me.isOwner ? t.overview.notConfiguredOwner : t.overview.notConfiguredOther,
                ]
              : status.launch === 'noBuild'
                ? [t.overview.noBuild, t.overview.noBuildHint]
                : [t.overview.invalid, me.isOwner ? t.overview.invalidOwner : t.overview.invalidOther];

    return (
        <section className="card" aria-labelledby="overview-state">
            <div className="card-body flex flex-col gap-3 max-md:p-4">
                <h2 id="overview-state" className="eyebrow">
                    {t.overview.stateTitle}
                </h2>
                <output
                    className="flex flex-wrap items-center gap-x-2.5 gap-y-1 text-state"
                    aria-busy={link === 'connecting' || undefined}
                >
                    <span className={cn('led size-2.5', STATE_LED[status.state])} aria-hidden="true" />
                    <span className={cn('font-semibold', STATE_INK[status.state])}>
                        {t.server_state.states[status.state]}.
                    </span>
                    {cause !== null && <span className="text-ink-3">{cause}</span>}
                </output>
                {status.restartAt !== null && (
                    <p className="text-small text-ink-3">
                        {t.server_state.restartIn(
                            format.duration(Math.max(0, Date.parse(status.restartAt) - now) / 1000),
                        )}
                    </p>
                )}
                {me.isOwner && (
                    <HangAdvice status={status} settings={launchSettings.data?.settings ?? null} />
                )}
                {launch !== null && (
                    <div className="flex flex-col items-start gap-2 text-small text-ink-2">
                        <p>
                            {launch[0]} {launch[1]}
                        </p>
                        {status.launch === 'noBuild' && (
                            <Link
                                to="/artifacts"
                                className="inline-flex items-center gap-1.5 font-medium text-ink underline-offset-2 hover:underline"
                            >
                                {t.overview.openArtifacts}
                                <ArrowRight size={14} strokeWidth={1.5} aria-hidden="true" />
                            </Link>
                        )}
                        {me.isOwner && status.launch !== 'noBuild' && (
                            <Link
                                to={status.launch === 'notConfigured' ? '/server/setup' : '/server'}
                                className="inline-flex items-center gap-1.5 font-medium text-ink underline-offset-2 hover:underline"
                            >
                                {status.launch === 'notConfigured'
                                    ? t.overview.openSetup
                                    : t.overview.openServer}
                                <ArrowRight size={14} strokeWidth={1.5} aria-hidden="true" />
                            </Link>
                        )}
                    </div>
                )}
            </div>
        </section>
    );
}
