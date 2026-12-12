import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, render } from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';

import type { Community } from '../api/generated/Community';
import type { FrameDistribution } from '../api/generated/FrameDistribution';
import type { Me } from '../api/generated/Me';
import type { MetricsSeries } from '../api/generated/MetricsSeries';
import type { ModerationCounts } from '../api/generated/ModerationCounts';
import type { SessionSurvival } from '../api/generated/SessionSurvival';
import type { TimelineEvents } from '../api/generated/TimelineEvents';
import { MeContext } from '../auth/me';
import { SUMMARY_DAY } from '../drops/fixtures';
import { formatShare } from '../drops/words';
import { en } from '../i18n/english';
import { formatClock, formatPlayTime } from '../i18n/format';
import { I18nProvider } from '../i18n/I18nProvider';
import { LiveContext } from '../live/context';
import { Realtime } from '../live/realtime';
import { LiveMetricsProvider } from '../metrics/live';
import { crashShare, PlayerFigures, StabilityFigures } from './KeyFigures';
import { PERIOD_SERIES } from './period';

vi.mock('@tanstack/react-router', () => ({
    Link: ({ to, className, children }: { to: string; className?: string; children: ReactNode }) => (
        <a href={to} className={className}>
            {children}
        </a>
    ),
}));

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

const STEP = 120;
const BUCKETS = 720;
// The window ends now, and the peak four hours before it: a fixed noon keeps both on the same
// day, which the figure writes without its date.
vi.useFakeTimers({ toFake: ['Date'] });
vi.setSystemTime(new Date('2026-12-11T12:00:00Z'));
const FROM = Math.floor(Date.now() / 1000 / STEP) * STEP - (BUCKETS - 1) * STEP;
const PEAK = 600;

/** A day of 30 players, 58 at the peak's bucket, 48 ms of ping, offline 90 samples of 17,280. */
const DAY: MetricsSeries = {
    range: '24h',
    step: STEP,
    from: FROM,
    buckets: BUCKETS,
    last: null,
    series: PERIOD_SERIES.map((series) => ({
        series,
        values: Array.from({ length: BUCKETS }, () => {
            if (series === 'players') return 30;
            if (series === 'pingAvg') return 48;
            if (series === 'pingP95') return 112;
            return 0;
        }),
        max:
            series === 'players'
                ? Array.from({ length: BUCKETS }, (_, index) => (index === PEAK ? 58 : 31))
                : undefined,
    })),
    markers: [],
    observed: Array.from({ length: BUCKETS }, () => 24),
    online: Array.from({ length: BUCKETS }, (_, index) => (index < 90 ? 23 : 24)),
};

const COMMUNITY: Community = {
    zone: 'UTC',
    today: '2026-12-11',
    days: [
        { day: '2026-12-10', players: 231, newPlayers: 20, playMs: 0 },
        { day: '2026-12-11', players: 214, newPlayers: 18, playMs: 0 },
    ],
    week: { players: 1038, newPlayers: 126, playMs: 0 },
    previousWeek: { players: 977, newPlayers: 101, playMs: 0 },
};

const SURVIVAL: SessionSurvival = {
    range: '24h',
    now: {
        from: SUMMARY_DAY.from,
        to: SUMMARY_DAY.to,
        sessions: 612,
        ended: 600,
        points: [1, 0.9],
        median: 47,
        early: 0.12,
        earlyCrashes: null,
    },
    before: {
        from: SUMMARY_DAY.from,
        to: SUMMARY_DAY.to,
        sessions: 0,
        ended: 0,
        points: [],
        median: null,
        early: null,
        earlyCrashes: null,
    },
    keptFrom: SUMMARY_DAY.from,
};

const FRAMES: FrameDistribution = {
    range: '24h',
    bounds: [10, 25, 50],
    budget: 50,
    now: { from: 0, to: 0, ticks: 1000, shares: null, p50: 6, p95: 14, p99: 30, overBudget: 0.003 },
    before: { from: 0, to: 0, ticks: 0, shares: null, p50: null, p95: null, p99: null, overBudget: null },
    since: null,
};

const COUNTS: ModerationCounts = { range: '24h', kicks: 4, bans: 2 };

const EVENTS: TimelineEvents = {
    events: [
        { key: 'restart-1', at: FROM + 3600, until: null, detail: { kind: 'restart', build: null } },
        {
            key: 'crash-2',
            at: FROM + 7200,
            until: null,
            detail: { kind: 'crash', hang: false, backOnlineAt: FROM + 7242, playersDropped: 27 },
        },
        { key: 'restart-3', at: FROM + 9000, until: null, detail: { kind: 'restart', build: null } },
    ],
    links: [],
    omitted: [],
};

/** What the test's Observer answers, by the end of the path asked. */
const answers = (overrides: Record<string, () => Response> = {}) => {
    const routes: Record<string, () => Response> = {
        '/metrics/series': () => Response.json(DAY),
        '/players/community': () => Response.json(COMMUNITY),
        '/drops/summary': () => Response.json(SUMMARY_DAY),
        '/drops/sessions': () => Response.json(SURVIVAL),
        '/metrics/frames': () => Response.json(FRAMES),
        '/moderation/counts': () => Response.json(COUNTS),
        '/metrics/events': () => Response.json(EVENTS),
        ...overrides,
    };
    vi.stubGlobal(
        'fetch',
        vi.fn(async (url: string) => {
            const path = url.split('?')[0] ?? '';
            const route = Object.keys(routes).find((end) => path.endsWith(end));
            return route === undefined
                ? Response.json({ code: 'not_found' }, { status: 404 })
                : (routes[route] as () => Response)();
        }),
    );
};

