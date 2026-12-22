import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, fireEvent, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { BackupRunsPage } from '../api/generated/BackupRunsPage';
import type { ServerStatus } from '../api/generated/ServerStatus';
import { ArtifactsProvider } from '../artifacts/context';
import { MeContext } from '../auth/me';
import { FAILED, runsPage, STORED } from '../backups/fixtures';
import { latestBackupsQuery } from '../backups/trouble';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { LiveContext } from '../live/context';
import { Realtime, type SocketEvents } from '../live/realtime';
import { diskSample } from '../metrics/fixtures';
import { ServerStatusProvider } from '../server/context';
import { openSettings, OWNER, settle } from '../settings/fixtures';
import { Notifier } from './Notifier';
import { setNotifyChoice } from './notify';

const ONLINE: ServerStatus = {
    state: 'online',
    cause: { kind: 'ready' },
    since: '2026-12-07T08:00:00Z',
    startedAt: '2026-12-07T07:59:00Z',
    generation: 1,
    problems: [],
    build: 35245,
    players: null,
    restartAt: null,
    launch: 'ready',
    name: 'Lab RP',
    port: 30120,
    start: null,
    stopHolders: [],
    stop: null,
};

const CRASHED: ServerStatus = {
    ...ONLINE,
    state: 'crashed',
    cause: { kind: 'exited', description: '0xC0000005' },
    since: '2026-12-07T09:00:00Z',
};

/** A browser that shows notifications, whose permission the test sets. */
const browser = (permission: NotificationPermission, answer: NotificationPermission = permission) => {
    const shown: { title: string; options: NotificationOptions }[] = [];
    class FakeNotification extends EventTarget {
        static permission = permission;
        static requestPermission = vi.fn(async () => {
            FakeNotification.permission = answer;
            return answer;
        });
        constructor(title: string, options: NotificationOptions) {
            super();
            shown.push({ title, options });
        }
        close() {}
    }
    vi.stubGlobal('Notification', FakeNotification);
    return { shown, ask: FakeNotification.requestPermission };
};

const live = async (children: React.ReactNode) => {
    let socket: SocketEvents | undefined;
    const realtime = new Realtime({
        ticket: async () => 'ticket',
        connect: (_, events) => {
            socket = events;
            return { send: () => {}, close: () => {} };
        },
        refetch: () => {},
    });
    const client = new QueryClient();
    const view = render(
        <QueryClientProvider client={client}>
            <I18nProvider>
                <MeContext value={OWNER}>
                    <LiveContext value={realtime}>
                        <ServerStatusProvider>
                            <ArtifactsProvider>{children}</ArtifactsProvider>
                        </ServerStatusProvider>
                    </LiveContext>
                </MeContext>
            </I18nProvider>
        </QueryClientProvider>,
    );
    realtime.start();
    await settle();
    const say = (message: unknown) => act(() => socket?.message(JSON.stringify(message)));
    say({ type: 'hello', connectionId: 1, contract: 1 });
    return { ...view, client, realtime, say };
};

/** The backups' runs as Observer answers them, whatever is asked. */
const serve = (page: BackupRunsPage) => vi.stubGlobal('fetch', async () => Response.json(page));

