import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, waitFor, within } from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { ReadinessFinding } from '../api/generated/ReadinessFinding';
import type { ReadinessReport } from '../api/generated/ReadinessReport';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { ReadinessPage } from './ReadinessPage';

vi.mock('@tanstack/react-router', () => ({
    Link: ({ to, children, className }: { to: string; children: ReactNode; className?: string }) => (
        <a href={to} className={className}>
            {children}
        </a>
    ),
}));

const words = en.tools.readiness;

const finding = (fields: Partial<ReadinessFinding> & Pick<ReadinessFinding, 'rule' | 'severity'>) =>
    ({
        resource: null,
        file: null,
        line: null,
        subject: null,
        count: 1,
        ...fields,
    }) satisfies ReadinessFinding;

const REPORT: ReadinessReport = {
    edition: 'fivemLegacy',
    generatedAt: '2026-12-06T14:02:00Z',
    elapsedMs: 1109,
    resources: [
        { name: 'cars', path: 'resources/[vehicles]/cars', started: true },
        { name: 'voice', path: 'resources/voice', started: true },
        { name: 'old', path: 'resources/old', started: false },
    ],
    filesRead: 12,
    counts: { blocking: 2, convert: 2, check: 6, resources: 3 },
    findings: [
        finding({
            rule: 'escrowed',
            severity: 'blocking',
            resource: 'cars',
            file: 'resources/[vehicles]/cars',
        }),
        finding({
            rule: 'audioDataFile',
            severity: 'blocking',
            resource: 'cars',
            file: 'resources/[vehicles]/cars/fxmanifest.lua',
            line: 8,
            subject: 'AUDIO_GAMEDATA',
        }),
        finding({ rule: 'kvpDatabase', severity: 'convert', file: 'db', subject: 'default' }),
        finding({
            rule: 'streamFolder',
            severity: 'convert',
            resource: 'old',
            file: 'resources/old/stream',
            count: 3,
        }),
        ...['CMoveObject', 'LightEntity', 'Object', 'Building', 'ScaleformStore'].map((pool, index) =>
            finding({
                rule: 'poolNotAllowed',
                severity: 'check',
                file: 'server.cfg',
                line: 120 + index,
                subject: pool,
            }),
        ),
        finding({
            rule: 'mumbleNative',
            severity: 'check',
            resource: 'voice',
            file: 'resources/voice/client/main.lua',
            line: 12,
            subject: 'MumbleSetTalkerProximity',
            count: 4,
        }),
    ],
    total: 10,
    notes: [],
    notesTotal: 0,
};

const shown = (last: ReadinessReport | null) => {
    const calls: string[] = [];
    vi.stubGlobal(
        'fetch',
        vi.fn(async (url: string, init?: RequestInit) => {
            const route = `${init?.method ?? 'GET'} ${url.replace('/api', '')}`;
            calls.push(route);
            if (route === 'GET /servers/default/tools/enhanced-readiness') {
                return Response.json(last);
            }
            if (route === 'POST /servers/default/tools/enhanced-readiness/read') {
                return Response.json(REPORT);
            }
            return Response.json({ code: 'not_found' }, { status: 404 });
        }),
    );
    const view = render(
        <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
            <I18nProvider>
                <ReadinessPage />
            </I18nProvider>
        </QueryClientProvider>,
    );
    return { ...view, calls };
};

afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
});

describe('ReadinessPage', () => {
    it('reads the folder by itself when no report was read since Observer started', async () => {
        const view = shown(null);
        await view.findByText(words.rules.kvpDatabase.title);
        expect(view.calls).toContain('POST /servers/default/tools/enhanced-readiness/read');
    });

    it('shows the latest report without reading again until asked', async () => {
        const view = shown(REPORT);
        await view.findByText(words.rules.kvpDatabase.title);
        expect(view.calls).not.toContain('POST /servers/default/tools/enhanced-readiness/read');
        fireEvent.click(view.getByRole('button', { name: words.readAgain }));
        await waitFor(() =>
            expect(view.calls).toContain('POST /servers/default/tools/enhanced-readiness/read'),
        );
    });

    it('groups the cfg findings of one rule, with their lines and a way to the rest', async () => {
        const view = shown(REPORT);
        const title = await view.findByText(words.rules.poolNotAllowed.title);
        const row = within(title.closest('div.grid') as HTMLElement);
        expect(row.getByText('server.cfg:120')).toBeTruthy();
        expect(row.queryByText('server.cfg:124')).toBeNull();
        fireEvent.click(row.getByRole('button', { name: words.morePlaces(1) }));
        expect(row.getByText('server.cfg:124')).toBeTruthy();
        expect(row.getByText(words.measured)).toBeTruthy();
    });

    it('opens the resource with the most to block first, and names files inside it', async () => {
        const view = shown(REPORT);
        const cars = await view.findByRole('button', { name: /cars/ });
        expect(cars.getAttribute('aria-expanded')).toBe('true');
        expect(view.getByText(words.resourceFolder)).toBeTruthy();
        expect(view.getByText('fxmanifest.lua:8')).toBeTruthy();
        const docs = view.getAllByRole('link', { name: words.docs });
        expect(docs.some((link) => link.getAttribute('href')?.endsWith('#removed-features'))).toBe(true);
    });

    it('filters by severity, and leaves resources the cfg does not start out until asked', async () => {
        const view = shown(REPORT);
        await view.findByRole('button', { name: /cars/ });
        expect(view.queryByRole('button', { name: /old/ })).toBeNull();
        fireEvent.click(view.getByRole('switch'));
        expect(view.getByRole('button', { name: /old/ })).toBeTruthy();
        fireEvent.click(view.getByRole('button', { name: /^To check/ }));
        expect(view.queryByRole('button', { name: /cars/ })).toBeNull();
        expect(view.getByRole('button', { name: /voice/ })).toBeTruthy();
    });

    it('says what is left to finish on a server that already runs Enhanced', async () => {
        const view = shown({ ...REPORT, edition: 'fivemEnhanced' });
        expect(await view.findByRole('heading', { level: 1, name: words.titleEnhanced })).toBeTruthy();
        expect(view.getByText(words.leadEnhanced)).toBeTruthy();
    });
});
