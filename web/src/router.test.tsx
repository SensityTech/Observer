import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { RouterProvider } from '@tanstack/react-router';
import { cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { StrictMode } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { meQuery, setupQuery } from './api/auth';
import type { Me } from './api/generated/Me';
import type { StoredLaunch } from './api/generated/StoredLaunch';
import { DEFAULT_LAUNCH, launchQuery } from './api/launch';
import { nodesQuery } from './api/nodes';
import { serversQuery } from './api/servers';
import { AccountLanguage } from './i18n/AccountLanguage';
import { en } from './i18n/english';
import { I18nProvider } from './i18n/I18nProvider';
import { createPanelRouter } from './router';
import { currentServer, setCurrentServer } from './servers/current';

// The shell and the pages stand in by their headings: what is tested is where the panel goes.
vi.mock('./shell/AppShell', async () => {
    const { Outlet } = await import('@tanstack/react-router');
    const { useQuery } = await import('@tanstack/react-query');
    const { MeContext } = await import('./auth/me');
    const auth = await import('./api/auth');
    return {
        AppShell: () => {
            const { data: me } = useQuery(auth.meQuery);
            return me ? (
                <MeContext value={me}>
                    <Outlet />
                </MeContext>
            ) : null;
        },
    };
});
vi.mock('./shell/FocusShell', async () => {
    const { Outlet } = await import('@tanstack/react-router');
    const { useQuery } = await import('@tanstack/react-query');
    const { MeContext } = await import('./auth/me');
    const auth = await import('./api/auth');
    return {
        FocusShell: () => {
            const { data: me } = useQuery(auth.meQuery);
            return me ? (
                <MeContext value={me}>
                    <Outlet />
                </MeContext>
            ) : null;
        },
    };
});
vi.mock('./pages/OverviewPage', () => ({ OverviewPage: () => <h1>Overview</h1> }));
vi.mock('./pages/ServerSetupPage', () => ({ ServerSetupPage: () => <h1>Server setup</h1> }));
vi.mock('./pages/DocsPage', () => ({ DocsPage: () => <h1>Documentation</h1> }));
vi.mock('./pages/StatisticsPage', () => ({ StatisticsPage: () => <h1>Statistics</h1> }));
vi.mock('./pages/DropsPage', () => ({ DropsPage: () => <h1>Stability</h1> }));
vi.mock('./pages/CrashKnowledgePage', () => ({ CrashKnowledgePage: () => <h1>Crash knowledge</h1> }));
vi.mock('./pages/SettingsPage', async () => {
    const { Outlet } = await import('@tanstack/react-router');
    return { SettingsPage: () => <Outlet /> };
});
vi.mock('./settings/Category', async () => {
    const { useParams } = await import('@tanstack/react-router');
    return {
        SettingsCategory: () => {
            const { category } = useParams({ strict: false });
            return <h1>Settings {category}</h1>;
        },
    };
});

const OWNER: Me = {
    id: 1,
    username: 'ada',
    isOwner: true,
    permissions: 'fff',
    mustChangePassword: false,
    twoFactor: false,
    mustSetUpTwoFactor: false,
    discord: false,
};
/** A moderator who views the dashboard and nothing else. */
const VIEWER: Me = {
    id: 2,
    username: 'kenji',
    isOwner: false,
    permissions: '1',
    mustChangePassword: false,
    twoFactor: false,
    mustSetUpTwoFactor: false,
    discord: false,
};
/** An analyst who views the drops and nothing else. */
const ANALYST: Me = {
    id: 4,
    username: 'noor',
    isOwner: false,
    permissions: (1n << 16n).toString(16),
    mustChangePassword: false,
    twoFactor: false,
    mustSetUpTwoFactor: false,
    discord: false,
};
/** An account that holds no permission: its own settings are all it opens. */
const NOBODY: Me = {
    id: 3,
    username: 'lin',
    isOwner: false,
    permissions: '0',
    mustChangePassword: false,
    twoFactor: false,
    mustSetUpTwoFactor: false,
    discord: false,
};

const SAVED: StoredLaunch = {
    settings: { ...DEFAULT_LAUNCH, dataPath: 'D:\\FXServer\\server-data' },
    version: 1,
    legacyBuildPath: null,
};

/**
 * The panel at `path`, its queries already answered as `cached` says. `strict` renders it as
 * `main.tsx` does in development: under StrictMode, the account's language read beside the router.
 */
const panel = (path: string, cached: [readonly unknown[], unknown][], strict = false) => {
    window.history.replaceState(null, '', path);
    const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity, retry: false } } });
    // No server tells another set of permissions: each account holds what its own says. No hub.
    client.setQueryData(serversQuery.queryKey, { servers: [], several: false, hub: false });
    client.setQueryData(nodesQuery.queryKey, null);
    for (const [key, data] of cached) {
        client.setQueryData(key, data);
    }
    const router = createPanelRouter(client);
    const tree = (
        <I18nProvider>
            <QueryClientProvider client={client}>
                {strict && <AccountLanguage />}
                <RouterProvider router={router} />
            </QueryClientProvider>
        </I18nProvider>
    );
    const view = render(strict ? <StrictMode>{tree}</StrictMode> : tree);
    return { ...view, router };
};

