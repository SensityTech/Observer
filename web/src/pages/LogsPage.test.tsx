import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import {
    createMemoryHistory,
    createRootRoute,
    createRoute,
    createRouter,
    Outlet,
    RouterProvider,
} from '@tanstack/react-router';
import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { LogAlerts } from '../api/generated/LogAlerts';
import type { LogBatch } from '../api/generated/LogBatch';
import type { LogChannels } from '../api/generated/LogChannels';
import type { LogLine } from '../api/generated/LogLine';
import type { LogSearch } from '../api/generated/LogSearch';
import type { LogSearches } from '../api/generated/LogSearches';
import type { Me } from '../api/generated/Me';
import { Permission } from '../api/generated/Permission';
import { MeContext } from '../auth/me';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { LiveContext } from '../live/context';
import { LogAlertsProvider } from '../logs/alerts';
import { Realtime, type SocketEvents } from '../live/realtime';
import { parseLogsSearch } from '../logs/search';
import { DEFAULT_SERVER, setCurrentPlace, setCurrentServer } from '../servers/current';
import { LogsPage } from './LogsPage';

const PATH = '/api/servers/default/logs';
const ON_NODE = '/nodes/paris';
const words = en.logs;
const ADA = 'license:0123456789abcdef0123456789abcdef01234567';

const me = (permissions: bigint): Me => ({
    id: 2,
    username: 'grace',
    isOwner: false,
    permissions: permissions.toString(16),
    mustChangePassword: false,
    twoFactor: false,
    mustSetUpTwoFactor: false,
    discord: false,
});
const READER = me(Permission.LogsView | Permission.PlayersView);

const at = (secondsAgo: number) => new Date(Date.now() - secondsAgo * 1000).toISOString();

const line = (id: number, changes: Partial<LogLine> = {}): LogLine => ({
    id,
    at: at(60 - id),
    channel: 'bank',
    event: null,
    text: `Line ${String(id)}`,
    fields: [],
    level: 'info',
    player: null,
    target: null,
    actor: null,
    resource: 'sensity',
    private: false,
    ...changes,
});

const DEPOSIT = line(3, {
    text: 'Deposit',
    fields: [{ key: 'Amount', value: '$500' }],
    player: { license: ADA, name: 'Ada Kovač', serverId: 12, profile: 41, label: null },
});
const JOINED = line(2, {
    channel: 'observer.connections',
    event: { kind: 'joined' },
    text: '',
    player: { license: ADA, name: 'Ada Kovač', serverId: 12, profile: 41, label: null },
    resource: null,
});
const BANNED = line(1, {
    channel: 'observer.bans',
    event: { kind: 'audit', action: 'player_banned', outcome: 'success' },
    text: '',
    fields: [{ key: 'reason', value: 'Money exploit' }],
    player: { license: 'license:ff', name: 'Rex Halden', serverId: 18, profile: null, label: null },
    actor: 'ada',
    resource: null,
});

const CHANNELS: LogChannels = {
    channels: [
        { name: 'observer.connections', observer: true, private: false, lines: 1, lastAt: at(10) },
        { name: 'observer.bans', observer: true, private: false, lines: 1, lastAt: at(10) },
        { name: 'bank', observer: false, private: false, lines: 2408, lastAt: at(5) },
        { name: 'admin', observer: false, private: true, lines: 9, lastAt: at(5) },
    ],
};

const TEAM_VIEW: LogSearch = {
    id: 4,
    name: 'Team view',
    view: { channel: 'bank', level: 'error' },
    shared: true,
    by: 'ada',
    mine: false,
    createdAt: at(100),
};

const json = (body: unknown, status = 200) => Response.json(body, { status });

const api = (lines: LogLine[] = [DEPOSIT, JOINED, BANNED], searches: LogSearches = { searches: [] }) =>
    vi.fn(async (input: string, init?: RequestInit) => {
        const url = new URL(String(input).replace(ON_NODE, ''), 'http://localhost');
        if (url.pathname === `${PATH}/channels`) {
            return json(CHANNELS);
        }
        if (url.pathname === `${PATH}/searches`) {
            if (init?.method === 'POST') {
                return json(
                    { ...JSON.parse(String(init.body)), id: 9, by: 'grace', mine: true, createdAt: at(0) },
                    201,
                );
            }
            return json(searches);
        }
        if (url.pathname === PATH) {
            return json({ lines, next: null });
        }
        return json({ code: 'not_found', params: {} }, 404);
    });

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

