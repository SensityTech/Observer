import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, fireEvent, render, waitFor, within } from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import type { ScheduleStatus } from '../api/generated/ScheduleStatus';
import type { ServerState } from '../api/generated/ServerState';
import { MeContext } from '../auth/me';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { LiveContext } from '../live/context';
import { Realtime, type SocketEvents } from '../live/realtime';
import { ServerStatusProvider } from '../server/context';
import { StatusBar } from '../shell/StatusBar';
import { ScheduleProvider } from './context';

// The planner links to the Restarts page; no router runs here.
vi.mock('@tanstack/react-router', () => ({
    Link: ({ children, to }: { children: ReactNode; to: string }) => <a href={to}>{children}</a>,
}));

const words = en.schedule.planner;

// Wednesday 28 October 2026, 23:00 in Paris: 04:00 there is tomorrow.
const NOW = Date.parse('2026-10-28T22:00:00Z');
const FOUR = '2026-10-29T03:00:00Z';
const WHEN = '29 Oct 04:00';

const SCHEDULE: ScheduleStatus = {
    settings: {
        enabled: true,
        mode: 'fixedTimes',
        times: ['04:00', '16:00'],
        intervalMinutes: 360,
        timeZone: 'Europe/Paris',
        warnings: [5, 3, 1],
        skipAfterStart: 120,
        skipWhenEmpty: false,
        memoryLimitMb: 0,
    },
    version: 4,
    zone: 'Europe/Paris',
    next: { at: FOUR, source: 'schedule', by: null, delayedFrom: null },
    upcoming: [
        { at: FOUR, time: '04:00', skipped: null, delayed: null },
        { at: '2026-10-29T15:00:00Z', time: '16:00', skipped: null, delayed: null },
    ],
    oneOff: null,
};

const SOON = '2026-10-28T22:05:00Z';
const next: ScheduleStatus['next'] = { at: SOON, source: 'oneOff', by: 'kenji', delayedFrom: null };

const WHY = 'Garage update';

/** 23:05 planned in place of 04:00. */
const INSTEAD: ScheduleStatus = {
    ...SCHEDULE,
    next,
    upcoming: SCHEDULE.upcoming.map((occurrence) =>
        occurrence.at === FOUR ? { ...occurrence, skipped: { kind: 'manual', by: 'kenji' } } : occurrence,
    ),
    oneOff: { at: SOON, by: 'kenji', memory: null, replaces: FOUR, message: null },
};
const EXPLAINED: ScheduleStatus = { ...INSTEAD, oneOff: { ...INSTEAD.oneOff!, message: WHY } };

const STATUS = {
    state: 'online',
    cause: null,
    since: '2026-10-28T20:00:00Z',
    startedAt: '2026-10-28T20:00:00Z',
    generation: 1,
    problems: [],
    build: 35245,
    players: null,
    restartAt: null,
    launch: 'ready',
    start: null,
    stopHolders: [],
    stop: null,
};

const BOTH = '19';
const RESTARTS_ONLY = '9';
const PLANS_ONLY = '11';

/** The planner, open from the status card, for an account holding `permissions`. */
const planner = async (permissions: string, schedule = SCHEDULE, state: ServerState = 'online') => {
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
        <QueryClientProvider client={new QueryClient({ defaultOptions: { mutations: { retry: false } } })}>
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
                                <StatusBar />
                            </ScheduleProvider>
                        </ServerStatusProvider>
                    </LiveContext>
                </MeContext>
            </I18nProvider>
        </QueryClientProvider>,
    );
    live.start();
    await act(() => new Promise((resolve) => setTimeout(resolve, 0)));
    const say = (message: unknown) => act(() => socket?.message(JSON.stringify(message)));
    say({ type: 'hello', connectionId: 1, contract: 1 });
    say({
        type: 'snapshot',
        topic: 'server.status',
        data: {
            ...STATUS,
            state,
        },
    });
    say({ type: 'snapshot', topic: 'server.schedule', data: schedule });

    const panel = view.getByLabelText(words.title);
    // jsdom opens no popover: the attribute and the events of an open one stand for it.
    const toggle = (newState: 'open' | 'closed') =>
        act(() => {
            panel.toggleAttribute('open', newState === 'open');
            for (const type of ['beforetoggle', 'toggle']) {
                panel.dispatchEvent(Object.assign(new Event(type), { newState }));
            }
        });
    toggle('open');
    const press = (name: string) => fireEvent.click(within(panel).getByRole('button', { name }));
    const explain = (value: string) =>
        fireEvent.change(within(panel).getByLabelText(en.schedule.reason), { target: { value } });
    const publish = (data: ScheduleStatus) => say({ type: 'event', topic: 'server.schedule', data });
    return { ...view, live, panel, open: within(panel), press, explain, publish, say, toggle };
};

