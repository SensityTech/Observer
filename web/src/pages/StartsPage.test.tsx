import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, waitFor, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { StartComparison } from '../api/generated/StartComparison';
import type { StartHistory } from '../api/generated/StartHistory';
import type { StartSummary } from '../api/generated/StartSummary';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { StartsPage } from './StartsPage';

const words = en.starts;

const start = (
    id: number,
    at: string,
    tookMs: number | null,
    extra: Partial<StartSummary> = {},
): StartSummary => ({
    id,
    startedAt: at,
    tookMs,
    build: 17000,
    kind: 'restart',
    started: 214,
    failed: 0,
    timedMs: 20_000,
    slowest: { resource: 'ox_inventory', ms: 3100 },
    cut: false,
    ...extra,
});

const HISTORY: StartHistory = {
    starts: [
        start(60, '2026-11-10T14:02:11Z', 32_500, {
            failed: 1,
            slowest: { resource: 'garage', ms: 9000 },
        }),
        start(59, '2026-11-10T09:44:30Z', 28_400, { kind: 'requested' }),
        start(58, '2026-11-10T06:00:04Z', 28_900),
        start(57, '2026-11-09T23:12:47Z', 41_200, { kind: 'recovery' }),
    ],
};

const COMPARISON: StartComparison = {
    start: HISTORY.starts[0] as StartSummary,
    against: HISTORY.starts[1] as StartSummary,
    resources: [
        { resource: 'chat', ms: 300, before: 'started', beforeMs: 320, deltaMs: -20 },
        { resource: 'garage', ms: 9000, before: 'started', beforeMs: 1200, deltaMs: 7800 },
        { resource: 'newhud', ms: 820, before: 'absent', beforeMs: null, deltaMs: null },
        { resource: 'qb-core', ms: 2400, before: 'started', beforeMs: 2900, deltaMs: -500 },
        { resource: 'broken-dealer', ms: null, before: 'started', beforeMs: 140, deltaMs: null },
    ],
    gone: ['oldmap'],
};

const answer = (data: unknown, status = 200) => Response.json(data, { status });

const serve = (routes: Record<string, (search: string) => Response>) => {
    const asked: { path: string; search: string }[] = [];
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string) => {
            const [path = '', search = ''] = String(input)
                .replace(/^\/api/, '')
                .split('?');
            asked.push({ path, search });
            return routes[path]?.(search) ?? answer({ code: 'not_found', params: {} }, 404);
        }),
    );
    return asked;
};

const open = () => {
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    return render(
        <I18nProvider>
            <QueryClientProvider client={client}>
                <StartsPage />
            </QueryClientProvider>
        </I18nProvider>,
    );
};

const cells = (row: HTMLElement | undefined) =>
    within(row as HTMLElement)
        .getAllByRole('cell')
        .map((cell) => cell.textContent);

describe('StartsPage', () => {
    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('should show the last start beside the one before it, the biggest changes first', async () => {
        serve({
            '/servers/default/metrics/starts': () => answer(HISTORY),
            '/servers/default/metrics/starts/60': () => answer(COMPARISON),
        });
        const { findByRole, getByRole, getByText, getAllByRole } = open();

        const table = await findByRole('table', { name: words.cols.resource });
        expect(getByText(words.tiles.lastAbout('+4.10 s'))).not.toBeNull();
        expect(getByText(words.tiles.slowestAbout('garage'))).not.toBeNull();
        expect(getByRole('img', { name: words.chartLabel(4, '32.5 s') })).not.toBeNull();
        const rows = within(table).getAllByRole('row').slice(1);
        expect(rows.map((row) => cells(row)[0])).toEqual([
            'newhud',
            'broken-dealer',
            'garage',
            'qb-core',
            'chat',
        ]);
        expect(cells(rows[0])[3]).toBe(words.new);
        expect(cells(rows[1])[1]).toBe(words.didNotStart);
        expect(within(rows[2] as HTMLElement).getByText(words.slower('7.80 s'))).not.toBeNull();
        expect(within(rows[3] as HTMLElement).getByText(words.faster('500 ms'))).not.toBeNull();
        expect(cells(rows[4])[3]).toBe(words.same);
        expect(getByText('oldmap')).not.toBeNull();

        fireEvent.click(getByRole('button', { name: words.sorts.order }));
        const ordered = within(getByRole('table', { name: words.cols.resource }))
            .getAllByRole('row')
            .slice(1);
        expect(ordered.map((row) => cells(row)[0])).toEqual([
            'chat',
            'garage',
            'newhud',
            'qb-core',
            'broken-dealer',
        ]);
        expect(getAllByRole('button', { name: /^Show the start of/ })[0]?.getAttribute('aria-pressed')).toBe(
            'true',
        );
    });

    it('should set a start beside the one chosen, and show another start when it is picked', async () => {
        const asked = serve({
            '/servers/default/metrics/starts': () => answer(HISTORY),
            '/servers/default/metrics/starts/60': (search) =>
                answer(
                    search === 'against=57'
                        ? ({
                              ...COMPARISON,
                              against: HISTORY.starts[3] as StartSummary,
                          } satisfies StartComparison)
                        : COMPARISON,
                ),
            '/servers/default/metrics/starts/59': () =>
                answer({ ...COMPARISON, start: HISTORY.starts[1] as StartSummary } satisfies StartComparison),
        });
        const { findByRole, getAllByRole } = open();

        const choice = await findByRole('combobox', { name: words.compare });
        fireEvent.change(choice, { target: { value: '57' } });
        await waitFor(() =>
            expect(
                asked.some(
                    (call) =>
                        call.path === '/servers/default/metrics/starts/60' && call.search === 'against=57',
                ),
            ).toBe(true),
        );

        fireEvent.click(getAllByRole('button', { name: /^Show the start of/ })[1] as HTMLElement);
        await findByRole('table', { name: words.cols.resource });
        expect(asked.some((call) => call.path === '/servers/default/metrics/starts/59')).toBe(true);
    });

    it('should say when no start is kept, and when the statistics are off', async () => {
        serve({ '/servers/default/metrics/starts': () => answer({ starts: [] } satisfies StartHistory) });
        const empty = open();
        expect(await empty.findByText(words.none)).not.toBeNull();
        cleanup();

        serve({
            '/servers/default/metrics/starts': () =>
                answer({ code: 'feature_disabled', params: { feature: 'metrics' } }, 404),
        });
        const off = open();
        expect(await off.findByRole('status')).not.toBeNull();
        expect(off.queryByRole('table')).toBeNull();
    });

    it('should draw the starts and the resources as cards on a phone', async () => {
        vi.stubGlobal('matchMedia', (query: string) => ({
            matches: query.includes('max-width'),
            addEventListener: vi.fn(),
            removeEventListener: vi.fn(),
        }));
        serve({
            '/servers/default/metrics/starts': () => answer(HISTORY),
            '/servers/default/metrics/starts/60': () => answer(COMPARISON),
        });
        const { findByText, queryByRole } = open();

        expect(await findByText(words.beforeAt('1.20 s'))).not.toBeNull();
        expect(queryByRole('table')).toBeNull();
    });
});
