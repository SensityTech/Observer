import { keepPreviousData, useQuery } from '@tanstack/react-query';

import { sessionsQuery, framesQuery, isFeatureDisabled } from '../api/statistics';
import { summaryQuery } from '../api/drops';
import type { DropsSummary } from '../api/generated/DropsSummary';
import { Permission } from '../api/generated/Permission';
import { moderationCountsQuery } from '../api/moderation';
import { communityQuery } from '../api/players';
import { allows, useMe } from '../auth/me';
import { VerdictChip, formatShare, trendWindows } from '../drops/words';
import { formatClock, formatDay, formatNumber, formatPlayTime, zoneDate } from '../i18n/format';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useNow } from '../lib/useNow';
import { useLiveMetrics } from '../metrics/live';
import { useSchedule } from '../schedule/context';
import { useServerStatus } from '../server/context';
import { meanOf, onlineShare, runCounts, usePeriodEvents, usePeriodSeries, valuesOf } from './data';
import { Figure, FigureRow } from './Figure';
import type { Period } from './period';
import { split, TILE_CHIP } from './Tiles';

/** The longest a session's survival is followed, in minutes: a median past it reads `4h+`. */
const FOLLOWED_MINUTES = 240;

/** Who played over the period: online now and the peak, players and newcomers, sessions, ping. */
export function PlayerFigures({ period }: { period: Period }) {
    const { t } = useI18n();
    const me = useMe();
    return (
        <FigureRow id="overview-players" title={t.overview.sections.players}>
            <OnlineFigure period={period} />
            {allows(me, Permission.PlayersView) && <PlayersFigure period={period} />}
            {allows(me, Permission.DropsView) && <SessionsFigure period={period} />}
            <PingFigure period={period} />
        </FigureRow>
    );
}

/** How the server held up over the period: unexpected drops, kicks and bans, its runs, its tick. */
export function StabilityFigures({ period }: { period: Period }) {
    const { t } = useI18n();
    const me = useMe();
    const drops = allows(me, Permission.DropsView);
    return (
        <FigureRow id="overview-stability" title={t.overview.sections.stability}>
            {drops && <DropsFigure period={period} />}
            <KicksFigure period={period} drops={drops} />
            <ServerFigure period={period} />
            <TickFigure period={period} />
        </FigureRow>
    );
}

function OnlineFigure({ period }: { period: Period }) {
    const { t, locale, format } = useI18n();
    const me = useMe();
    const now = useNow(60_000);
    const words = t.overview.figures;
    const { latest } = useLiveMetrics();
    const { status } = useServerStatus();
    const zone = useSchedule().zone ?? 'UTC';
    const series = usePeriodSeries(period);
    const players = latest?.values.players ?? status?.players?.online ?? null;
    const slots = latest?.values.slots ?? status?.players?.max ?? null;

    let top: { players: number; at: number } | null = null;
    if (series.data !== undefined) {
        const { from, step } = series.data;
        const data = series.data.series.find((each) => each.series === 'players');
        for (const [index, value] of (data?.values ?? []).entries()) {
            const count = data?.max?.[index] ?? value;
            if (count !== null && (top === null || count > top.players)) {
                top = { players: count, at: (from + index * step) * 1000 };
            }
        }
    }
    const newest = latest?.values.players ?? null;
    if (latest !== null && newest !== null && (top === null || newest > top.players)) {
        top = { players: newest, at: latest.ts * 1000 };
    }
    let line: string = words.unknown;
    if (top !== null && top.players > 0) {
        const clock = formatClock(locale, top.at, zone);
        const when =
            zoneDate(top.at, zone) === zoneDate(now, zone)
                ? words.peakAt(clock)
                : words.peakOn(formatDay(locale, top.at, zone), clock);
        line = words.peak(format.number(Math.round(top.players)), when);
    } else if (series.data !== undefined) {
        line = words.noPeak(t.overview.period.over[period]);
    }
    return (
        <Figure
            label={words.online}
            to={allows(me, Permission.PlayersView) ? '/players' : '/statistics'}
            value={players === null ? words.unknown : format.number(players)}
            unit={slots === null ? undefined : words.of(format.number(slots))}
            lines={[line]}
        />
    );
}

