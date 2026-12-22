import { act, cleanup, render } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { ServerStatus } from '../api/generated/ServerStatus';
import { AlertsProvider } from '../diagnostics/alerts';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { LiveContext } from '../live/context';
import { Realtime, type SocketEvents } from '../live/realtime';
import { ServerStatusProvider } from '../server/context';
import { TabTitle } from './TabTitle';

vi.mock('@tanstack/react-router', () => ({ useRouterState: () => '/logs' }));

const ONLINE: ServerStatus = {
    state: 'online',
    cause: null,
    since: '2026-10-28T20:00:00Z',
    startedAt: '2026-10-28T20:00:00Z',
    generation: 1,
    problems: [],
    build: 35245,
    port: 30120,
    name: 'Los Santos',
    players: null,
    restartAt: null,
    launch: 'ready',
    start: null,
    stopHolders: [],
    stop: null,
};

const title = async () => {
    let socket: SocketEvents | undefined;
    const live = new Realtime({
        ticket: async () => 'ticket',
        connect: (_, events) => {
            socket = events;
            return { send: () => {}, close: () => {} };
        },
        refetch: () => {},
    });
    render(
        <I18nProvider>
            <LiveContext value={live}>
                <ServerStatusProvider>
                    <AlertsProvider>
                        <TabTitle />
                    </AlertsProvider>
                </ServerStatusProvider>
            </LiveContext>
        </I18nProvider>,
    );
    live.start();
    await act(() => new Promise((resolve) => setTimeout(resolve, 0)));
    const say = (message: unknown) => act(() => socket?.message(JSON.stringify(message)));
    say({ type: 'hello', connectionId: 1, contract: 1 });
    return { live, say, drop: () => act(() => socket?.close(1006)) };
};

describe('TabTitle', () => {
    afterEach(cleanup);

    it('should name the page and the server, and keep the name while the live link is down', async () => {
        const { live, say, drop } = await title();
        expect(document.title).toBe(`${en.nav.logs} · ${en.app.name}`);

        say({ type: 'snapshot', topic: 'server.status', data: ONLINE });
        expect(document.title).toBe(`${en.nav.logs} · Los Santos`);

        drop();
        expect(document.title).toBe(`${en.nav.logs} · Los Santos`);
        live.stop();
    });

    it('should say that the server went down, for another tab to show it', async () => {
        const { live, say } = await title();

        say({
            type: 'snapshot',
            topic: 'server.status',
            data: { ...ONLINE, state: 'crashed', cause: { kind: 'exited', description: '0x1' } },
        });

        expect(document.title).toBe(`${en.alerts.crash} · Los Santos`);
        live.stop();
    });
});
