import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, fireEvent, render, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import type { ReactNode } from 'react';

import type { LaunchReadiness } from '../api/generated/LaunchReadiness';
import type { ScheduleStatus } from '../api/generated/ScheduleStatus';
import type { ServerState } from '../api/generated/ServerState';
import type { ServerStatus } from '../api/generated/ServerStatus';
import { MeContext } from '../auth/me';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { LiveContext } from '../live/context';
import { Realtime, type SocketEvents } from '../live/realtime';
import { ScheduleProvider } from '../schedule/context';
import { ServerStatusProvider } from '../server/context';
import { PHONE } from '../lib/useMedia';
import { ServerControls } from './ServerControls';

// The restart planner links to the Restarts page; no router runs here.
vi.mock('@tanstack/react-router', () => ({
    Link: ({ children, to }: { children: ReactNode; to: string }) => <a href={to}>{children}</a>,
}));

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

const status = (state: ServerState, launch: LaunchReadiness = 'ready'): ServerStatus => ({
    state,
    cause: null,
    since: '2026-10-28T14:00:00Z',
    startedAt: null,
    generation: 1,
    problems: [],
    build: null,
    players: null,
    restartAt: null,
    launch,
    name: null,
    port: null,
    start: null,
    stopHolders: [],
    stop: null,
});

/**
 * Dashboard and server control, with them the permission to send announcements, and the dashboard
 * alone.
 */
const OPERATOR = '9';
const ANNOUNCER = '40000009';
const VIEWER = '1';

/** A stop that began 14 s ago and waits 46 s more, at most, for `holding`. */
const held = (holding: string[]): Partial<ServerStatus> => ({
    stop: {
        since: new Date(Date.now() - 14_000).toISOString(),
        limitAt: new Date(Date.now() + 46_500).toISOString(),
        holding,
        released: [],
    },
});

/**
 * The controls of an operator who may start and stop FXServer, in `state`; `permissions` changes
 * who looks at them, `more` the status they open on.
 */
const controls = async (
    state: ServerState,
    launch?: LaunchReadiness,
    permissions = OPERATOR,
    more: Partial<ServerStatus> = {},
) => {
    let socket: SocketEvents | undefined;
    const live = new Realtime({
        ticket: async () => 'ticket',
        connect: (_, events) => {
            socket = events;
            return { send: () => {}, close: () => {} };
        },
        refetch: () => {},
    });
    const view = render(
        <QueryClientProvider client={new QueryClient()}>
            <I18nProvider>
                <MeContext
                    value={{
                        id: 2,
                        username: 'kenji',
                        isOwner: false,
                        permissions,
                        mustChangePassword: false,
                        twoFactor: false,
                        mustSetUpTwoFactor: false,
                        discord: false,
                    }}
                >
                    <LiveContext value={live}>
                        <ServerStatusProvider>
                            <ScheduleProvider>
                                <ServerControls />
                            </ScheduleProvider>
                        </ServerStatusProvider>
                    </LiveContext>
                </MeContext>
            </I18nProvider>
        </QueryClientProvider>,
    );
    live.start();
    await settle();
    act(() => {
        socket?.message(JSON.stringify({ type: 'hello', connectionId: 1, contract: 1 }));
        socket?.message(
            JSON.stringify({
                type: 'snapshot',
                topic: 'server.status',
                data: { ...status(state, launch), ...more },
            }),
        );
    });
    const changeTo = (next: ServerState) =>
        act(() =>
            socket?.message(JSON.stringify({ type: 'event', topic: 'server.status', data: status(next) })),
        );
    const schedule = (data: ScheduleStatus) =>
        act(() => socket?.message(JSON.stringify({ type: 'snapshot', topic: 'server.schedule', data })));
    return { ...view, live, state: changeTo, schedule };
};

