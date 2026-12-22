/// <reference types="vitest/jsdom" />
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import {
    createMemoryHistory,
    createRootRoute,
    createRoute,
    createRouter,
    RouterProvider,
} from '@tanstack/react-router';
import { act, cleanup, fireEvent, render, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { meQuery } from '../api/auth';
import { onlineQuery } from '../api/players';
import type { Me } from '../api/generated/Me';
import { Permission } from '../api/generated/Permission';
import type { ServerStatus } from '../api/generated/ServerStatus';
import { ARTIFACTS } from '../artifacts/fixtures';
import { formatPermissions } from '../auth/permissions';
import { CRASH_ALERT } from '../diagnostics/fixtures';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { LiveContext } from '../live/context';
import { Realtime, type SocketEvents } from '../live/realtime';
import { AppShell } from './AppShell';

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

const STATUS: ServerStatus = {
    state: 'online',
    cause: { kind: 'ready' },
    since: '2026-10-29T10:01:00Z',
    startedAt: '2026-10-29T10:00:00Z',
    generation: 4,
    problems: [],
    build: 35245,
    players: null,
    restartAt: null,
    launch: 'ready',
    name: 'Los Santos',
    port: 30120,
    start: null,
    stopHolders: [],
    stop: null,
};

const rect = (top: number, bottom: number) => ({ top, bottom }) as DOMRect;

/**
 * The signed-in shell around an Overview that stands in by its heading. Its socket says what `say`
 * is given, and nothing else.
 */
const shell = (me: Me = OWNER, path = '/') => {
    let socket: SocketEvents | undefined;
    const root = createRootRoute({ component: AppShell });
    const overview = createRoute({
        getParentRoute: () => root,
        path: '/',
        component: () => <h1>Overview</h1>,
    });
    const logs = createRoute({
        getParentRoute: () => root,
        path: '/logs',
        component: () => <h1>Logs</h1>,
    });
    const router = createRouter({
        routeTree: root.addChildren([overview, logs]),
        history: createMemoryHistory({ initialEntries: [path] }),
    });
    const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity, retry: false } } });
    client.setQueryData(meQuery.queryKey, me);
    client.setQueryData(onlineQuery.queryKey, { players: [] });
    const live = new Realtime({
        ticket: async () => 'ticket',
        connect: (_, events) => {
            socket = events;
            return { send: () => {}, close: () => {} };
        },
        refetch: () => {},
    });
    const view = render(
        <I18nProvider>
            <QueryClientProvider client={client}>
                <LiveContext value={live}>
                    <RouterProvider router={router} />
                </LiveContext>
            </QueryClientProvider>
        </I18nProvider>,
    );
    const say = (message: unknown) => act(() => socket?.message(JSON.stringify(message)));
    return { ...view, say };
};