function PlayersFigure({ period }: { period: Period }) {
    const { t, format } = useI18n();
    const words = t.overview.figures;
    const community = useQuery(communityQuery);
    const data = community.data;
    let value: string = words.unknown;
    let line: string = community.isError ? words.failed : words.unknown;
    if (data !== undefined) {
        if (period === '24h') {
            const today = data.days.find((day) => day.day === data.today) ?? null;
            const yesterday = data.days.at(-2) ?? null;
            value = format.number(today?.players ?? 0);
            line = words.newToday(today?.newPlayers ?? 0, yesterday?.players ?? 0);
        } else {
            value = format.number(data.week.players);
            line = words.newWeek(data.week.newPlayers, data.previousWeek.players);
        }
    }
    return (
        <Figure
            label={period === '24h' ? words.playersToday : words.playersWeek}
            to="/players"
            value={value}
            lines={[line]}
        />
    );
}

/** The drops' summary of the period, for who may read it, and what to write where it is missing. */
const useSummary = (period: Period, enabled = true) => {
    const { t } = useI18n();
    const summary = useQuery({ ...summaryQuery(period), enabled, placeholderData: keepPreviousData });
    const missing = isFeatureDisabled(summary.error)
        ? t.overview.figures.dropsOff
        : summary.isError
          ? t.overview.figures.failed
          : t.overview.figures.unknown;
    return { summary: summary.data ?? null, missing };
};

function SessionsFigure({ period }: { period: Period }) {
    const { t, locale, format } = useI18n();
    const words = t.overview.figures;
    const { summary, missing } = useSummary(period);
    const survival = useQuery({ ...sessionsQuery(period), placeholderData: keepPreviousData });
    const now = survival.data?.now ?? null;
    let value: string = words.unknown;
    // Without a median, half the sessions lasted past what is followed, unless most are still open.
    if (now !== null && now.median !== null) {
        value = format.duration(now.median * 60);
    } else if (now !== null && now.sessions > 0 && now.ended * 2 >= now.sessions) {
        value = words.sessionLonger(format.duration(FOLLOWED_MINUTES * 60));
    }
    let line = missing;
    if (summary !== null) {
        line =
            summary.sessions === 0
                ? words.noSession
                : words.sessions(summary.sessions, formatPlayTime(locale, summary.playedMs));
    }
    return (
        <Figure
            label={words.session}
            to="/statistics"
            search={{ tab: 'insights', insights: period === '7d' ? undefined : period }}
            value={value}
            lines={[line]}
        />
    );
}

function PingFigure({ period }: { period: Period }) {
    const { t, format } = useI18n();
    const words = t.overview.figures;
    const series = usePeriodSeries(period);
    const average = series.data === undefined ? null : meanOf(valuesOf(series.data, 'pingAvg'));
    const slowest = series.data === undefined ? null : meanOf(valuesOf(series.data, 'pingP95'));
    let line: string = series.isError ? words.failed : words.unknown;
    if (series.data !== undefined) {
        line = slowest === null ? words.noPing : words.slowest(format.number(Math.round(slowest)));
    }
    return (
        <Figure
            label={words.ping}
            to="/statistics"
            value={average === null ? words.unknown : format.number(Math.round(average))}
            unit={average === null ? undefined : words.ms}
            lines={[line]}
        />
    );
}

/** The share of unexpected drops that were crashes, `null` without any unexpected drop. */
export const crashShare = (summary: DropsSummary) => {
    const unexpected = summary.categories.filter((each) => !each.expected);
    const all = unexpected.reduce((sum, each) => sum + each.drops, 0);
    const crashes = unexpected.find((each) => each.category === 'crash')?.drops ?? 0;
    return all === 0 ? null : crashes / all;
};