describe('Notifier', () => {
    beforeEach(() => {
        Object.defineProperty(window, 'isSecureContext', { value: true, configurable: true });
        vi.spyOn(document, 'hasFocus').mockReturnValue(false);
        serve(runsPage([]));
    });

    afterEach(() => {
        cleanup();
        localStorage.clear();
        vi.restoreAllMocks();
        vi.unstubAllGlobals();
    });

    it('should tell of a crash the live link brings, not of the state it found, and only once asked', async () => {
        const { shown } = browser('granted');
        const { say, realtime } = await live(<Notifier />);

        say({ type: 'snapshot', topic: 'server.status', data: CRASHED });
        say({ type: 'event', topic: 'server.status', data: ONLINE });
        say({ type: 'event', topic: 'server.status', data: CRASHED });
        await settle();
        expect(shown).toEqual([]);

        act(() => setNotifyChoice(OWNER.id, true));
        say({ type: 'event', topic: 'server.status', data: ONLINE });
        say({ type: 'event', topic: 'server.status', data: { ...CRASHED, since: '2026-12-07T10:00:00Z' } });
        await settle();

        expect(shown).toEqual([
            {
                title: en.notify.titles.crash,
                options: {
                    body: 'Lab RP stopped by itself. Observer starts it again.',
                    tag: 'observer:crash:2026-12-07T10:00:00Z',
                    icon: '/icon-192.png',
                },
            },
        ]);
        realtime.stop();
    });

    it('should tell of a backup that fails and of a disk that fills up, not of the ones it found so', async () => {
        vi.useFakeTimers({ toFake: ['Date'], now: Date.parse('2026-11-02T15:00:00Z') });
        const { shown } = browser('granted');
        serve(runsPage([STORED]));
        setNotifyChoice(OWNER.id, true);
        const { client, say, realtime } = await live(<Notifier />);
        await vi.waitFor(() => expect(client.getQueryData(latestBackupsQuery.queryKey)).toBeDefined());
        await settle();

        say({ type: 'snapshot', topic: 'metrics.live', data: { latest: diskSample(100, 40) } });
        say({ type: 'event', topic: 'metrics.live', data: diskSample(105, 9.5) });
        say({ type: 'event', topic: 'metrics.live', data: diskSample(110, 9) });
        serve(runsPage([FAILED, STORED]));
        await act(() => client.invalidateQueries({ queryKey: ['backups'] }));
        await act(() => client.invalidateQueries({ queryKey: ['backups'] }));
        await settle();

        expect(shown.map(({ title, options }) => [title, options.body, options.tag])).toEqual([
            [
                en.notify.titles.diskFull,
                "9.5 GB left on the disk of Observer's data folder.",
                'observer:diskFull:105',
            ],
            [
                en.notify.titles.backupFailed,
                'No destination holds a new copy. The dump tool failed.',
                'observer:backupFailed:42',
            ],
        ]);
        realtime.stop();
        vi.useRealTimers();
    });

    it('should stay quiet while the panel is in front', async () => {
        const { shown } = browser('granted');
        vi.spyOn(document, 'hasFocus').mockReturnValue(true);
        setNotifyChoice(OWNER.id, true);
        const { say, realtime } = await live(<Notifier />);

        say({ type: 'snapshot', topic: 'server.status', data: ONLINE });
        say({ type: 'event', topic: 'server.status', data: CRASHED });
        await settle();

        expect(shown).toEqual([]);
        realtime.stop();
    });
});

const toggle = (view: Awaited<ReturnType<typeof openSettings>>) =>
    view.getByRole('switch', { name: en.settings.items.notifications.label }) as HTMLInputElement;

describe('NotificationsSetting', () => {
    beforeEach(() => {
        Object.defineProperty(window, 'isSecureContext', { value: true, configurable: true });
        // The account's other cards read the API; this row reads nothing from it.
        vi.stubGlobal(
            'fetch',
            vi.fn(async () => Response.json({ code: 'not_found', params: {} }, { status: 404 })),
        );
    });

    afterEach(() => {
        cleanup();
        localStorage.clear();
        vi.unstubAllGlobals();
    });

    it("should ask the browser when turned on, and keep the account's choice in this browser", async () => {
        const { ask } = browser('default', 'granted');
        const view = await openSettings('/settings/account');

        fireEvent.click(toggle(view));
        await settle();

        expect(ask).toHaveBeenCalledOnce();
        expect(toggle(view).checked).toBe(true);
        expect(localStorage.getItem(`observer.notify.${OWNER.id}`)).toBe('on');
        fireEvent.click(toggle(view));
        expect(localStorage.getItem(`observer.notify.${OWNER.id}`)).toBeNull();
    });

    it('should say why a refusal, or a panel not reached over HTTPS, keeps it off', async () => {
        browser('denied');
        const denied = await openSettings('/settings/account');
        fireEvent.click(toggle(denied));
        await settle();
        denied.getByText(en.settings.notifications.blocked.denied);
        expect(localStorage.getItem(`observer.notify.${OWNER.id}`)).toBeNull();
        cleanup();

        Object.defineProperty(window, 'isSecureContext', { value: false, configurable: true });
        const insecure = await openSettings('/settings/account');
        expect(toggle(insecure).disabled).toBe(true);
        insecure.getByText(en.settings.notifications.blocked.insecure);
    });
});