/** The page at `address`, for `who`; `say` speaks as one of the two topics. */
const open = async (who: Me, fetch = api(), address = '/logs') => {
    vi.stubGlobal('fetch', fetch);
    let socket: SocketEvents | undefined;
    const sent: string[] = [];
    const realtime = new Realtime({
        ticket: async () => 'ticket',
        connect: (_, events) => {
            socket = events;
            return { send: (text: string) => sent.push(text), close: () => {} };
        },
        refetch: () => {},
    });
    const root = createRootRoute({
        component: () => (
            <LogAlertsProvider>
                <Outlet />
            </LogAlertsProvider>
        ),
    });
    const router = createRouter({
        routeTree: root.addChildren([
            createRoute({
                getParentRoute: () => root,
                path: '/logs',
                validateSearch: parseLogsSearch,
                component: LogsPage,
            }),
            createRoute({ getParentRoute: () => root, path: '/players/$id', component: () => null }),
            createRoute({ getParentRoute: () => root, path: '/docs', component: () => null }),
        ]),
        history: createMemoryHistory({ initialEntries: [address] }),
    });
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
        <I18nProvider>
            <QueryClientProvider client={client}>
                <LiveContext value={realtime}>
                    <MeContext value={who}>
                        <RouterProvider router={router} />
                    </MeContext>
                </LiveContext>
            </QueryClientProvider>
        </I18nProvider>,
    );
    realtime.start();
    await settle();
    act(() => socket?.message(JSON.stringify({ type: 'hello', connectionId: 1, contract: 1 })));
    await settle();
    const say = (
        topic: 'server.logs' | 'server.logs.private' | 'server.logs.alerts',
        data: LogBatch | LogAlerts,
    ) => act(() => socket?.message(JSON.stringify({ type: 'event', topic, data })));
    return { fetch, router, say, sent };
};

const items = () => screen.getAllByRole('listitem').filter((item) => item.querySelector('time') !== null);
const asked = (fetch: ReturnType<typeof api>) =>
    fetch.mock.calls
        .map(([input]) => new URL(String(input), 'http://localhost'))
        .filter((url) => url.pathname === PATH)
        .map((url) => url.searchParams);