function DropsFigure({ period }: { period: Period }) {
    const { t, locale } = useI18n();
    const words = t.overview.figures;
    const { summary, missing } = useSummary(period);
    const tile = summary?.tiles.find((each) => each.kind === 'unexpected') ?? null;
    const share = summary === null ? null : crashShare(summary);
    return (
        <Figure
            label={words.drops}
            to="/statistics/stability"
            search={period === '24h' ? { range: '24h' } : undefined}
            value={tile?.oneIn == null ? words.unknown : formatShare(locale, 1 / tile.oneIn)}
            unit={tile?.oneIn == null ? undefined : words.ofSessions}
            chip={
                summary !== null && tile !== null ? (
                    <VerdictChip
                        trend={tile.trend}
                        windows={trendWindows(t, locale, summary)}
                        className={cn(TILE_CHIP, 'ml-0')}
                    />
                ) : undefined
            }
            lines={[
                summary === null
                    ? missing
                    : share === null
                      ? words.noDrop
                      : words.crashShare(formatShare(locale, share)),
            ]}
        />
    );
}

function KicksFigure({ period, drops }: { period: Period; drops: boolean }) {
    const { t, format } = useI18n();
    const me = useMe();
    const words = t.overview.figures;
    const counts = useQuery({ ...moderationCountsQuery(period), placeholderData: keepPreviousData });
    const { summary, missing } = useSummary(period, drops);
    const staff = counts.data ?? null;
    if (!drops) {
        return (
            <Figure
                label={words.kicks}
                to={allows(me, Permission.BansView) ? '/bans' : '/statistics'}
                value={staff === null ? words.unknown : format.number(staff.kicks)}
                unit={staff === null ? undefined : words.staffKicks}
                lines={[
                    staff === null
                        ? counts.isError
                            ? words.failed
                            : words.unknown
                        : words.bansOnly(staff.bans),
                ]}
            />
        );
    }
    const kicks = summary?.categories.find((each) => each.category === 'kick')?.drops ?? null;
    return (
        <Figure
            label={words.kicks}
            to="/statistics/stability"
            search={period === '24h' ? { range: '24h' } : undefined}
            value={kicks === null ? words.unknown : format.number(kicks)}
            unit={kicks === null ? undefined : words.kicksUnit(kicks)}
            lines={[
                summary === null && kicks === null
                    ? missing
                    : staff === null
                      ? counts.isError
                          ? words.failed
                          : words.unknown
                      : words.byStaff(staff.kicks, staff.bans),
            ]}
        />
    );
}

function ServerFigure({ period }: { period: Period }) {
    const { t, locale } = useI18n();
    const words = t.overview.figures;
    const series = usePeriodSeries(period);
    const events = usePeriodEvents(period);
    const share = series.data === undefined ? null : onlineShare(series.data);
    const runs = events.data === undefined ? null : runCounts(events.data.events);
    let line: string = series.isError || events.isError ? words.failed : words.unknown;
    if (series.data !== undefined && share === null) {
        line = words.notWatched;
    } else if (runs !== null) {
        line = words.runs(runs.crashes, runs.hangs, runs.restarts);
    }
    return (
        <Figure
            label={words.server}
            to="/statistics"
            value={
                share === null
                    ? words.unknown
                    : formatNumber(locale, share, { style: 'percent', maximumFractionDigits: 1 })
            }
            unit={share === null ? undefined : words.onlineUnit}
            lines={[line]}
        />
    );
}

function TickFigure({ period }: { period: Period }) {
    const { t, locale, format } = useI18n();
    const words = t.overview.figures;
    const frames = useQuery({ ...framesQuery(period), placeholderData: keepPreviousData });
    const now = frames.data?.now ?? null;
    const [value, unit] = now?.p95 == null ? [words.unknown, undefined] : split(format.milliseconds(now.p95));
    const lines: string[] = [];
    if (now?.p95 == null) {
        lines.push(frames.isError ? words.failed : frames.data === undefined ? words.unknown : words.noTick);
    } else {
        lines.push(words.faster);
        if (now.overBudget !== null && frames.data !== undefined) {
            lines.push(
                words.overBudget(formatShare(locale, now.overBudget), format.number(frames.data.budget)),
            );
        }
    }
    return (
        <Figure
            label={words.tick}
            to="/statistics"
            search={{ tab: 'measures' }}
            value={value}
            unit={unit === '' ? undefined : unit}
            lines={lines}
        />
    );
}