describe('AppShell', () => {
    beforeEach(() => {
        // Each navigation scrolls to the top, which jsdom does not implement.
        vi.stubGlobal('scrollTo', () => {});
    });

    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
        jsdom.reconfigure({ url: 'http://localhost:3000/' });
    });

    it('should warn on every page when the panel is reached over plain HTTP at a LAN address', async () => {
        jsdom.reconfigure({ url: 'http://192.168.1.20:40125/' });

        const { findByRole, getByRole } = shell();
        await findByRole('heading', { name: 'Overview' });

        expect(within(getByRole('main')).getByRole('alert').textContent).toBe(
            `${en.app.plainHttp.title} ${en.app.plainHttp.body}`,
        );
    });

    it('should show the players beside every page only to an account that sees players', async () => {
        const without = shell({ ...OWNER, id: 2, username: 'grace', isOwner: false, permissions: '1' });
        await without.findByRole('heading', { name: 'Overview' });
        const hidden = without.queryByRole('button', { name: en.online.show('0') });
        cleanup();

        const moderator = shell({ ...OWNER, id: 3, username: 'hopper', isOwner: false, permissions: '4001' });
        await moderator.findByRole('heading', { name: 'Overview' });

        expect(hidden).toBeNull();
        expect(moderator.getByRole('button', { name: en.online.show('0') })).not.toBeNull();
    });

    it('should name the builds after the server program the builds topic says', async () => {
        const { findByRole, getByRole, say } = shell();
        await findByRole('heading', { name: 'Overview' });
        const nav = getByRole('navigation', { name: en.nav.sections });
        within(nav).getByRole('link', { name: en.nav.artifacts });

        say({ type: 'hello', connectionId: 1, contract: 1 });
        say({ type: 'snapshot', topic: 'server.artifacts', data: { ...ARTIFACTS, program: 'cfxServer' } });

        within(nav).getByRole('link', { name: 'cfx-server builds' });
    });

    it('should list the sections by what one comes for: a player, the server, what it did, its upkeep', async () => {
        const every = Object.values(Permission).reduce((mask, permission) => mask | permission, 0n);
        const { findByRole, getByRole } = shell({ ...OWNER, permissions: formatPermissions(every) });
        await findByRole('heading', { name: 'Overview' });

        const nav = getByRole('navigation', { name: en.nav.sections });
        expect(
            within(nav)
                .getAllByRole('link')
                .map((link) => link.textContent),
        ).toEqual([
            en.nav.overview,
            en.nav.console,
            en.nav.logs,
            en.nav.resources,
            en.nav.players,
            en.nav.map,
            en.nav.bans,
            en.nav.allowlist,
            en.nav.recordings,
            en.nav.schedule,
            en.nav.cfg,
            en.nav.artifacts,
            en.nav.clothing,
            en.nav.backups,
            en.nav.changes,
            en.nav.statistics,
            en.nav.starts,
            en.nav.findings,
            en.nav.entities,
            en.nav.diagnostics,
            en.nav.tools,
            en.nav.audit,
        ]);
        expect([...nav.querySelectorAll('.nav-group')].map((group) => group.textContent)).toEqual([
            en.nav.groupPlayers,
            en.nav.groupServer,
            en.nav.groupInsights,
            en.nav.groupDebug,
            en.nav.maintenance,
        ]);
    });

    it('should count the waiting requests on the Allowlist entry while the allowlist refuses', async () => {
        const { findByRole, getByRole, say } = shell({ ...OWNER, isOwner: false, permissions: '4001' });
        await findByRole('heading', { name: 'Overview' });
        await act(() => new Promise((resolve) => setTimeout(resolve, 0)));
        const entry = within(getByRole('link', { name: new RegExp(`^${en.nav.allowlist}`) }));
        const before = entry.queryByText(en.nav.waitingCount(3));

        say({ type: 'hello', connectionId: 1, contract: 1 });
        say({
            type: 'snapshot',
            topic: 'server.admission',
            data: {
                allowlist: { enabled: true, waiting: 3, approved: 41 },
                maintenance: { on: false, since: null, by: null, passes: 0 },
            },
        });
        const counted = entry.queryByText(en.nav.waitingCount(3));
        say({
            type: 'event',
            topic: 'server.admission',
            data: {
                allowlist: { enabled: false, waiting: 3, approved: 41 },
                maintenance: { on: false, since: null, by: null, passes: 0 },
            },
        });

        expect(before).toBeNull();
        expect(counted).not.toBeNull();
        expect(entry.queryByText(en.nav.waitingCount(3))).toBeNull();
    });

    it('should say on every page why the server is down, when it starts again, and lead to the crash', async () => {
        const { findByRole, getByRole, queryByRole, say } = shell({ ...OWNER, permissions: '1fff' }, '/logs');
        await findByRole('heading', { name: 'Logs' });
        const bar = within(getByRole('banner'));
        const see = { name: en.alerts.see('crash', true) };

        say({ type: 'hello', connectionId: 1, contract: 1 });
        say({ type: 'snapshot', topic: 'server.status', data: STATUS });
        const running = document.title;
        const quiet = queryByRole('link', see);

        // The state comes before the record of the crash, which says more.
        const down = {
            ...STATUS,
            state: 'crashed',
            cause: { kind: 'exited', description: 'exit code 0xC0000005' },
            since: CRASH_ALERT.at,
            startedAt: null,
            restartAt: new Date(Date.now() + 15_900).toISOString(),
        } satisfies ServerStatus;
        say({ type: 'event', topic: 'server.status', data: down });
        bar.getByText(en.server_state.exited('exit code 0xC0000005'));
        bar.getByText(en.server_state.restartIn('15 s'));
        say({
            type: 'snapshot',
            topic: 'server.alerts',
            data: { alerts: [CRASH_ALERT], since: '2026-10-28T14:20:00Z' },
        });
        expect(bar.getByText('citizen-scripting-lua.dll')).not.toBeNull();
        expect(getByRole('link', see).getAttribute('href')).toBe('/diagnostics?crash=2');
        const crashed = document.title;

        const again = { ...down, state: 'starting', cause: { kind: 'recovery' }, restartAt: null } as const;
        say({ type: 'event', topic: 'server.status', data: again });
        expect(getByRole('link', see)).not.toBeNull();
        expect(document.title).toBe(crashed);

        say({ type: 'event', topic: 'server.status', data: STATUS });
        expect(queryByRole('link', see)).toBeNull();
        expect([running, crashed, document.title]).toEqual([
            `${en.nav.logs} · Los Santos`,
            `${en.alerts.crash} · Los Santos`,
            `${en.nav.logs} · Los Santos`,
        ]);
        expect(quiet).toBeNull();
        cleanup();
        expect(document.title).toBe(en.app.name);
    });

    it("should scroll the rail to the current page's entry when a short window hides it", async () => {
        // A rail 300 px tall whose current entry lies 52 px under its edge, and moves as it scrolls.
        vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
            if (this.matches('nav')) {
                return rect(100, 400);
            }
            const scrolled = this.closest('nav')?.scrollTop ?? 0;
            return this.getAttribute('aria-current') === 'page'
                ? rect(420 - scrolled, 452 - scrolled)
                : rect(0, 0);
        });

        const { findByRole, getByRole } = shell();
        await findByRole('heading', { name: 'Overview' });

        expect(getByRole('link', { name: en.nav.overview }).getAttribute('aria-current')).toBe('page');
        expect(getByRole('navigation', { name: en.nav.sections }).scrollTop).toBe(60);
        vi.restoreAllMocks();
    });

    it('should keep the Debug pages folded under one line until it is opened, and remember that', async () => {
        const every = Object.values(Permission).reduce((mask, permission) => mask | permission, 0n);
        const me = { ...OWNER, permissions: formatPermissions(every) };
        const first = shell(me);
        await first.findByRole('heading', { name: 'Overview' });
        const nav = within(first.getByRole('navigation', { name: en.nav.sections }));
        const fold = nav.getByRole('button', { name: en.nav.groupDebug });

        expect(fold.getAttribute('aria-expanded')).toBe('false');
        expect(nav.queryByRole('link', { name: en.nav.debugEvents })).toBeNull();
        fireEvent.click(fold);

        expect(fold.getAttribute('aria-expanded')).toBe('true');
        expect(
            [en.nav.debugEvents, en.nav.debugBags, en.nav.debugHttp].map((name) =>
                nav.getByRole('link', { name }).getAttribute('href'),
            ),
        ).toEqual(['/debug/events', '/debug/state-bags', '/debug/http']);
        cleanup();

        // The same browser, later: it was left open.
        const again = shell(me);
        await again.findByRole('heading', { name: 'Overview' });
        expect(again.getByRole('link', { name: en.nav.debugEvents })).not.toBeNull();
        fireEvent.click(again.getByRole('button', { name: en.nav.groupDebug }));
        expect(again.queryByRole('link', { name: en.nav.debugEvents })).toBeNull();
        cleanup();

        // An account without the diagnostics permission has no Debug group at all.
        const without = shell({ ...OWNER, id: 2, isOwner: false, permissions: '1' });
        await without.findByRole('heading', { name: 'Overview' });
        expect(without.queryByRole('button', { name: en.nav.groupDebug })).toBeNull();
    });

    it('should keep the documentation and the settings at the foot of the rail, for every account', async () => {
        const { findByRole, getByRole } = shell({
            ...OWNER,
            id: 2,
            username: 'grace',
            isOwner: false,
            permissions: '1',
        });
        await findByRole('heading', { name: 'Overview' });

        const rail = within(getByRole('complementary', { name: en.nav.label }));
        const settings = rail.getByRole('link', { name: en.nav.settings });
        expect(settings.getAttribute('href')).toBe('/settings');
        const docs = rail.getByRole('link', { name: en.nav.docs });
        expect(docs.getAttribute('href')).toBe('/docs');
        expect(docs.compareDocumentPosition(settings) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
        expect(
            within(getByRole('navigation', { name: en.nav.sections })).queryByRole('link', {
                name: en.nav.docs,
            }),
        ).toBeNull();
        expect(
            within(getByRole('navigation', { name: en.nav.sections })).queryByRole('link', {
                name: en.nav.settings,
            }),
        ).toBeNull();
    });
});
