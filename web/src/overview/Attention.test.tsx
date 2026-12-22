import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, fireEvent, render, within } from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { Alert } from '../api/generated/Alert';
import type { BackupRunsPage } from '../api/generated/BackupRunsPage';
import type { ServerStatus } from '../api/generated/ServerStatus';
import { ArtifactsProvider } from '../artifacts/context';
import { ARTIFACTS } from '../artifacts/fixtures';
import { MeContext } from '../auth/me';
import { FAILED, RUN, runsPage, STORED } from '../backups/fixtures';
import { latestBackupsQuery } from '../backups/trouble';
import { AlertsProvider } from '../diagnostics/alerts';
import { CRASH_ALERT, HANG_ALERT, SHELL_ALERT } from '../diagnostics/fixtures';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { LiveContext } from '../live/context';
import { Realtime, type SocketEvents } from '../live/realtime';
import { diskSample } from '../metrics/fixtures';
import { LiveMetricsProvider } from '../metrics/live';
import { ServerStatusProvider } from '../server/context';
import { firewallRules } from '../server/ListingHelp';
import { Attention } from './Attention';

vi.mock('@tanstack/react-router', async (original) => ({
    ...(await original<typeof import('@tanstack/react-router')>()),
    Link: ({
        to,
        search,
        className,
        children,
    }: {
        to: string;
        search?: Record<string, string>;
        className?: string;
        children: ReactNode;
    }) => (
        <a href={search === undefined ? to : `${to}?${new URLSearchParams(search)}`} className={className}>
            {children}
        </a>
    ),
}));

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

/** The card for an account holding `permissions`, the alert list as the topic says, the backups as read. */
const card = async (alerts: Alert[], permissions = '1001', backups?: BackupRunsPage) => {
    const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity, retry: false } } });
    if (backups !== undefined) {
        client.setQueryData(latestBackupsQuery.queryKey, backups);
    }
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
        <QueryClientProvider client={client}>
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
                            <ArtifactsProvider>
                                <AlertsProvider>
                                    <LiveMetricsProvider>
                                        <Attention period="24h" />
                                    </LiveMetricsProvider>
                                </AlertsProvider>
                            </ArtifactsProvider>
                        </ServerStatusProvider>
                    </LiveContext>
                </MeContext>
            </I18nProvider>
        </QueryClientProvider>,
    );
    live.start();
    await settle();
    const say = (message: unknown) => act(() => socket?.message(JSON.stringify(message)));
    say({ type: 'hello', connectionId: 1, contract: 1 });
    say({ type: 'snapshot', topic: 'server.alerts', data: { alerts, since: '2026-10-28T14:20:00Z' } });
    return { ...view, live, say };
};

/** Each event as it reads: its sentence, then its facts. */
const events = () =>
    [...document.querySelectorAll('li')].map((item) =>
        [...item.querySelectorAll('p')].map((line) => line.textContent),
    );

/** Where each event leads, null for one that leads nowhere. */
const links = () =>
    [...document.querySelectorAll('li')].map((item) => item.querySelector('a')?.getAttribute('href') ?? null);

/** What the card says of `backups`, and where it leads. */
const lines = async (backups: BackupRunsPage, permissions = '80001') => {
    const { live } = await card([], permissions, backups);
    const said = { read: events(), links: links() };
    live.stop();
    cleanup();
    return said;
};

const STATUS: ServerStatus = {
    state: 'online',
    cause: null,
    since: '2026-10-29T13:49:00Z',
    startedAt: '2026-10-29T13:49:00Z',
    generation: 3,
    problems: [],
    build: 37900,
    players: null,
    restartAt: null,
    launch: 'ready',
    name: null,
    port: null,
    start: null,
    stopHolders: [],
    stop: null,
};

const NOT_LISTED: Alert = {
    key: 'listing:3',
    kind: 'notListed',
    at: '2026-10-29T13:50:00Z',
    lastAt: '2026-10-29T14:05:30Z',
    count: 32,
    name: null,
    parent: null,
    crash: null,
};