/** Observer's answer to every call, and what was sent it. */
const answering = (answer: () => Response) => {
    const fetch = vi.fn(async (_input: RequestInfo | URL, _init?: RequestInit) => answer());
    vi.stubGlobal('fetch', fetch);
    return () =>
        fetch.mock.calls.map(([input, init]) => [
            init?.method,
            new URL(String(input), 'http://localhost').pathname.replace('/api/servers/default/schedule', ''),
            ...(init?.body === undefined ? [] : [JSON.parse(String(init.body))]),
        ]);
};

describe('the restart planner', () => {
    beforeAll(() => {
        // jsdom has the elements but neither the dialog's modal methods nor the popover's.
        HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
            this.open = true;
        };
        HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
            this.open = false;
        };
        HTMLElement.prototype.hidePopover ??= () => {};
    });

    beforeEach(() => {
        vi.useFakeTimers({ now: NOW, toFake: ['Date'] });
    });

    afterEach(() => {
        cleanup();
        vi.useRealTimers();
        vi.unstubAllGlobals();
    });

    it('should restart in five minutes in place of the next restart, in one press', async () => {
        const sent = answering(() => Response.json(INSTEAD));
        const { open, press, live } = await planner(BOTH);
        expect(open.getByRole('switch', { name: words.instead })).toHaveProperty('checked', true);
        expect(open.getByText(words.insteadAbout(WHEN))).not.toBeNull();

        press('5 min');

        await waitFor(() => expect(open.getByRole('status').textContent).toBe(en.schedule.planned('23:05')));
        expect(sent()).toEqual([['PUT', '/once', { inMinutes: 5, replaceNext: true }]]);
        live.stop();
    });

    it('should leave the next restart as it is once told to', async () => {
        const sent = answering(() => Response.json(SCHEDULE));
        const { open, press, live } = await planner(BOTH);

        fireEvent.click(open.getByRole('switch', { name: words.instead }));
        expect(open.getByText(words.standings.before(WHEN))).not.toBeNull();
        press('10 min');

        await waitFor(() =>
            expect(sent()).toEqual([['PUT', '/once', { inMinutes: 10, replaceNext: false }]]),
        );
        live.stop();
    });

    it('should not offer to change the schedule to an account that may only restart', async () => {
        const sent = answering(() => Response.json(SCHEDULE));
        const { open, press, live } = await planner(RESTARTS_ONLY);
        expect(open.queryByRole('switch')).toBeNull();
        expect(open.queryByRole('button', { name: en.schedule.skip })).toBeNull();
        expect(open.getByText(words.beforeUnlessSoon(WHEN, '2h'))).not.toBeNull();

        press('5 min');

        await waitFor(() => expect(sent()).toEqual([['PUT', '/once', { inMinutes: 5 }]]));
        live.stop();
    });

    it('should move and skip the next restart for an account that may only plan', async () => {
        const sent = answering(() => Response.json(SCHEDULE));
        const { open, press, live } = await planner(PLANS_ONLY);
        expect(open.getByText(en.schedule.notPermittedOnce)).not.toBeNull();
        expect(open.queryByRole('button', { name: '5 min' })).toBeNull();

        press(words.later('5 min'));
        await waitFor(() => expect(sent()).toHaveLength(1));
        press(en.schedule.skip);

        await waitFor(() =>
            expect(sent()).toEqual([
                ['POST', '/delay', { minutes: 5 }],
                ['POST', '/skip'],
            ]),
        );
        live.stop();
    });

    it('should show what is planned first, with the way back, and keep what it replaced when it moves', async () => {
        const sent = answering(() => Response.json(INSTEAD));
        const { open, press, live } = await planner(BOTH, INSTEAD);
        expect(open.getByText('23:05')).not.toBeNull();
        expect(
            open.getByText(`${en.schedule.oneOff('kenji')} ${words.standings.instead(WHEN)}`),
        ).not.toBeNull();
        expect(open.queryByRole('switch')).toBeNull();

        press('10 min');
        await waitFor(() => expect(sent()).toHaveLength(1));
        press(words.restore(WHEN));
        await waitFor(() => expect(sent()).toHaveLength(2));
        press(words.cancel);

        await waitFor(() =>
            expect(sent()).toEqual([
                ['PUT', '/once', { inMinutes: 10 }],
                ['DELETE', '/skip'],
                ['DELETE', '/once'],
            ]),
        );
        live.stop();
    });

    it('should send the reason typed with the restart, then show it with the one planned', async () => {
        const sent = answering(() => Response.json(EXPLAINED));
        const { open, press, explain, publish, live } = await planner(BOTH);

        explain(`  ${WHY}`);
        expect(open.queryByRole('button', { name: en.schedule.reasonSave })).toBeNull();
        press('5 min');

        await waitFor(() =>
            expect(sent()).toEqual([
                ['PUT', '/once', { inMinutes: 5, replaceNext: true, message: `  ${WHY}` }],
            ]),
        );
        publish(EXPLAINED);
        await waitFor(() => expect(open.getByLabelText(en.schedule.reason)).toHaveProperty('value', WHY));
        expect(open.queryByRole('button', { name: en.schedule.reasonSave })).toBeNull();
        live.stop();
    });

    it('should change the reason of the restart planned without moving it', async () => {
        const sent = answering(() => Response.json(EXPLAINED));
        const { open, press, explain, live } = await planner(BOTH, EXPLAINED);
        expect(open.getByLabelText(en.schedule.reason)).toHaveProperty('value', WHY);

        explain('');
        press(en.schedule.reasonSave);
        await waitFor(() => expect(open.getByRole('status').textContent).toBe(en.schedule.reasonSaved));
        explain('Bigger garage');
        fireEvent.submit(open.getByLabelText(en.schedule.reason));

        await waitFor(() =>
            expect(sent()).toEqual([
                ['PUT', '/once', { message: '' }],
                ['PUT', '/once', { message: 'Bigger garage' }],
            ]),
        );
        live.stop();
    });

    it('should show the reason someone else gives after, and not send its own again', async () => {
        const sent = answering(() => Response.json(EXPLAINED));
        const { open, press, explain, publish, live } = await planner(BOTH);

        explain(WHY);
        press('5 min');
        await waitFor(() => expect(open.getByRole('status').textContent).not.toBe(''));
        publish(EXPLAINED);
        publish({ ...INSTEAD, oneOff: { ...INSTEAD.oneOff!, message: 'Bigger garage' } });

        expect(open.getByLabelText(en.schedule.reason)).toHaveProperty('value', 'Bigger garage');
        expect(open.queryByRole('button', { name: en.schedule.reasonSave })).toBeNull();
        press('10 min');
        await waitFor(() => expect(sent().at(-1)).toEqual(['PUT', '/once', { inMinutes: 10 }]));
        live.stop();
    });

    it('should stay open with the reason typed while the live link is down, and say what it waits for', async () => {
        const { panel, open, explain, say, live } = await planner(BOTH);
        explain(WHY);

        for (const topic of ['server.status', 'server.schedule']) {
            say({ type: 'unsubscribed', topic, reason: 'nodeOffline' });
        }
        expect(panel.isConnected).toBe(true);
        expect(open.getByText(en.controls.unknown)).not.toBeNull();
        expect(open.queryByRole('button', { name: '5 min' })).toBeNull();

        say({ type: 'snapshot', topic: 'server.status', data: STATUS });
        say({ type: 'snapshot', topic: 'server.schedule', data: SCHEDULE });
        expect(open.getByLabelText(en.schedule.reason)).toHaveProperty('value', WHY);
        live.stop();
    });

    it('should leave the reason of the restart planned to one that moves it without typing another', async () => {
        const sent = answering(() => Response.json(EXPLAINED));
        const { press, live } = await planner(BOTH, EXPLAINED);

        press('10 min');

        await waitFor(() => expect(sent()).toEqual([['PUT', '/once', { inMinutes: 10 }]]));
        live.stop();
    });

    it('should say the reason, not ask it, to an account that cannot restart', async () => {
        const { open, live } = await planner(PLANS_ONLY, EXPLAINED);

        expect(open.getByText(en.schedule.reasonGiven(WHY))).not.toBeNull();
        expect(open.queryByLabelText(en.schedule.reason)).toBeNull();
        live.stop();
    });

    it('should hand the reason typed to the dialog that asks the time', async () => {
        const sent = answering(() => Response.json(EXPLAINED));
        const { press, explain, getByRole, live } = await planner(BOTH);

        explain(WHY);
        press(words.anotherTime);
        const dialog = within(getByRole('dialog', { name: en.schedule.onceTitle }));
        expect(dialog.getByLabelText(en.schedule.reason)).toHaveProperty('value', WHY);
        fireEvent.click(dialog.getByRole('button', { name: en.schedule.onceSubmit }));

        await waitFor(() =>
            expect(sent()).toEqual([['PUT', '/once', { inMinutes: 15, replaceNext: true, message: WHY }]]),
        );
        live.stop();
    });

    it('should say that the next restart drops a single one planned after it', async () => {
        const { open, live } = await planner(BOTH, {
            ...SCHEDULE,
            oneOff: { at: '2026-10-29T05:00:00Z', by: 'kenji', memory: null, replaces: null, message: null },
        });

        expect(open.getByText(new RegExp(words.standings.after(WHEN)))).not.toBeNull();
        expect(open.getByRole('button', { name: words.skip(WHEN) })).not.toBeNull();
        live.stop();
    });

    it('should say why nothing can be planned while FXServer does not run', async () => {
        const { open, live } = await planner(BOTH, SCHEDULE, 'stopped');

        expect(open.getByText(en.schedule.notRunning)).not.toBeNull();
        expect(open.queryByRole('button', { name: '5 min' })).toBeNull();
        live.stop();
    });

    it('should say what Observer refused, and keep the panel open', async () => {
        answering(() =>
            Response.json({ code: 'one_off_too_late', params: { maxMinutes: 20 } }, { status: 422 }),
        );
        const { open, press, live } = await planner(BOTH);

        press('30 min');

        expect((await open.findByRole('alert')).textContent).toContain('at most 20 min from now');
        expect(open.getByRole('button', { name: '5 min' })).not.toBeNull();
        live.stop();
    });

    it('should tell when the resources warn players, or that they are not told', async () => {
        const warned = await planner(BOTH);
        // The default normalizer reads the no-break space before the unit as a plain one.
        expect(warned.open.getByText(words.told([5, 3, 1]), { normalizer: String })).not.toBeNull();
        warned.live.stop();
        cleanup();

        const silent = await planner(BOTH, {
            ...SCHEDULE,
            settings: { ...SCHEDULE.settings, warnings: [] },
        });
        expect(silent.open.getByText(words.untold)).not.toBeNull();
        silent.live.stop();
    });

    it('should open the dialog for another time, with the same choice for the next restart', async () => {
        const sent = answering(() => Response.json(SCHEDULE));
        const { open, press, getByRole, live } = await planner(BOTH);

        fireEvent.click(open.getByRole('switch', { name: words.instead }));
        press(words.anotherTime);
        const dialog = within(getByRole('dialog', { name: en.schedule.onceTitle }));
        fireEvent.change(dialog.getByLabelText(en.schedule.onceMinutes), { target: { value: '45' } });
        expect(dialog.getByRole('switch', { name: words.instead })).toHaveProperty('checked', false);
        fireEvent.click(dialog.getByRole('button', { name: en.schedule.onceSubmit }));

        await waitFor(() =>
            expect(sent()).toEqual([['PUT', '/once', { inMinutes: 45, replaceNext: false }]]),
        );
        live.stop();
    });

    it('should say which clock its times read, to who reads another', async () => {
        const here = new Intl.DateTimeFormat().resolvedOptions().timeZone;
        const same = await planner(BOTH, { ...SCHEDULE, zone: here });
        expect(same.open.queryByText(new RegExp(`Times in ${here}`))).toBeNull();
        same.live.stop();
        cleanup();

        // Fourteen hours ahead of UTC, further than any clock but its neighbours'.
        const away = await planner(BOTH, { ...SCHEDULE, zone: 'Pacific/Kiritimati' });
        expect(away.open.getByText(en.schedule.zone('Pacific/Kiritimati', 'UTC+14'))).not.toBeNull();
        away.live.stop();
    });

    it('should hold nothing while it is closed', async () => {
        const { panel, toggle, live } = await planner(BOTH);
        toggle('closed');

        expect(panel.textContent).toBe('');
        live.stop();
    });
});
