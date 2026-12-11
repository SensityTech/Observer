import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import type { UpdatesView } from '../api/generated/UpdatesView';
import { updatesQuery } from '../api/updates';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { UpdatePrompt } from './UpdatePrompt';

const words = en.updates.prompt;

beforeAll(() => {
    // jsdom has the element but not its modal methods.
    HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
        this.open = true;
    };
    HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
        this.open = false;
    };
});

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

const VIEW: UpdatesView = {
    current: '1.0.0',
    checkedAt: '2026-12-11T09:00:00Z',
    checking: false,
    checkFailure: null,
    available: {
        version: '1.1.0',
        name: 'Observer 1.1.0',
        publishedAt: '2026-12-11T08:00:00Z',
        notes: "## What's Changed\n* Releases that install by themselves",
        notesCut: false,
        url: 'https://github.com/SensityTech/Observer/releases/tag/v1.1.0',
        asset: { name: 'observer-1.1.0-windows-x86_64.zip', size: 14_200_000 },
        signed: true,
    },
    job: null,
    last: null,
    blocked: null,
    nextRestartAt: null,
    autoInstall: false,
    heldBack: null,
};

/** The API, answering each `METHOD /path` from `routes`; anything else is not found. */
const serve = (routes: Record<string, (body: unknown) => Response>) => {
    const sent: { route: string; body: unknown }[] = [];
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string, init: RequestInit) => {
            const route = `${init.method ?? 'GET'} ${String(input).replace(/^\/api/, '')}`;
            const body: unknown = init.body === undefined ? undefined : JSON.parse(String(init.body));
            sent.push({ route, body });
            const answer = routes[route];
            return answer ? answer(body) : Response.json({ code: 'not_found', params: {} }, { status: 404 });
        }),
    );
    return sent;
};

const prompt = async (view: UpdatesView) => {
    const client = new QueryClient({
        defaultOptions: { queries: { staleTime: Infinity, retry: false, retryOnMount: false } },
    });
    client.setQueryData(updatesQuery.queryKey, view);
    const rendered = render(
        <QueryClientProvider client={client}>
            <I18nProvider>
                <UpdatePrompt />
            </I18nProvider>
        </QueryClientProvider>,
    );
    await settle();
    return rendered;
};

describe('UpdatePrompt', () => {
    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
        sessionStorage.clear();
        localStorage.clear();
    });

    it('shows what a newer release changes and installs it once accepted, turning automatic installs on when asked', async () => {
        const sent = serve({
            'POST /updates/install': () => Response.json({ ...VIEW, job: null }),
            'PUT /updates/settings': () => Response.json({ ...VIEW, autoInstall: true }),
        });
        await prompt(VIEW);

        expect(screen.getByRole('dialog', { name: words.title('1.1.0') })).not.toBeNull();
        expect(screen.getByText('Releases that install by themselves')).not.toBeNull();
        fireEvent.click(screen.getByRole('checkbox', { name: words.alsoAuto }));
        fireEvent.click(screen.getByRole('button', { name: en.updates.install('1.1.0') }));
        await settle();

        expect(sent.map(({ route }) => route)).toEqual(['POST /updates/install', 'PUT /updates/settings']);
        expect(sent[0]?.body).toEqual({ version: '1.1.0', when: 'now' });
        expect(sent[1]?.body).toEqual({ autoInstall: true });
    });

    it('declines a release for good, and puts one off until the panel is opened again', async () => {
        const sent = serve({
            'POST /updates/decline': () =>
                Response.json({ ...VIEW, heldBack: { version: '1.1.0', reason: 'declined' } }),
        });
        await prompt(VIEW);
        fireEvent.click(screen.getByRole('button', { name: words.decline }));
        await settle();

        expect(sent[0]).toEqual({ route: 'POST /updates/decline', body: { version: '1.1.0' } });
        expect(screen.queryByRole('dialog')).toBeNull();
        cleanup();

        await prompt(VIEW);
        fireEvent.click(screen.getByRole('button', { name: words.later }));
        await settle();
        expect(screen.queryByRole('dialog')).toBeNull();
        cleanup();
        await prompt(VIEW);
        expect(screen.queryByRole('dialog')).toBeNull();
    });

    it('stays away from a release left to the owner, and from an install the owner began', async () => {
        await prompt({ ...VIEW, heldBack: { version: '1.1.0', reason: 'declined' } });
        expect(screen.queryByRole('dialog')).toBeNull();
        cleanup();

        await prompt({
            ...VIEW,
            job: {
                version: '1.1.0',
                when: 'now',
                step: 'download',
                state: 'running',
                startedBy: 'ada',
                automatic: false,
                startedAt: '2026-12-11T09:00:00Z',
                finishedAt: null,
                download: null,
                restartAt: null,
                failure: null,
            },
        });
        expect(screen.queryByRole('dialog')).toBeNull();
    });

    it('says when a release that installs by itself will, until the owner has read it', async () => {
        const waiting: UpdatesView = {
            ...VIEW,
            autoInstall: true,
            job: {
                version: '1.1.0',
                when: 'scheduledRestart',
                step: 'wait',
                state: 'running',
                startedBy: '',
                automatic: true,
                startedAt: '2026-12-11T09:00:00Z',
                finishedAt: null,
                download: null,
                restartAt: null,
                failure: null,
            },
        };
        await prompt(waiting);

        expect(screen.getByText(words.byItselfNone('1.1.0'))).not.toBeNull();
        fireEvent.click(screen.getByRole('button', { name: words.ok }));
        await settle();
        cleanup();
        await prompt(waiting);
        expect(screen.queryByRole('dialog')).toBeNull();
    });
});
