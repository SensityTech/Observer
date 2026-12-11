import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import type { Me } from '../api/generated/Me';
import { Permission } from '../api/generated/Permission';
import type { Recording } from '../api/generated/Recording';
import type { RecordingMark } from '../api/generated/RecordingMark';
import { MeContext } from '../auth/me';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { LiveContext } from '../live/context';
import { Realtime } from '../live/realtime';
import { RecordingsPage } from './RecordingsPage';

vi.mock('@tanstack/react-router', () => ({
    Link: ({
        to,
        params,
        children,
        className,
        'aria-label': label,
    }: {
        to: string;
        params?: { id: string };
        children: ReactNode;
        className?: string;
        'aria-label'?: string;
    }) => (
        <a href={to.replace('$id', params?.id ?? '')} className={className} aria-label={label}>
            {children}
        </a>
    ),
}));

const words = en.recordings;

const STAFF: Me = {
    id: 2,
    username: 'grace',
    isOwner: false,
    permissions: (Permission.RecordingsView | Permission.RecordingsManage).toString(16),
    mustChangePassword: false,
    twoFactor: false,
    mustSetUpTwoFactor: false,
    discord: false,
};
const VIEWER: Me = { ...STAFF, permissions: Permission.RecordingsView.toString(16) };

const recording = (fields: Partial<Recording> & Pick<Recording, 'id'>): Recording => ({
    at: '2026-12-11T21:42:07Z',
    victim: { license: 'license:aa', name: 'Mara Voss', player: 4 },
    killer: { license: 'license:bb', name: 'Dex Holloway', player: 5 },
    cause: 'WEAPON_PISTOL',
    seconds: 120,
    bytes: 14_600_000,
    parts: ['victim', 'killer'],
    kept: false,
    complete: true,
    ...fields,
});

const RECORDINGS: Recording[] = [
    recording({ id: 'r1' }),
    recording({
        id: 'r2',
        victim: { license: null, name: 'Ilya Brandt', player: null },
        parts: ['killer'],
        complete: false,
    }),
    recording({ id: 'r3', killer: null, cause: null, parts: ['victim'], kept: true }),
];

const MARK: RecordingMark = {
    license: 'license:0123456789abcdef0123456789abcdef01234567',
    name: 'Dex Holloway',
    player: 5,
    markedBy: 'nadia',
    markedAt: '2026-12-11T18:04:00Z',
    note: 'Two RDM reports',
};

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

/** The page over an API that keeps what it was sent in `sent`, as `METHOD path body`. */
const open = async (me: Me = STAFF) => {
    const sent: string[] = [];
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string, init: RequestInit) => {
            const route = `${init.method ?? 'GET'} ${String(input).replace(/^\/api\/servers\/default/, '')}`;
            if (route === 'GET /recordings') {
                return Response.json({ recordings: RECORDINGS, keep: 100, usedBytes: 26_200_000 });
            }
            if (route === 'GET /recordings/marks') {
                return Response.json([MARK]);
            }
            sent.push(init.body === undefined ? route : `${route} ${String(init.body)}`);
            if (route === 'PUT /recordings/r1/kept') {
                return Response.json({ ...RECORDINGS[0], kept: true });
            }
            return new Response(null, { status: 204 });
        }),
    );
    const live = new Realtime({
        ticket: async () => 'ticket',
        connect: () => ({ send: () => {}, close: () => {} }),
        refetch: () => {},
    });
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
        <I18nProvider>
            <QueryClientProvider client={client}>
                <MeContext value={me}>
                    <LiveContext value={live}>
                        <RecordingsPage />
                    </LiveContext>
                </MeContext>
            </QueryClientProvider>
        </I18nProvider>,
    );
    await settle();
    await settle();
    return sent;
};

/** The table row of a recording, found by its Play link. */
const rowOf = (id: string) =>
    screen
        .getAllByRole('link', { name: new RegExp(words.play) })
        .find((link) => link.getAttribute('href') === `/recordings/${id}`)!
        .closest('tr')!;

describe('RecordingsPage', () => {
    beforeAll(() => {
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

    it('should list each death with its victim, its killer and the views it holds, then only the kept ones', async () => {
        await open();

        const first = within(rowOf('r1'));
        expect(first.getByText('Dex Holloway')).not.toBeNull();
        expect(first.getByText('WEAPON_PISTOL')).not.toBeNull();
        expect(first.getByText(words.roles.victim)).not.toBeNull();
        expect(first.getByText(words.roles.killer)).not.toBeNull();
        expect(first.getByText('2:00')).not.toBeNull();
        expect(within(rowOf('r2')).getByText(words.incomplete)).not.toBeNull();
        expect(screen.getAllByText(words.noKiller)).toHaveLength(1);
        expect(screen.getByText(words.retention(100))).not.toBeNull();
        expect(
            screen.getByRole('link', { name: words.playName(words.killedBy('Mara Voss', 'Dex Holloway')) }),
        ).toHaveProperty('href', expect.stringMatching(/\/recordings\/r1$/));

        fireEvent.click(screen.getByRole('button', { name: new RegExp(`^${words.filters.kept}`) }));

        expect(screen.queryByText('Ilya Brandt')).toBeNull();
        expect(screen.getAllByRole('link', { name: new RegExp(words.play) })).toHaveLength(1);
    });

    it('should keep a recording from the retention, and delete one once asked', async () => {
        const sent = await open();
        const title = words.killedBy('Mara Voss', 'Dex Holloway');

        fireEvent.click(screen.getByRole('button', { name: words.keepName(title) }));
        await waitFor(() => expect(screen.getByText(words.kept(title))).not.toBeNull());

        const opener = screen.getByRole('button', { name: words.more(title) });
        const menu = within(document.getElementById(opener.getAttribute('aria-controls') ?? '')!);
        fireEvent.click(menu.getByRole('menuitem', { name: words.delete, hidden: true }));
        const dialog = within(screen.getByRole('alertdialog', { name: words.deleteTitle }));
        fireEvent.click(dialog.getByRole('button', { name: words.deleteSubmit }));
        await waitFor(() => expect(screen.getByText(words.deleted(title))).not.toBeNull());

        expect(sent).toEqual(['PUT /recordings/r1/kept {"kept":true}', 'DELETE /recordings/r1']);
    });

    it('should list the marked players, and stop recording one at once', async () => {
        const sent = await open();
        const row = screen.getByText('Two RDM reports').closest('tr')!;

        expect(within(row).getByText(words.marks.by('nadia'))).not.toBeNull();
        fireEvent.click(within(row).getByRole('button', { name: words.marks.stopName('Dex Holloway') }));
        await waitFor(() => expect(screen.getByText(words.marks.stopped('Dex Holloway'))).not.toBeNull());

        expect(sent).toEqual([`DELETE /recordings/marks/${encodeURIComponent(MARK.license)}`]);
    });

    it('should let an account that only watches play the recordings, not keep, delete or unmark them', async () => {
        await open(VIEWER);

        expect(screen.getAllByRole('link', { name: new RegExp(words.play) })).toHaveLength(3);
        expect(screen.queryByRole('button', { name: new RegExp(`^${words.keep}`) })).toBeNull();
        expect(screen.queryByRole('button', { name: new RegExp(words.more('')) })).toBeNull();
        expect(screen.queryByRole('button', { name: words.marks.stopName('Dex Holloway') })).toBeNull();
        expect(screen.getAllByTitle(words.keptHint)).toHaveLength(1);
    });
});
