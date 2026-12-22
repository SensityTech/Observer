import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { createMemoryHistory, createRootRoute, createRouter, RouterProvider } from '@tanstack/react-router';
import { act, cleanup, fireEvent, render, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import type { DiagnosticsSnapshot } from '../api/generated/DiagnosticsSnapshot';
import type { StartList } from '../api/generated/StartList';
import { MeContext } from '../auth/me';
import { ReauthDialog } from '../auth/ReauthDialog';
import { LATEST, RESTART } from '../changes/fixtures';
import { CRASH, HANG, SHELL, SNAPSHOT } from '../diagnostics/fixtures';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { LiveContext } from '../live/context';
import { Realtime, type SocketEvents } from '../live/realtime';
import { DiagnosticsPage } from './DiagnosticsPage';

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

/**
 * The page for the owner or someone else, the records as the topic says. Neither holds the changes
 * unless `permissions` says so.
 */
const page = async (
    isOwner: boolean,
    snapshot: DiagnosticsSnapshot = SNAPSHOT,
    permissions?: string,
    address = '/diagnostics',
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
    const router = createRouter({
        routeTree: createRootRoute({
            component: () => (
                <>
                    <DiagnosticsPage />
                    <ReauthDialog />
                </>
            ),
        }),
        history: createMemoryHistory({ initialEntries: [address] }),
    });
    const view = render(
        <I18nProvider>
            <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
                <MeContext
                    value={{
                        id: isOwner ? 1 : 2,
                        username: isOwner ? 'ada' : 'kenji',
                        isOwner,
                        permissions: permissions ?? (isOwner ? '1fff' : '1000'),
                        mustChangePassword: false,
                        twoFactor: false,
                        mustSetUpTwoFactor: false,
                        discord: false,
                    }}
                >
                    <LiveContext value={live}>
                        <RouterProvider router={router} />
                    </LiveContext>
                </MeContext>
            </QueryClientProvider>
        </I18nProvider>,
    );
    live.start();
    await settle();
    const say = (message: unknown) => act(() => socket?.message(JSON.stringify(message)));
    say({ type: 'hello', connectionId: 1, contract: 1 });
    say({ type: 'snapshot', topic: 'server.diagnostics', data: snapshot });
    const drop = () => act(() => socket?.close(1006));
    return { ...view, live, say, drop, router };
};

const crashes = () => {
    const section = document.querySelector<HTMLElement>('section[aria-labelledby="diagnostics-crashes"]');
    if (section === null) {
        throw new Error('no crashes card');
    }
    return within(section);
};

const answer = (status: number, body?: unknown) =>
    new Response(body === undefined ? null : JSON.stringify(body), {
        status,
        headers: { 'content-type': 'application/json' },
    });

/** Heights as the browser lays them out, which jsdom does not: the line of a `ping` clamped to two
 * lines is taller than them, everything else fits. */
const height = (clamped: number, fits: number) =>
    function (this: HTMLElement) {
        return this.classList.contains('line-clamp-2') && this.textContent?.includes('ping') ? clamped : fits;
    };

/** A crash no dump explains, as the server records it on either system. */
const ended = (id: number, exitCode: string | null, signal: number | null) => ({
    ...CRASH,
    id,
    exit: 'what the server side wrote',
    exitCode,
    signal,
    analysisState: 'noDump' as const,
    analysis: null,
    files: [],
    group: null,
});

describe('DiagnosticsPage', () => {
    beforeAll(() => {
        // jsdom has the element but not its modal methods.
        HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
            this.open = true;
        };
        HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
            this.open = false;
        };
    });

    beforeEach(() => {
        // Each navigation scrolls to the top, which jsdom does not implement.
        vi.stubGlobal('scrollTo', () => {});
    });

    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('should give the owner alone the downloads and the deletion, and keep a full dump on the host', async () => {
        const owner = await page(true);

        expect(
            owner.getByRole('button', { name: en.diagnostics.crashes.download('6c1f0b2e.dmp') }),
        ).not.toBeNull();
        expect(
            owner.queryByRole('button', { name: en.diagnostics.crashes.download('6c1f0b2e-full.dmp') }),
        ).toBeNull();
        expect(
            owner.getByText(
                `513 MB ${en.diagnostics.crashes.fileKinds.fullDump} · ${en.diagnostics.crashes.staysOnHost}`,
            ),
        ).not.toBeNull();
        expect(crashes().getAllByRole('button', { name: en.diagnostics.crashes.deleteFiles })).toHaveLength(
            2,
        );
        owner.live.stop();
        cleanup();

        const other = await page(false);

        expect(other.queryAllByRole('button', { name: /^Download / })).toHaveLength(0);
        expect(other.queryByRole('button', { name: en.diagnostics.crashes.deleteFiles })).toBeNull();
        expect(document.body.textContent).toContain('Access violation in citizen-scripting-lua.dll');
        other.live.stop();
    });

    it('should read each record in words, with its group and what its analysis found', async () => {
        const { getByText, getAllByText, getAllByRole, live } = await page(true);

        expect(getByText('svMain was waiting in')).not.toBeNull();
        expect(getByText('3 in 7 days')).not.toBeNull();
        expect(getAllByText('thread UV loop: svMain · build 35245')).toHaveLength(2);
        fireEvent.click(getAllByRole('button', { name: en.diagnostics.crashes.details })[1]!);
        await settle();
        expect(getByText(en.diagnostics.crashes.frames)).not.toBeNull();
        expect(getByText('citizen-scripting-lua.dll+0x1a2b3')).not.toBeNull();
        expect(getByText('?+0x7ff6a1b2c3d4')).not.toBeNull();
        live.stop();
    });

    it('should ask for the password again before deleting, then show the files removed', async () => {
        const deleted = { ...CRASH, files: CRASH.files.map((file) => ({ ...file, kept: false })) };
        const fetched: string[] = [];
        const replies = [
            answer(403, { code: 'reauth_required', params: {} }),
            answer(204),
            answer(200, deleted),
        ];
        vi.stubGlobal(
            'fetch',
            vi.fn(async (url: string, init: RequestInit) => {
                fetched.push(`${init.method} ${url}`);
                return replies.shift() ?? answer(500);
            }),
        );
        const { getAllByRole, getByRole, getByLabelText, findAllByText, live } = await page(true);

        fireEvent.click(getAllByRole('button', { name: en.diagnostics.crashes.deleteFiles })[1]!);
        expect(getByRole('alertdialog').textContent).toContain(en.diagnostics.crashes.deleteBody);
        fireEvent.click(getByRole('button', { name: en.diagnostics.crashes.deleteConfirm }));
        await settle();
        fireEvent.change(getByLabelText(en.reauth.password), {
            target: { value: 'correct horse battery staple' },
        });
        fireEvent.click(getByRole('button', { name: en.reauth.submit }));
        await settle();
        await settle();

        expect(fetched).toEqual([
            'DELETE /api/servers/default/crashes/2/files',
            'POST /api/auth/reauth',
            'DELETE /api/servers/default/crashes/2/files',
        ]);
        expect(await findAllByText(en.diagnostics.crashes.removed)).toHaveLength(2);
        live.stop();
    });

    it('should ask for the password before a download without calling it a change', async () => {
        vi.stubGlobal(
            'fetch',
            vi.fn(async () => answer(403, { code: 'reauth_required', params: {} })),
        );
        const { getByRole, live } = await page(true);

        fireEvent.click(getByRole('button', { name: en.diagnostics.crashes.download('6c1f0b2e.dmp') }));
        await settle();

        const prompt = getByRole('dialog').textContent ?? '';
        expect(prompt).toContain(en.reauth.body);
        expect(prompt).not.toMatch(/change/i);
        fireEvent.click(getByRole('button', { name: en.common.cancel }));
        await settle();
        live.stop();
    });

    it('should keep the keyboard on the page once the deleted files take their button away', async () => {
        const deleted = { ...CRASH, files: CRASH.files.map((file) => ({ ...file, kept: false })) };
        vi.stubGlobal(
            'fetch',
            vi.fn(async () => answer(200, deleted)),
        );
        const { getAllByRole, getByRole, getByText, live } = await page(true);

        const trigger = getAllByRole('button', { name: en.diagnostics.crashes.deleteFiles })[1]!;
        trigger.focus();
        fireEvent.click(trigger);
        const confirm = getByRole('button', { name: en.diagnostics.crashes.deleteConfirm });
        confirm.focus();
        fireEvent.click(confirm);
        await settle();
        await settle();

        expect(crashes().getAllByRole('button', { name: en.diagnostics.crashes.deleteFiles })).toHaveLength(
            1,
        );
        expect(document.activeElement).toBe(
            getByText(en.diagnostics.crashes.deleted).closest('[role="status"]'),
        );
        live.stop();
    });

    it('should show what the console said just before a crash, and copy it without its colours', async () => {
        const at = new Date(2026, 9, 29, 15, 2, 6).getTime();
        const lines = [
            [41, at, 4, 'command', 'ada', 'restart garage', 0],
            [42, at + 1000, 4, 'stdout', null, '\u001b[31mattempt to index a nil value\u001b[0m', 0],
        ];
        const fetched = vi.fn(async (_url: string) => answer(200, { lines }));
        const writeText = vi.fn(async () => {});
        vi.stubGlobal('fetch', fetched);
        vi.stubGlobal('navigator', { ...navigator, clipboard: { writeText } });
        const words = en.diagnostics.crashes;
        // No dump of it: the console is all there is to open.
        const crash = ended(9, null, 11);
        const { getByRole, findByText, live } = await page(false, { ...SNAPSHOT, crashes: [crash] }, '1002');

        fireEvent.click(getByRole('button', { name: words.details }));

        expect(await findByText('attempt to index a nil value')).not.toBeNull();
        expect(fetched.mock.calls.map(([url]) => url)).toEqual(['/api/servers/default/crashes/9/console']);
        expect(getByRole('region', { name: words.console.title })).not.toBeNull();
        expect(await findByText(words.console.lines(2))).not.toBeNull();
        fireEvent.click(getByRole('button', { name: words.console.copy }));
        await settle();
        expect(writeText).toHaveBeenCalledWith(
            '15:02:06 > restart garage\n15:02:07 attempt to index a nil value',
        );
        live.stop();
    });

    it('should keep the console of a crash to those who may see the console', async () => {
        const fetched = vi.fn(async () => answer(403, { code: 'forbidden', params: {} }));
        vi.stubGlobal('fetch', fetched);
        const { getByRole, queryByRole, getByText, live } = await page(false, {
            ...SNAPSHOT,
            crashes: [CRASH],
        });

        fireEvent.click(getByRole('button', { name: en.diagnostics.crashes.details }));
        await settle();

        expect(getByText(en.diagnostics.crashes.frames)).not.toBeNull();
        expect(queryByRole('region', { name: en.diagnostics.crashes.console.title })).toBeNull();
        expect(fetched).not.toHaveBeenCalled();
        live.stop();
    });

    it('should open the crash its address names and go to its row, and keep the address as crashes are opened', async () => {
        const words = en.diagnostics.crashes;
        const { getAllByRole, getByText, queryByText, router, live } = await page(
            false,
            SNAPSHOT,
            undefined,
            `/diagnostics?crash=${CRASH.id}`,
        );

        expect(getByText(words.frames)).not.toBeNull();
        expect(document.activeElement?.id).toBe(`crash-${CRASH.id}`);
        expect(queryByText(words.notListed)).toBeNull();

        const [other] = getAllByRole('button', { name: words.details });
        other!.focus();
        fireEvent.click(other!);
        await settle();
        expect(router.state.location.search).toEqual({ crash: HANG.id });
        // Opened from the page itself: the keyboard stays on the button.
        expect(document.activeElement).toBe(other);

        fireEvent.click(getAllByRole('button', { name: words.hideDetails })[0]!);
        await settle();
        expect(router.state.location.search).toEqual({});
        live.stop();
    });

    it('should leave the crash one reads open while the live link is down, and say so', async () => {
        const { getByRole, getByText, queryByText, say, drop, live } = await page(false, {
            ...SNAPSHOT,
            crashes: [CRASH],
        });
        fireEvent.click(getByRole('button', { name: en.diagnostics.crashes.details }));
        await settle();
        const frames = getByText(en.diagnostics.crashes.frames);

        drop();
        await settle();
        expect(getByText(en.diagnostics.outOfDate)).not.toBeNull();
        expect(getByText(en.diagnostics.crashes.frames)).toBe(frames);

        say({ type: 'hello', connectionId: 2, contract: 1 });
        say({ type: 'snapshot', topic: 'server.diagnostics', data: { ...SNAPSHOT, crashes: [CRASH] } });
        expect(queryByText(en.diagnostics.outOfDate)).toBeNull();
        expect(getByText(en.diagnostics.crashes.frames)).toBe(frames);
        live.stop();
    });

    it('should say so when the crash of its address is not one it lists', async () => {
        const { getByText, live } = await page(false, SNAPSHOT, undefined, '/diagnostics?crash=77');

        expect(getByText(en.diagnostics.crashes.notListed)).not.toBeNull();
        live.stop();
    });

    it('should say when a crash left no dump, and when its dump gave no frame', async () => {
        const linux = ended(9, null, 11);
        const bare = {
            ...CRASH,
            id: 10,
            analysis: { ...CRASH.analysis!, exception: null, frames: [], threads: [] },
            group: null,
        };
        const { getAllByRole, getByText, live } = await page(false, { ...SNAPSHOT, crashes: [linux, bare] });

        expect(getByText(`build 35245 · ${en.diagnostics.crashes.noDump}`)).not.toBeNull();
        fireEvent.click(getAllByRole('button', { name: en.diagnostics.crashes.details })[0]!);
        await settle();
        expect(getByText(en.diagnostics.crashes.noFrames)).not.toBeNull();
        live.stop();
    });

    it('should word how FXServer ended from the catalog when no dump says more', async () => {
        const { live } = await page(false, {
            ...SNAPSHOT,
            crashes: [
                ended(9, null, 11),
                ended(10, null, 77),
                ended(11, '0xC0000005', null),
                ended(12, null, null),
            ],
        });

        const cells = [
            ...document.querySelectorAll(
                'section[aria-labelledby="diagnostics-crashes"] tbody td:nth-child(2)',
            ),
        ].map((cell) => cell.textContent ?? '');
        const sentences = [
            'FXServer exited with SIGSEGV',
            `FXServer exited with ${en.alerts.signal(77)}`,
            'FXServer exited with exit code 0xC0000005',
            en.alerts.crashed,
        ];
        expect(cells).toHaveLength(4);
        cells.forEach((cell, index) => {
            expect(cell).toContain(sentences[index]);
            expect(cell).not.toContain('what the server side wrote');
        });
        live.stop();
    });

    it("should place a hang in FXServer's own module rather than in the system's wait", async () => {
        const hang = {
            ...HANG,
            analysis: {
                ...HANG.analysis!,
                frames: [
                    { module: 'ntdll.dll', offset: '0x161dd4', scanned: false },
                    { module: 'KERNELBASE.dll', offset: '0x1be9f', scanned: true },
                    { module: 'FXServer.exe', offset: '0x1034c8', scanned: true },
                ],
                module: 'FXServer.exe',
                threads: [],
                syscallsReadable: null,
            },
        };

        const { live } = await page(false, { ...SNAPSHOT, crashes: [hang] });

        const cell = document.querySelector(
            'section[aria-labelledby="diagnostics-crashes"] tbody td:nth-child(2)',
        );
        expect(cell?.textContent).toContain('svMain was stuck in FXServer.exe');
        live.stop();
    });

    it('should say what shows once FXServer runs when nothing was recorded yet', async () => {
        const empty: DiagnosticsSnapshot = {
            ...SNAPSHOT,
            processes: [],
            destinations: [],
            listeners: [],
            crashes: [],
        };

        const { getByText, live } = await page(false, empty);

        expect(getByText(en.diagnostics.crashes.emptyTitle)).not.toBeNull();
        expect(getByText(en.diagnostics.processes.emptyTitle)).not.toBeNull();
        expect(getByText(en.diagnostics.connections.none)).not.toBeNull();
        expect(getByText(en.diagnostics.connections.noListener)).not.toBeNull();
        live.stop();
    });

    it('should let a command line two lines cut short be read whole, whatever its length', async () => {
        const scroll = vi
            .spyOn(HTMLElement.prototype, 'scrollHeight', 'get')
            .mockImplementation(height(60, 20));
        const client = vi
            .spyOn(HTMLElement.prototype, 'clientHeight', 'get')
            .mockImplementation(height(40, 20));
        const line = String.raw`"cmd.exe" /c ping -n 300 -w 1000 127.0.0.1 C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe`;
        const { getAllByRole, getByRole, getByText, live } = await page(false, {
            ...SNAPSHOT,
            processes: [{ ...SHELL, commandLine: line }, SNAPSHOT.processes[1]!],
        });

        expect(line.length).toBeLessThan(120);
        expect(getAllByRole('button', { name: en.diagnostics.processes.more })).toHaveLength(1);
        fireEvent.click(getByRole('button', { name: en.diagnostics.processes.more }));
        expect(getByText(line).classList.contains('line-clamp-2')).toBe(false);
        expect(
            getByRole('button', { name: en.diagnostics.processes.less }).getAttribute('aria-expanded'),
        ).toBe('true');
        scroll.mockRestore();
        client.mockRestore();
        live.stop();
    });

    it('should measure a command line again once the monospace font arrives', async () => {
        const fonts = new EventTarget();
        Object.defineProperty(document, 'fonts', { configurable: true, value: fonts });
        let arrived = false;
        const scroll = vi.spyOn(HTMLElement.prototype, 'scrollHeight', 'get').mockImplementation(function (
            this: HTMLElement,
        ) {
            return arrived ? height(60, 20).call(this) : 20;
        });
        const client = vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockImplementation(() => 20);
        const { queryByRole, live } = await page(false, {
            ...SNAPSHOT,
            processes: [{ ...SHELL, commandLine: 'cmd.exe /c ping -n 300 127.0.0.1' }],
        });
        expect(queryByRole('button', { name: en.diagnostics.processes.more })).toBeNull();

        arrived = true;
        act(() => {
            fonts.dispatchEvent(new Event('loadingdone'));
        });

        expect(queryByRole('button', { name: en.diagnostics.processes.more })).not.toBeNull();
        scroll.mockRestore();
        client.mockRestore();
        Reflect.deleteProperty(document, 'fonts');
        live.stop();
    });

    it('should mark a shell as a security alert and follow the records as they change', async () => {
        const { getByText, say, live } = await page(false);

        expect(getByText(en.diagnostics.processes.kinds.shell)).not.toBeNull();
        expect(getByText('Dumps 3 of 10 · 514 MB of 20 GB · 41 GB free')).not.toBeNull();
        say({
            type: 'event',
            topic: 'server.diagnostics',
            data: { kind: 'process', process: { ...SNAPSHOT.processes[0], endedAt: '2026-10-29T11:07:00Z' } },
        });

        expect(getByText(/^Ended \d\d:\d\d$/)).not.toBeNull();
        live.stop();
    });

    it("should open the changes of the start that began a crash's run, and the latest ones when it is not listed", async () => {
        const fetched: string[] = [];
        // The start began the crash's run; the hang ended a later run no start listed began.
        const starts: StartList = {
            starts: [
                { ...LATEST, runStarted: '2026-10-29T10:00:00.000Z', generation: 4 },
                { ...RESTART, runStarted: '2026-10-28T10:00:00Z', generation: 3 },
            ],
            next: null,
            check: null,
        };
        vi.stubGlobal(
            'fetch',
            vi.fn(async (url: string) => {
                fetched.push(url);
                return new Response(JSON.stringify(starts), {
                    status: 200,
                    headers: { 'content-type': 'application/json' },
                });
            }),
        );
        const later = { ...HANG, runStarted: '2026-10-29T14:30:00Z', generation: 5 };
        const { getAllByRole, live } = await page(false, { ...SNAPSHOT, crashes: [later, CRASH] }, '21000');

        await waitFor(() =>
            expect(
                getAllByRole('link', { name: en.diagnostics.crashes.whatChanged }).map((link) =>
                    link.getAttribute('href'),
                ),
            ).toEqual(['/changes', '/changes?to=3']),
        );
        expect(fetched).toEqual(['/api/servers/default/changes/starts']);
        live.stop();
    });

    it('should not read the starts for an account that cannot see the changes', async () => {
        const fetch = vi.fn();
        vi.stubGlobal('fetch', fetch);
        const { queryByRole, live } = await page(false);
        await settle();

        expect(queryByRole('link', { name: en.diagnostics.crashes.whatChanged })).toBeNull();
        expect(fetch).not.toHaveBeenCalled();
        live.stop();
    });
});