describe('LogsPage', () => {
    beforeEach(() => {
        vi.stubGlobal('scrollTo', () => {});
        HTMLElement.prototype.hidePopover ??= () => {};
        HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
            this.open = true;
        };
        HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
            this.open = false;
        };
    });

    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
        setCurrentServer(DEFAULT_SERVER);
    });

    it("should show each line with its channel, its words, its player and its fields, Observer's in sentences", async () => {
        await open(READER);

        const [deposit, joined, banned] = items();
        expect(deposit?.textContent).toContain('#bank');
        expect(deposit?.textContent).toContain('Deposit');
        expect(deposit?.textContent).toContain('Ada Kovač');
        expect(deposit?.textContent).toContain('Amount$500');
        expect(deposit?.textContent).toContain(words.resource('sensity'));
        expect(joined?.textContent).toContain(`${words.channelNames['observer.connections']}`);
        expect(joined?.textContent).toContain(words.events.joined);
        expect(banned?.textContent).toContain(`ada${words.verbs.player_banned ?? ''}`);
        expect(banned?.textContent).toContain(`${words.fieldNames.reason ?? ''}Money exploit`);
        expect(screen.getByText(words.live)).toBeTruthy();
    });

    it('should say a level in a word, and name the target with what each player is to the line', async () => {
        const kill = line(4, {
            channel: 'deaths',
            text: 'Killed',
            level: 'warning',
            player: { license: ADA, name: 'Ada Kovač', serverId: 12, profile: 41, label: 'Killer' },
            target: { license: 'license:ff', name: 'Rex Halden', serverId: 18, profile: null, label: null },
        });
        await open(READER, api([kill]));

        const row = screen.getByText('Killed').closest('li');
        expect(row).not.toBeNull();
        const shown = within(row as HTMLElement);
        expect(shown.getByText(words.levels.warning)).toBeTruthy();
        expect(shown.getByText('Killer')).toBeTruthy();
        expect(shown.getByText(words.target)).toBeTruthy();
        expect(shown.getByText('Rex Halden')).toBeTruthy();
    });

    it('should list the alerts that came, and open the lines a rule matched', async () => {
        const { router, say, sent } = await open(READER);
        expect(sent.some((text) => text.includes('server.logs.alerts'))).toBe(true);

        say('server.logs.alerts', {
            alerts: [
                {
                    rule: 2,
                    name: 'Aimbot',
                    search: 'aimbot',
                    level: 'warning',
                    count: 3,
                    line: line(8, { channel: 'anticheat', text: 'Aimbot suspected', level: 'warning' }),
                },
            ],
        });
        await settle();

        const alerts = within(screen.getByRole('region', { name: words.alerts.title }));
        expect(alerts.getByText('Aimbot')).toBeTruthy();
        expect(alerts.getByText(/3 lines/)).toBeTruthy();
        fireEvent.click(alerts.getByRole('button', { name: words.alerts.show('Aimbot') }));
        await settle();

        expect(router.state.location.search).toEqual({
            channel: 'anticheat',
            search: 'aimbot',
            level: 'warning',
        });
    });

    it('should offer the export only to an account that may export', async () => {
        await open(READER);
        expect(screen.queryByRole('button', { name: words.export.label })).toBeNull();
        cleanup();

        await open(me(Permission.LogsExport | Permission.LogsView));
        expect(screen.getByRole('button', { name: words.export.label })).toBeTruthy();
    });

    it('should open a saved search, and save the one shown', async () => {
        const fetch = api(undefined, { searches: [TEAM_VIEW] });
        const { router } = await open(READER, fetch);

        fireEvent.click(screen.getByRole('button', { name: /Team view/ }));
        await settle();
        expect(router.state.location.search).toEqual({ channel: 'bank', level: 'error' });
        expect(screen.queryByRole('button', { name: words.saved.remove('Team view') })).toBeNull();

        fireEvent.change(screen.getByLabelText(words.level), { target: { value: 'warning' } });
        await settle();
        fireEvent.click(screen.getByRole('button', { name: words.saved.save }));
        fireEvent.change(screen.getByLabelText(words.saved.name), { target: { value: 'Bank warnings' } });
        fireEvent.click(screen.getByRole('button', { name: words.saved.saveSubmit }));
        await settle();

        const posted = fetch.mock.calls.find(([, init]) => init?.method === 'POST');
        expect(JSON.parse(String(posted?.[1]?.body))).toEqual({
            name: 'Bank warnings',
            view: { channel: 'bank', level: 'warning' },
            shared: false,
        });
    });

    it("should show a node's shared searches and offer to save none, as a node keeps its own accounts' alone", async () => {
        setCurrentPlace({ node: 'paris', server: 'default' });
        await open(READER, api(undefined, { searches: [TEAM_VIEW] }), '/logs?channel=bank');
        expect(screen.getByRole('button', { name: /Team view/ })).toBeTruthy();
        expect(screen.queryByRole('button', { name: words.saved.save })).toBeNull();
        cleanup();

        await open(READER, api(), '/logs?channel=bank');
        expect(items()).toHaveLength(3);
        expect(screen.queryByText(words.saved.title)).toBeNull();
    });

    it('should narrow the lines to a level and keep it in the address', async () => {
        const { fetch, router } = await open(READER);

        fireEvent.change(screen.getByLabelText(words.level), { target: { value: 'error' } });
        await settle();

        expect(router.state.location.search).toEqual({ level: 'error' });
        expect(asked(fetch).at(-1)?.get('level')).toBe('error');
    });

    it("should word a staff action's details as the audit log does, never as the JSON they are kept in", async () => {
        const launch = line(4, {
            channel: 'observer.staff',
            event: { kind: 'audit', action: 'launch_settings_changed', outcome: 'success' },
            text: '',
            fields: [
                { key: 'autoStart', value: '{"after":true,"before":false}' },
                { key: 'cfgFile', value: 'true' },
                { key: 'target', value: '1440' },
                { key: 'minutes', value: '1440' },
            ],
            actor: 'ada',
            resource: null,
        });
        await open(READER, api([launch]));

        const [staff] = items();
        const audit = en.audit;
        expect(staff?.textContent).toContain(`${audit.detail.autoStart}${audit.no} → ${audit.yes}`);
        expect(staff?.textContent).toContain(`${audit.detail.cfgFile}${audit.changed}`);
        expect(staff?.textContent).toContain(`${words.fieldNames.target ?? ''}1440`);
        expect(staff?.textContent).toContain(`${audit.detail.minutes}1 day`);
        expect(staff?.textContent).not.toContain('"after"');
    });

    it('should list the channels, private ones marked, and narrow the lines to the one picked', async () => {
        const { fetch, router } = await open(READER);

        const nav = within(screen.getByRole('navigation', { name: words.channels }));
        expect(nav.getByText(words.channelNames['observer.bans'])).toBeTruthy();
        expect(nav.getByText(words.private)).toBeTruthy();
        fireEvent.click(nav.getByRole('button', { name: /^#?bank/ }));
        await settle();

        expect(router.state.location.search).toEqual({ channel: 'bank' });
        expect(asked(fetch).at(-1)?.get('channels')).toBe('bank');
        expect(asked(fetch).at(-1)?.get('from')).not.toBeNull();
    });

    it('should put new lines on top, and hold them while paused', async () => {
        const { say } = await open(READER);

        say('server.logs', { lines: [line(10, { text: 'Transfer' })] });
        expect(items()[0]?.textContent).toContain('Transfer');

        fireEvent.click(screen.getByRole('button', { name: words.pause }));
        say('server.logs', { lines: [line(11, { text: 'Withdrawal' }), line(12, { text: 'Loan' })] });
        expect(items()[0]?.textContent).toContain('Transfer');
        expect(screen.getByText(words.paused)).toBeTruthy();

        fireEvent.click(screen.getByRole('button', { name: words.newLines(2) }));
        expect(items()[0]?.textContent).toContain('Loan');
        expect(items()[1]?.textContent).toContain('Withdrawal');
        expect(screen.getByText(words.live)).toBeTruthy();
    });

    it("should count the lines of the channels not shown, and follow the private ones' topic only with its permission", async () => {
        const reader = await open(READER, api(), '/logs?channel=bank');
        reader.say('server.logs', { lines: [line(20, { channel: 'garage', text: 'Car stored' })] });

        expect(items().some((item) => item.textContent.includes('Car stored'))).toBe(false);
        expect(screen.getByText(words.unseen(1))).toBeTruthy();
        expect(reader.sent.some((text) => text.includes('server.logs.private'))).toBe(false);
        cleanup();

        const trusted = await open(me(Permission.LogsPrivate | Permission.LogsView));
        expect(trusted.sent.some((text) => text.includes('server.logs.private'))).toBe(true);
        trusted.say('server.logs.private', { lines: [line(30, { channel: 'admin', text: 'Gave money' })] });
        expect(items()[0]?.textContent).toContain('Gave money');
    });

    it('should search through the database and stop following new lines meanwhile', async () => {
        const { fetch, router, say } = await open(READER);

        const field = screen.getByRole('searchbox', { name: words.search });
        fireEvent.change(field, { target: { value: 'ada 500' } });
        fireEvent.submit(field);
        await settle();

        expect(router.state.location.search).toEqual({ search: 'ada 500' });
        expect(asked(fetch).at(-1)?.get('search')).toBe('ada 500');
        expect(screen.getByText(words.notLive)).toBeTruthy();
        expect(screen.queryByRole('button', { name: words.pause })).toBeNull();
        say('server.logs', { lines: [line(40, { text: 'Not a match' })] });
        expect(items().some((item) => item.textContent.includes('Not a match'))).toBe(false);
    });

    it("should narrow the lines to a line's player, and open their profile", async () => {
        const { fetch, router } = await open(READER);

        const [deposit] = items();
        fireEvent.click(
            within(deposit as HTMLElement).getByRole('menuitem', { name: words.playerPick, hidden: true }),
        );
        await settle();

        expect(router.state.location.search).toEqual({ player: ADA });
        expect(asked(fetch).at(-1)?.get('player')).toBe(ADA);
        expect(screen.getByRole('button', { name: words.clearPlayer('Ada Kovač') })).toBeTruthy();

        const [again] = items();
        fireEvent.click(
            within(again as HTMLElement).getByRole('menuitem', {
                name: en.moderation.openProfile,
                hidden: true,
            }),
        );
        await settle();
        expect(router.state.location.pathname).toBe('/players/41');
    });

    it('should say how a resource writes its first line while there is none', async () => {
        await open(READER, api([]));

        expect(screen.getByText(words.emptyTitle)).toBeTruthy();
        expect(screen.getByText(/exports\[bridge\]:log\('bank'/)).toBeTruthy();
    });
});