/** Ten sessions of which `ended` were ended by their player, too few to reach a median. */
const unfinished = (ended: number) => () =>
    Response.json({ ...SURVIVAL, now: { ...SURVIVAL.now, sessions: 10, ended, median: null } });

const featureOff = () => Response.json({ code: 'feature_disabled', params: {} }, { status: 409 });

const ACCOUNT: Me = {
    id: 2,
    username: 'kenji',
    isOwner: false,
    permissions: '14001',
    mustChangePassword: false,
    twoFactor: false,
    mustSetUpTwoFactor: false,
    discord: false,
};

const figures = async (me: Me = ACCOUNT) => {
    const live = new Realtime({
        ticket: async () => 'ticket',
        connect: () => ({ send: () => {}, close: () => {} }),
        refetch: () => {},
    });
    const client = new QueryClient({ defaultOptions: { queries: { retry: false, refetchInterval: false } } });
    render(
        <QueryClientProvider client={client}>
            <I18nProvider>
                <MeContext value={me}>
                    <LiveContext value={live}>
                        <LiveMetricsProvider>
                            <PlayerFigures period="24h" />
                            <StabilityFigures period="24h" />
                        </LiveMetricsProvider>
                    </LiveContext>
                </MeContext>
            </I18nProvider>
        </QueryClientProvider>,
    );
    await settle();
    await settle();
};

/** A figure as it reads: its value with its unit, then its lines; `null` when it is not shown. */
const figure = (label: string) => {
    const link = [...document.querySelectorAll('a')].find((anchor) => anchor.textContent === label);
    const section = link?.closest('section');
    return section === null || section === undefined
        ? null
        : [...section.querySelectorAll('p')].map((line) => line.textContent);
};

describe('Key figures', () => {
    afterAll(() => {
        vi.useRealTimers();
    });

    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('should fill each figure from what Observer kept over the last 24 hours', async () => {
        answers();
        await figures();
        const words = en.overview.figures;

        expect(figure(words.online)).toEqual([
            words.unknown,
            words.peak('58', words.peakAt(formatClock('en', (FROM + PEAK * STEP) * 1000, 'UTC'))),
        ]);
        expect(figure(words.playersToday)).toEqual(['214', words.newToday(18, 231)]);
        expect(figure(words.session)).toEqual([
            '47 min',
            words.sessions(SUMMARY_DAY.sessions, formatPlayTime('en', SUMMARY_DAY.playedMs)),
        ]);
        expect(figure(words.ping)).toEqual([`48${words.ms}`, words.slowest('112')]);
        expect(figure(words.drops)).toEqual([
            `${formatShare('en', 1 / 11)}${words.ofSessions}`,
            words.crashShare(formatShare('en', 64 / (64 + 52 + 9 + 6 + 18))),
        ]);
        expect(figure(words.kicks)).toEqual([`28${words.kicksUnit(28)}`, words.byStaff(4, 2)]);
        expect(figure(words.server)).toEqual([
            `${new Intl.NumberFormat('en', { style: 'percent', maximumFractionDigits: 1 }).format(
                1 - 90 / (24 * BUCKETS),
            )}${words.onlineUnit}`,
            words.runs(1, 0, 2),
        ]);
        const asked = vi.mocked(fetch).mock.calls.map(([url]) => String(url));
        const events = new URL(asked.find((url) => url.includes('/metrics/events')) ?? '', 'http://lab');
        expect(Number(events.searchParams.get('to'))).toBeGreaterThan(Date.now() / 1000);
        expect(figure(words.tick)).toEqual([
            '14ms',
            words.faster,
            words.overBudget(formatShare('en', 0.003), '50'),
        ]);
    });

    it('should leave out what the account may not read, and count only the staff on kicks then', async () => {
        answers();
        await figures({ ...ACCOUNT, permissions: '1' });
        const words = en.overview.figures;

        expect(figure(words.playersToday)).toBeNull();
        expect(figure(words.session)).toBeNull();
        expect(figure(words.drops)).toBeNull();
        expect(figure(words.kicks)).toEqual([`4${words.staffKicks}`, words.bansOnly(2)]);
        expect(document.querySelectorAll('section section').length).toBe(5);
        const asked = vi.mocked(fetch).mock.calls.map(([url]) => String(url));
        expect(asked.filter((url) => url.includes('/drops/') || url.includes('/players/'))).toEqual([]);
    });

    it('should say the player drops are off rather than leave their figures unknown', async () => {
        answers({ '/drops/summary': featureOff, '/drops/sessions': featureOff });
        await figures();
        const words = en.overview.figures;

        expect(figure(words.drops)).toEqual([words.unknown, words.dropsOff]);
        expect(figure(words.session)).toEqual([words.unknown, words.dropsOff]);
    });

    it('should write a session past four hours only when most sessions ended, and leave it unknown while most are open', async () => {
        answers({ '/drops/sessions': unfinished(6) });
        await figures();
        expect(figure(en.overview.figures.session)?.[0]).toBe(en.overview.figures.sessionLonger('4h'));
        cleanup();

        answers({ '/drops/sessions': unfinished(3) });
        await figures();
        expect(figure(en.overview.figures.session)?.[0]).toBe(en.overview.figures.unknown);
    });

    it('should count crashes among unexpected drops only, and none without any', () => {
        expect(crashShare(SUMMARY_DAY)).toBeCloseTo(64 / 149);
        expect(
            crashShare({
                ...SUMMARY_DAY,
                categories: SUMMARY_DAY.categories.map((each) => ({ ...each, drops: each.expected ? 3 : 0 })),
            }),
        ).toBeNull();
    });
});
