import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, render } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { MetricsSeries } from '../api/generated/MetricsSeries';
import type { TimelineEvents } from '../api/generated/TimelineEvents';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { Availability, hoursOf, stateOf } from './Availability';
import { PERIOD_SERIES } from './period';

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

/** Midnight UTC on 11 December 2026. */
const MIDNIGHT = Date.UTC(2026, 11, 11) / 1000;

/** Two hours of 2-minute buckets from midnight UTC, each with the samples given. */
const twoHours = (online: (index: number) => number): MetricsSeries => ({
    range: '24h',
    step: 120,
    from: MIDNIGHT,
    buckets: 60,
    last: null,
    series: PERIOD_SERIES.map((series) => ({ series, values: Array.from({ length: 60 }, () => null) })),
    markers: [],
    observed: Array.from({ length: 60 }, () => 24),
    online: Array.from({ length: 60 }, (_, index) => online(index)),
});

describe('Availability', () => {
    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it("should group the buckets by the hours of the server's zone, half-hour zones included", () => {
        const page = twoHours(() => 24);

        expect(hoursOf(page, 'UTC').map(({ day, hour, observed }) => [day, hour, observed])).toEqual([
            ['2026-12-11', 0, 720],
            ['2026-12-11', 1, 720],
        ]);
        expect(hoursOf(page, 'Asia/Kolkata').map(({ hour, observed }) => [hour, observed])).toEqual([
            [5, 360],
            [6, 720],
            [7, 360],
        ]);
    });

    it('should tell an hour online all along from one offline part of it, most of it, or not watched', () => {
        expect(stateOf({ observed: 720, online: 720 })).toBe('up');
        expect(stateOf({ observed: 720, online: 700 })).toBe('part');
        expect(stateOf({ observed: 720, online: 360 })).toBe('part');
        expect(stateOf({ observed: 720, online: 359 })).toBe('down');
        expect(stateOf({ observed: 0, online: 0 })).toBe('none');
    });

    it('should list the hours not online all along, the runs with their times, and how long the server ran degraded', async () => {
        const page = twoHours((index) => (index === 40 ? 0 : 24));
        page.series = page.series.map((data) => ({
            ...data,
            values: data.values.map((_, index) => {
                if (data.series === 'degraded') return index < 3 ? 120 : 0;
                if (data.series === 'mainThreadStalled') return index < 2 ? 120 : 0;
                if (data.series === 'heartbeatLate') return index === 2 ? 120 : 0;
                return null;
            }),
        }));
        const events: TimelineEvents = {
            events: [
                {
                    key: 'crash-1',
                    at: MIDNIGHT + 4800,
                    until: null,
                    detail: {
                        kind: 'crash',
                        hang: false,
                        backOnlineAt: MIDNIGHT + 4842,
                        playersDropped: null,
                    },
                },
            ],
            links: [],
            omitted: [],
        };
        vi.stubGlobal(
            'fetch',
            vi.fn(async (url: string) =>
                Response.json(url.includes('/metrics/events') ? events : page, { status: 200 }),
            ),
        );
        const words = en.overview.availability;
        const { container } = render(
            <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
                <I18nProvider>
                    <Availability period="24h" />
                </I18nProvider>
            </QueryClientProvider>,
        );
        await settle();
        await settle();

        const offline = [...container.querySelectorAll('.sr-only li')].map((item) => item.textContent);
        expect(offline).toEqual([words.offlineFor(words.cell('01:00', words.states.part), '2 min')]);
        expect(container.textContent).toContain(words.crashBack('01:20', '42 s'));
        expect(container.textContent).toContain(
            words.degraded('6 min', [
                words.problem(words.problems.mainThreadStalled, '4 min'),
                words.problem(words.problems.heartbeatLate, '2 min'),
            ]),
        );
    });
});