/** The account as the API answers it a moment later; an aborted request rejects as fetch does. */
const answering = (answer: () => Promise<Response>) =>
    vi.fn(
        (_url: string, { signal }: RequestInit) =>
            new Promise<Response>((resolve, reject) => {
                signal?.addEventListener('abort', () => reject(new DOMException('', 'AbortError')));
                setTimeout(() => answer().then(resolve, reject), 20);
            }),
    );

describe('the panel router', () => {
    beforeEach(() => {
        // Each navigation scrolls to the top, which jsdom does not implement.
        vi.stubGlobal('scrollTo', () => {});
    });

    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
        localStorage.clear();
        setCurrentServer('default');
    });

    it('should send another account from the server setup to where it lands', async () => {
        const { findByRole, router } = panel('/server/setup', [[meQuery.queryKey, VIEWER]]);

        await findByRole('heading', { name: 'Overview' });
        expect(router.state.location.pathname).toBe('/');
    });

    it('should send the owner from the Overview to the server setup while nothing is saved', async () => {
        const { findByRole, router } = panel('/', [
            [meQuery.queryKey, OWNER],
            [launchQuery.queryKey, null],
        ]);

        await findByRole('heading', { name: 'Server setup' });
        expect(router.state.location.pathname).toBe('/server/setup');
    });

    it('should land the owner on the Overview once the launch settings are saved', async () => {
        const { findByRole, router } = panel('/', [
            [meQuery.queryKey, OWNER],
            [launchQuery.queryKey, SAVED],
        ]);

        await findByRole('heading', { name: 'Overview' });
        expect(router.state.location.pathname).toBe('/');
    });

    it('should land another account on the Overview without asking for the launch settings', async () => {
        const fetch = vi.fn(async () => Response.json({ code: 'owner_only' }, { status: 403 }));
        vi.stubGlobal('fetch', fetch);

        const { findByRole } = panel('/', [[meQuery.queryKey, VIEWER]]);

        await findByRole('heading', { name: 'Overview' });
        expect(fetch).not.toHaveBeenCalled();
    });

    it.each([
        ['/server', 'launch', ''],
        ['/server#setting-hangDetection', 'launch', 'setting-hangDetection'],
        ['/users', 'users', ''],
        ['/files', 'files', ''],
        ['/account', 'account', ''],
    ])(
        'should take %s, a page that became settings, to its category, its hash kept',
        async (path, category, hash) => {
            const { findByRole, router } = panel(path, [[meQuery.queryKey, OWNER]]);

            await findByRole('heading', { name: `Settings ${category}` });
            expect(router.state.location.pathname).toBe(`/settings/${category}`);
            expect(router.state.location.hash).toBe(hash);
        },
    );

    it.each([
        [OWNER, 'launch'],
        [VIEWER, 'restarts'],
        [NOBODY, 'account'],
    ] as const)('should open the settings of %o on the first category it may see', async (me, category) => {
        const { findByRole, router } = panel('/settings', [[meQuery.queryKey, me]]);

        await findByRole('heading', { name: `Settings ${category}` });
        expect(router.state.location.pathname).toBe(`/settings/${category}`);
    });

    it("should land an account limited to another server than the one remembered on that server's Overview", async () => {
        const { findByRole, router } = panel('/', [
            [meQuery.queryKey, NOBODY],
            [
                serversQuery.queryKey,
                {
                    servers: [
                        {
                            id: 'test',
                            name: 'Test',
                            version: 1,
                            createdAt: '2026-12-01T10:00:00Z',
                            state: 'online',
                            permissions: '1',
                        },
                    ],
                    several: true,
                    hub: false,
                },
            ],
        ]);

        await findByRole('heading', { name: 'Overview' });
        expect(router.state.location.pathname).toBe('/');
        expect(currentServer()).toBe('test');
    });

    it('should open the documentation for an account that holds no permission', async () => {
        const { findByRole, router } = panel('/docs#bans', [[meQuery.queryKey, NOBODY]]);

        await findByRole('heading', { name: 'Documentation' });
        expect(router.state.location.pathname).toBe('/docs');
        expect(router.state.location.hash).toBe('bans');
    });

    it("should take the drops' old address to Statistics' stability view, its filters kept", async () => {
        const { findByRole, router } = panel('/drops?range=30d&category=kick&run=12', [
            [meQuery.queryKey, ANALYST],
        ]);

        await findByRole('heading', { name: 'Stability' });
        expect(router.state.location.pathname).toBe('/statistics/stability');
        expect(router.state.location.search).toEqual({ range: '30d', category: 'kick', run: 12 });
    });

    it("should take the crash knowledge's old address to its place under the stability view", async () => {
        const { findByRole, router } = panel('/drops/knowledge', [[meQuery.queryKey, ANALYST]]);

        await findByRole('heading', { name: 'Crash knowledge' });
        expect(router.state.location.pathname).toBe('/statistics/stability/knowledge');
    });

    it('should open the stability view for an account that sees the drops but not the dashboard', async () => {
        const { findByRole, router } = panel('/statistics', [[meQuery.queryKey, ANALYST]]);

        await findByRole('heading', { name: 'Stability' });
        expect(router.state.location.pathname).toBe('/statistics/stability');
    });

    it('should keep an account that sees the dashboard on the statistics it asked for', async () => {
        const { findByRole, router } = panel('/statistics?tab=measures', [[meQuery.queryKey, VIEWER]]);

        await findByRole('heading', { name: 'Statistics' });
        expect(router.state.location.search).toEqual({ tab: 'measures' });
    });

    it('should say a category of the settings that does not exist is not found', async () => {
        const { findByText, queryByRole } = panel('/settings/everything', [[meQuery.queryKey, OWNER]]);

        await findByText(en.notFound.title);
        expect(queryByRole('heading', { name: /^Settings/ })).toBeNull();
    });

    // StrictMode mounts the language's reader of the account twice; leaving, the reader cancels the
    // account's first request, which the route's guard is waiting on.
    it('should open a first visit under strict mode, its account read once its request is cancelled', async () => {
        localStorage.setItem('observer.sessionKey', 'key');
        vi.stubGlobal(
            'fetch',
            answering(async () => Response.json(OWNER)),
        );

        const { findByRole, queryByText } = panel('/', [[launchQuery.queryKey, SAVED]], true);

        await findByRole('heading', { name: 'Overview' });
        expect(queryByText(en.failure.unknown)).toBeNull();
    });

    it('should still say so when the account cannot be read on a first visit under strict mode', async () => {
        localStorage.setItem('observer.sessionKey', 'key');
        vi.stubGlobal(
            'fetch',
            answering(() => Promise.reject(new TypeError('Failed to fetch'))),
        );

        const { findByText, queryByRole } = panel('/', [[launchQuery.queryKey, SAVED]], true);

        await findByText(en.failure.network);
        expect(queryByRole('heading', { name: 'Overview' })).toBeNull();
    });

    it('should take the new owner from the account setup to the server setup', async () => {
        // The sign-in stage stays still, as under reduced motion: jsdom draws no canvas.
        vi.stubGlobal('matchMedia', () => ({
            matches: true,
            addEventListener: () => {},
            removeEventListener: () => {},
        }));
        vi.stubGlobal(
            'fetch',
            vi.fn(async (url: string) =>
                url === '/api/servers'
                    ? Response.json({ servers: [], several: false, hub: false })
                    : url === '/api/nodes'
                      ? Response.json({ code: 'feature_disabled' }, { status: 404 })
                      : Response.json({ sessionKey: 'key', me: OWNER }),
            ),
        );
        const { findByRole, getByLabelText, getByRole, router } = panel('/setup#TOKEN', [
            [setupQuery.queryKey, { required: true }],
            [meQuery.queryKey, null],
        ]);
        await findByRole('button', { name: en.setup.submit });

        fireEvent.change(getByLabelText(en.setup.username), { target: { value: 'ada' } });
        fireEvent.change(getByLabelText(en.setup.password), { target: { value: 'a long owner passphrase' } });
        fireEvent.change(getByLabelText(en.setup.confirm), { target: { value: 'a long owner passphrase' } });
        fireEvent.click(getByRole('button', { name: en.setup.submit }));

        await findByRole('heading', { name: 'Server setup' });
        await waitFor(() => expect(router.state.location.pathname).toBe('/server/setup'));
    });
});