describe('Attention', () => {
    afterEach(cleanup);

    it("should say the server list cannot reach the server, and fold what to check with Windows' rules for its port", async () => {
        const { getByRole, live, say } = await card([NOT_LISTED]);
        const [[sentence, meta]] = events() as [[string, string]];
        expect(sentence).toBe(`${en.alerts.notListed}${en.alerts.unreachable}`);
        expect(meta).toBe('32 times');
        // The schedule's zone is not known here: the card reads UTC.
        expect(document.querySelector('li time')?.textContent).toBe('14:05');
        expect(document.body.textContent).not.toContain(en.alerts.listing.override);

        fireEvent.click(getByRole('button', { name: en.alerts.listing.show }));
        const help = within(document.querySelector('ol ol') as HTMLElement);
        help.getByText(en.alerts.listing.firewall(null));
        expect(document.querySelector('input')).toBeNull();

        say({ type: 'snapshot', topic: 'server.status', data: { ...STATUS, port: 30120 } });
        say({ type: 'snapshot', topic: 'server.artifacts', data: ARTIFACTS });
        help.getByText(en.alerts.listing.firewall('30120'));
        help.getByText(en.alerts.listing.router('30120'));
        help.getByText(en.alerts.listing.override);
        expect((getByRole('textbox', { name: en.alerts.listing.rule }) as HTMLInputElement).value).toBe(
            firewallRules(30120),
        );
        expect(firewallRules(30120)).toBe(
            'New-NetFirewallRule -DisplayName "Game server 30120 TCP" -Direction Inbound -Protocol TCP -LocalPort 30120 -Action Allow; ' +
                'New-NetFirewallRule -DisplayName "Game server 30120 UDP" -Direction Inbound -Protocol UDP -LocalPort 30120 -Action Allow',
        );
        live.stop();
    });

    it('should say what the tree started, how often, from what, and that it was left running', async () => {
        const { live } = await card([SHELL_ALERT]);

        const [[sentence, meta]] = events() as [[string, string]];
        expect(sentence).toBe(`${en.alerts.securityAlert}FXServer's tree started powershell.exe`);
        expect(meta).toBe('3 times · parent FXServer.exe · left running, audited');
        live.stop();
    });

    it('should word a crash by its exception and module, and a hang by what svMain waited in', async () => {
        const { live } = await card([HANG_ALERT, CRASH_ALERT]);

        const [hang, crash] = events() as [[string, string], [string, string]];
        expect(hang[0]).toBe(`${en.alerts.hang}svMain was waiting in futex`);
        expect(hang[1]).toBe('dump taken before the kill');
        expect(crash[0]).toBe(`${en.alerts.crash}Access violation in citizen-scripting-lua.dll`);
        expect(crash[1]).toBe('3rd time in 7 days · thread UV loop: svMain');
        live.stop();
    });

    it('should lead each crash and each hang to its own record, for an account that may open it', async () => {
        const allowed = await card([HANG_ALERT, SHELL_ALERT, CRASH_ALERT]);
        expect(links()).toEqual(['/diagnostics?crash=3', null, '/diagnostics?crash=2']);
        allowed.live.stop();
        cleanup();

        const viewer = await card([HANG_ALERT, CRASH_ALERT], '1');
        expect(links()).toEqual([null, null]);
        viewer.live.stop();
    });

    it('should say which backup failed and where, until the next one goes well, to an account that sees them', async () => {
        vi.useFakeTimers({ toFake: ['Date'], now: Date.parse('2026-11-02T15:00:00Z') });
        const words = en.overview.attention;
        expect(await lines(runsPage([RUN, STORED]))).toEqual({
            read: [[`${words.chips.backup}${words.backupPartial(2, 3)}`, 'Storage box: login refused']],
            links: ['/backups'],
        });
        expect((await lines(runsPage([FAILED]))).read).toEqual([
            [`${words.chips.backup}The last backup of the database failed. The dump tool failed.`],
        ]);
        expect((await lines(runsPage([STORED, FAILED]))).read).toEqual([]);
        expect((await lines(runsPage([FAILED]), '1')).read).toEqual([]);
        expect((await lines(runsPage([], { late: true }))).read).toEqual([
            [`${words.chips.backup}${words.stateCopyLate('04:00')}`],
        ]);
        vi.useRealTimers();
    });

    it("should say that the disk of Observer's data folder is nearly full, and lead to the measures", async () => {
        const { getByRole, live, say } = await card([], '1');

        say({ type: 'snapshot', topic: 'metrics.live', data: { latest: diskSample(100, 60, 500) } });
        expect(events()).toEqual([]);

        say({ type: 'event', topic: 'metrics.live', data: diskSample(105, 8, 500) });
        expect(events()).toEqual([
            [`${en.overview.attention.chips.disk}${en.overview.attention.diskFull('8 GB', '500 GB')}`],
        ]);
        expect(getByRole('link', { name: en.overview.attention.links.measures }).getAttribute('href')).toBe(
            '/statistics?tab=measures',
        );
        live.stop();
    });

    it('should say how FXServer ended when no dump says more', async () => {
        const noDump: Alert = {
            ...CRASH_ALERT,
            crash: {
                ...CRASH_ALERT.crash!,
                exception: null,
                module: null,
                thread: null,
                exitCode: '0xC0000005',
                groupCount: 1,
            },
        };
        const linux: Alert = {
            ...noDump,
            key: 'crash:8',
            crash: { ...noDump.crash!, exitCode: null, signal: 11 },
        };
        const unnamed: Alert = {
            ...noDump,
            key: 'crash:7',
            crash: { ...noDump.crash!, exitCode: null, signal: 77 },
        };
        const busy: Alert = { ...HANG_ALERT, key: 'crash:9', crash: { ...HANG_ALERT.crash!, busy: true } };

        const { live } = await card([noDump, busy, linux, unnamed]);

        const [crash, hang, signal, other] = events() as [string, string][];
        expect(crash![0]).toBe(`${en.alerts.crash}FXServer exited with exit code 0xC0000005`);
        expect(hang![0]).toBe(`${en.alerts.hang}svMain was busy on the CPU`);
        expect(signal![0]).toBe(`${en.alerts.crash}FXServer exited with SIGSEGV`);
        expect(other![0]).toBe(`${en.alerts.crash}FXServer exited with ${en.alerts.signal(77)}`);
        live.stop();
    });

    it('should open Diagnostics only for an account that may, and say why not to the others', async () => {
        const allowed = await card([SHELL_ALERT]);
        expect(allowed.getByRole('link', { name: en.alerts.open }).getAttribute('href')).toBe('/diagnostics');
        allowed.live.stop();
        cleanup();

        const { getByTitle, live } = await card([SHELL_ALERT], '1');

        const button = getByTitle(en.alerts.needsPermission);
        expect(button.getAttribute('aria-disabled')).toBe('true');
        expect(button.getAttribute('title')).toBe(en.alerts.needsPermission);
        live.stop();
    });

    it('should say nothing needs a look while no alert is live and nothing got worse', async () => {
        const { container, live } = await card([]);

        expect(container.querySelector('li')).toBeNull();
        expect(container.textContent).toContain(
            en.overview.attention.nothing(en.overview.period.over['24h']),
        );
        expect(container.textContent).not.toContain(en.alerts.open);
        live.stop();
    });
});