const NO_RESTART: ScheduleStatus = {
    settings: {
        enabled: false,
        mode: 'fixedTimes',
        times: [],
        intervalMinutes: 360,
        timeZone: null,
        warnings: [5, 1],
        skipAfterStart: 0,
        skipWhenEmpty: false,
        memoryLimitMb: 0,
    },
    version: null,
    zone: 'UTC',
    next: null,
    upcoming: [],
    oneOff: null,
};

describe('ServerControls', () => {
    beforeAll(() => {
        // jsdom has the element but not its modal methods.
        HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
            this.open = true;
        };
        HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
            this.open = false;
        };
        HTMLElement.prototype.hidePopover ??= () => {};
    });

    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('should name the resources a stop waits for and let whoever controls the server quit now', async () => {
        const fetch = vi.fn(async () => new Response(null, { status: 204 }));
        vi.stubGlobal('fetch', fetch);
        const holding = ['esx_vehicleshop', 'qb-inventory'];
        const { getByRole, getByText, queryByRole, live, state } = await controls(
            'stopping',
            'ready',
            OPERATOR,
            held(holding),
        );

        expect(getByText(new RegExp(`^${en.controls.waiting(holding)} `)).textContent).toBe(
            `${en.controls.waiting(holding)} ${en.controls.quitsIn('46 s')}`,
        );
        fireEvent.click(getByRole('button', { name: en.controls.quitNow }));
        const dialog = getByRole('alertdialog', { name: en.controls.quitNowTitle });
        expect(dialog.textContent).toContain(en.controls.quitNowBody(holding));
        fireEvent.click(
            [...dialog.querySelectorAll('button')].find(
                (button) => button.textContent === en.controls.quitNow,
            ) as HTMLButtonElement,
        );

        await waitFor(() => expect(fetch).toHaveBeenCalledTimes(1));
        const [url, init] = fetch.mock.calls[0] as unknown as [string, RequestInit];
        expect([url, init.method]).toEqual(['/api/servers/default/stop/now', 'POST']);
        // Once FXServer has quit, nothing of the wait is left.
        state('stopped');
        expect(queryByRole('button', { name: en.controls.quitNow })).toBeNull();
        live.stop();
    });

    it('should show the wait without its way out to an account that cannot stop the server', async () => {
        const { getByText, queryByRole, live } = await controls(
            'stopping',
            'ready',
            VIEWER,
            held(['qb-inventory']),
        );

        expect(getByText(new RegExp(`^${en.controls.waiting(['qb-inventory'])} `))).not.toBeNull();
        expect(queryByRole('button', { name: en.controls.quitNow })).toBeNull();
        live.stop();
    });

    it('should say nothing of a wait once every resource released the stop', async () => {
        const { queryByText, queryByRole, live } = await controls('stopping', 'ready', OPERATOR, {
            stop: {
                since: new Date(Date.now() - 2_000).toISOString(),
                limitAt: new Date(Date.now() + 58_000).toISOString(),
                holding: [],
                released: [{ resource: 'qb-inventory', afterMs: 1800 }],
            },
        });

        expect(queryByText(/release the stop/)).toBeNull();
        expect(queryByRole('button', { name: en.controls.quitNow })).toBeNull();
        live.stop();
    });

    it('should tell who holds the stop before a stop or a restart is confirmed', async () => {
        const holders = ['qb-inventory'];
        const { getByRole, getByText, live } = await controls('online', 'ready', OPERATOR, {
            stopHolders: holders,
        });

        fireEvent.click(getByRole('button', { name: en.controls.restart }));

        expect(getByRole('alertdialog', { name: en.controls.restartTitle })).not.toBeNull();
        expect(getByText(en.controls.heldBy(holders))).not.toBeNull();
        live.stop();
    });

    it('should say why the wait was not skipped', async () => {
        vi.stubGlobal(
            'fetch',
            vi.fn(async () => Response.json({ code: 'stop_not_held' }, { status: 409 })),
        );
        const { getByRole, findByRole, live } = await controls(
            'stopping',
            'ready',
            OPERATOR,
            held(['qb-inventory']),
        );

        fireEvent.click(getByRole('button', { name: en.controls.quitNow }));
        const dialog = getByRole('alertdialog', { name: en.controls.quitNowTitle });
        fireEvent.click(
            [...dialog.querySelectorAll('button')].find(
                (button) => button.textContent === en.controls.quitNow,
            ) as HTMLButtonElement,
        );

        expect((await findByRole('alert')).textContent).toBe(
            en.controls.failed(en.controls.quitNow, en.errors.stop_not_held),
        );
        live.stop();
    });

    it('should offer Restart while the server runs, and Start in its place while it does not', async () => {
        const { queryByRole, live, state } = await controls('online');
        const offered = () =>
            [en.controls.start, en.controls.restart, en.controls.stop].filter(
                (name) => queryByRole('button', { name }) !== null,
            );
        const running = offered();

        state('stopped');

        expect(running).toEqual([en.controls.restart, en.controls.stop]);
        expect(offered()).toEqual([en.controls.start, en.controls.stop]);
        live.stop();
    });

    it('should say why a control does nothing once it is pressed', async () => {
        const { getByRole, getByText, live } = await controls('stopped');

        fireEvent.click(getByRole('button', { name: en.controls.stop }));

        expect(getByText(en.controls.unavailable(en.controls.stop, en.controls.notRunning))).not.toBeNull();
        live.stop();
    });

    it('should say Start waits for a build while none is selected, before and once it is pressed', async () => {
        const { getByRole, getByText, live } = await controls('stopped', 'noBuild');
        const start = getByRole('button', { name: en.controls.start });

        expect(start.getAttribute('title')).toBe(en.controls.noBuild);
        fireEvent.click(start);

        expect(getByText(en.controls.unavailable(en.controls.start, en.controls.noBuild))).not.toBeNull();
        live.stop();
    });

    it('should drop why a control did nothing once the state it was pressed in is gone', async () => {
        const { getByRole, queryByText, live, state } = await controls('stopped');
        fireEvent.click(getByRole('button', { name: en.controls.stop }));

        state('starting');

        expect(queryByText(en.controls.unavailable(en.controls.stop, en.controls.notRunning))).toBeNull();
        live.stop();
    });

    it('should not bring back why a control did nothing when the server returns to that state', async () => {
        const { getByRole, queryByText, live, state } = await controls('stopped');
        fireEvent.click(getByRole('button', { name: en.controls.stop }));

        state('starting');
        state('online');
        state('stopped');

        expect(queryByText(en.controls.unavailable(en.controls.stop, en.controls.notRunning))).toBeNull();
        live.stop();
    });

    it('should hold what reaches every player in a menu, while the server runs, by permission', async () => {
        const operator = await controls('online');
        const items = (view: typeof operator) =>
            view.queryAllByRole('menuitem', { hidden: true }).map((item) => item.textContent);
        const kickOnly = items(operator);
        operator.state('stopped');
        const stopped = operator.queryByRole('button', { name: en.moderation.more });
        operator.live.stop();
        cleanup();

        const announcer = await controls('online', undefined, ANNOUNCER);

        expect(kickOnly).toEqual([en.moderation.kickAll.menu]);
        expect(stopped).toBeNull();
        expect(items(announcer)).toEqual([en.moderation.announce.menu, en.moderation.kickAll.menu]);
        announcer.live.stop();
    });

    it('should hold every action in one menu on a phone, under the build and the next restart', async () => {
        vi.stubGlobal('matchMedia', (query: string) => ({
            matches: query === PHONE,
            addEventListener: () => {},
            removeEventListener: () => {},
        }));
        const phone = await controls('online');
        const menu = phone.getByRole('menu', { name: en.controls.label, hidden: true });

        expect(phone.queryByRole('button', { name: en.controls.restart })).toBeNull();
        expect(phone.getByRole('button', { name: en.controls.label }).textContent).toBe(en.controls.actions);
        expect(
            within(menu)
                .getAllByRole('menuitem', { hidden: true })
                .map((item) => item.textContent),
        ).toEqual([en.controls.restart, en.controls.stop, en.moderation.kickAll.menu]);
        expect(phone.getByText(en.status.build)).not.toBeNull();
        fireEvent.click(within(menu).getByRole('menuitem', { name: en.controls.stop, hidden: true }));
        expect(phone.getByRole('alertdialog', { name: en.controls.stopTitle })).not.toBeNull();
        phone.live.stop();
    });

    it('should plan a restart from the menu on a phone, for the accounts that may', async () => {
        vi.stubGlobal('matchMedia', (query: string) => ({
            matches: query === PHONE,
            addEventListener: () => {},
            removeEventListener: () => {},
        }));
        const viewer = await controls('online', undefined, VIEWER);
        viewer.schedule(NO_RESTART);
        const item = { name: en.schedule.planner.menu, hidden: true };
        const withheld = viewer.queryByRole('menuitem', item);
        viewer.live.stop();
        cleanup();

        const phone = await controls('online');
        phone.schedule(NO_RESTART);
        fireEvent.click(phone.getByRole('menuitem', item));
        const dialog = within(phone.getByRole('dialog', { name: en.schedule.planner.title }));

        expect(withheld).toBeNull();
        expect(dialog.getByRole('button', { name: '5 min' })).not.toBeNull();
        phone.live.stop();
    });

    it('should offer to restart in a few minutes instead of now, before a restart but not a stop', async () => {
        const { getByRole, queryByRole, schedule, live } = await controls('online');
        schedule(NO_RESTART);
        const later = { name: en.controls.restartLater };
        fireEvent.click(getByRole('button', { name: en.controls.stop }));
        const beforeStop = queryByRole('button', later);
        fireEvent.click(getByRole('button', { name: en.common.cancel }));

        fireEvent.click(getByRole('button', { name: en.controls.restart }));
        fireEvent.click(getByRole('button', later));

        expect(beforeStop).toBeNull();
        expect(queryByRole('alertdialog')).toBeNull();
        expect(getByRole('dialog', { name: en.schedule.planner.title })).not.toBeNull();
        live.stop();
    });

    it('should kick everyone for a reason, after saying how many are connected, then how many were', async () => {
        const fetch = vi.fn(async (_input: RequestInfo | URL, _init?: RequestInit) =>
            Response.json({ players: 3 }),
        );
        vi.stubGlobal('fetch', fetch);
        const { getByRole, getByText, live } = await controls('online');

        fireEvent.click(getByRole('menuitem', { name: en.moderation.kickAll.menu, hidden: true }));
        const dialog = within(getByRole('alertdialog', { name: en.moderation.kickAll.title }));
        const lead = dialog.getByText(en.moderation.kickAll.lead(0));
        fireEvent.change(dialog.getByLabelText(en.moderation.kickAll.reason), {
            target: { value: ' Maintenance ' },
        });
        fireEvent.click(dialog.getByRole('button', { name: en.moderation.kickAll.submit }));
        await settle();
        await settle();

        expect(lead).not.toBeNull();
        const [input, init] = fetch.mock.calls[0] ?? [];
        expect(new URL(String(input), 'http://localhost').pathname).toBe('/api/servers/default/kicks/all');
        expect(init?.body).toBe(JSON.stringify({ reason: 'Maintenance' }));
        expect(getByText(en.moderation.kickAll.done(3))).not.toBeNull();
        live.stop();
    });

    it('should offer to keep a crashed server stopped rather than warn of a shutdown', async () => {
        const { getByRole, queryByText, live } = await controls('crashed');

        fireEvent.click(getByRole('button', { name: en.controls.stop }));

        expect(getByRole('alertdialog', { name: en.controls.keepStoppedTitle })).not.toBeNull();
        expect(queryByText(en.controls.noticeFirst)).toBeNull();
        live.stop();
    });
});
