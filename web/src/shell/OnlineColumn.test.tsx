import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, waitFor, within } from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import type { DropLogRow } from '../api/generated/DropLogRow';
import type { Me } from '../api/generated/Me';
import type { OnlinePlayer } from '../api/generated/OnlinePlayer';
import { Permission } from '../api/generated/Permission';
import type { RecordingMark } from '../api/generated/RecordingMark';
import { onlineQuery } from '../api/players';
import { viewsStatusQuery } from '../api/views';
import { MeContext } from '../auth/me';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { DEPARTURES_KEY } from './Departures';
import { COLUMN_KEY, COLUMN_WIDE, OnlineColumn } from './OnlineColumn';

// The rows open profiles; no router runs here.
const navigate = vi.hoisted(() => vi.fn());
vi.mock('@tanstack/react-router', () => ({
    useNavigate: () => navigate,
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

const MINUTE = 60_000;
/** The tests' clock: the times since are read against it. */
const NOW = Date.parse('2026-11-02T18:00:00Z');
const MODERATOR: Me = {
    id: 2,
    username: 'grace',
    isOwner: false,
    permissions: '4000',
    mustChangePassword: false,
    twoFactor: false,
    mustSetUpTwoFactor: false,
    discord: false,
};
/** A moderator who also kicks and messages players, with what those permissions imply. */
const KICKER: Me = { ...MODERATOR, permissions: 'a0014000' };
/** A moderator who also bans players, with what that implies. */
const BANNER: Me = {
    ...MODERATOR,
    permissions: (0x4000n | Permission.PlayersBan | Permission.BansView).toString(16),
};
/** A moderator who may also watch a player's view. */
const WATCHER: Me = { ...MODERATOR, permissions: (0x4000n | (1n << 39n)).toString(16) };
/** A moderator who may also mark players, so that their deaths are recorded. */
const RECORDER: Me = {
    ...MODERATOR,
    permissions: (0x4000n | Permission.RecordingsView | Permission.RecordingsManage).toString(16),
};
const ago = (ms: number) => new Date(NOW - ms).toISOString();

const player = (fields: Partial<OnlinePlayer> & Pick<OnlinePlayer, 'netId'>): OnlinePlayer => ({
    confirmation: 'confirmed',
    player: null,
    name: null,
    license: null,
    since: ago(MINUTE),
    sessionMs: MINUTE,
    totalMs: null,
    ping: null,
    label: null,
    ...fields,
});

const PLAYERS: OnlinePlayer[] = [
    player({
        netId: 3,
        player: 7,
        name: 'Ruby Vex',
        license: 'license:0123456789abcdef0123456789abcdef01234567',
        since: ago(134 * MINUTE),
        sessionMs: 134 * MINUTE,
        ping: 41,
    }),
    player({
        netId: 12,
        player: 9,
        name: 'Bastos',
        license: 'license:ffffffffffffffffffffffffffffffffffffffff',
        since: ago(47 * MINUTE),
        sessionMs: 47 * MINUTE,
        ping: 210,
    }),
    player({ netId: 5, confirmation: 'confirming', since: ago(12_000), sessionMs: 12_000 }),
];

const drop = (fields: Partial<DropLogRow> & Pick<DropLogRow, 'id' | 'at' | 'player'>): DropLogRow => ({
    category: 'quit',
    kind: null,
    resource: null,
    signatureId: null,
    signature: null,
    label: null,
    reason: null,
    lengthMs: null,
    loading: null,
    run: 1,
    generation: 1,
    synthesized: false,
    incident: false,
    stillListed: false,
    ...fields,
});

/** Two departures of the last half hour, and one of a player who is back. */
const DROPS: DropLogRow[] = [
    drop({
        id: 3,
        at: ago(MINUTE),
        category: 'kick',
        reason: 'RDM',
        player: {
            id: 21,
            license: 'license:21',
            name: 'xX_Karim_Xx',
            label: { name: 'Karim Benali', id: '104', resource: 'esx_identity' },
        },
    }),
    drop({
        id: 2,
        at: ago(4 * MINUTE),
        player: { id: 7, license: PLAYERS[0]?.license ?? '', name: 'Ruby Vex', label: null },
    }),
    drop({
        id: 1,
        at: ago(9 * MINUTE),
        category: 'crash',
        player: { id: 22, license: 'license:22', name: 'Zed_62', label: null },
    }),
];

/** The column for a moderator who sees players, on a screen wide enough for it or not. */
const column = ({
    wide = true,
    onOpen = () => {},
    listed = true,
    me = MODERATOR,
    views = false,
}: {
    wide?: boolean;
    onOpen?: () => void;
    /** Whether the list is already read; otherwise it is asked of the API. */
    listed?: boolean;
    me?: Me;
    /** Whether the player views run. */
    views?: boolean;
} = {}) => {
    vi.stubGlobal('matchMedia', (query: string) => ({
        matches: wide && query === COLUMN_WIDE,
        addEventListener: () => {},
        removeEventListener: () => {},
    }));
    const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity, retry: false } } });
    if (listed) {
        client.setQueryData(onlineQuery.queryKey, { players: PLAYERS });
    }
    client.setQueryData(viewsStatusQuery.queryKey, { running: views, livekit: true });
    const view = render(
        <I18nProvider>
            <QueryClientProvider client={client}>
                <MeContext value={me}>
                    <OnlineColumn open={false} onOpen={onOpen} onClose={() => {}} />
                </MeContext>
            </QueryClientProvider>
        </I18nProvider>,
    );
    return { ...view, client };
};

const DROP_LOG = '/api/servers/default/drops/log?range=24h';

/** Answers each address with what `answers` holds for it, nobody banned otherwise. */
const answering = (answers: Record<string, unknown>) =>
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string) => Response.json(answers[String(input)] ?? { bans: [] })),
    );

const rowsOf = (left: HTMLElement) =>
    within(left)
        .getAllByRole('listitem')
        .map((row) => row.textContent);

/** The rows as their names read, in order. */
const names = (list: HTMLElement) =>
    [...list.querySelectorAll('li')].map((row) => row.querySelector('span:nth-child(2)')?.textContent);

describe('the players column', () => {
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
        vi.useFakeTimers({ toFake: ['Date'] });
        vi.setSystemTime(NOW);
    });

    afterEach(() => {
        cleanup();
        vi.useRealTimers();
        vi.unstubAllGlobals();
        localStorage.clear();
    });

    it('should list who plays by ID, name, session time and ping, each opening their profile', () => {
        const { getByRole } = column();

        const aside = within(getByRole('complementary', { name: en.online.label }));
        const ruby = aside.getByRole('link', { name: en.online.row('Ruby Vex', 3, '2h 14m', '41 ms') });

        expect(aside.getByRole('heading', { name: en.online.title })).not.toBeNull();
        expect(ruby.getAttribute('href')).toBe('/players/7');
        expect(ruby.textContent).toBe('3Ruby Vex2h 14m41 ms');
    });

    it('should mark a high ping with a word and an icon, not by colour alone', () => {
        const { getByRole } = column();

        const bastos = getByRole('link', {
            name: en.online.row('Bastos', 12, '47 min', `210 ms, ${en.online.highPing}`),
        });

        expect(within(bastos).getByText(en.online.highPing)).not.toBeNull();
        expect(bastos.querySelector('svg')).not.toBeNull();
    });

    it('should find a player by name, by whole server ID, or by licence', () => {
        const { getByRole, getByText } = column();
        const search = getByRole('searchbox', { name: en.online.search });
        const list = () => getByRole('complementary', { name: en.online.label });

        fireEvent.change(search, { target: { value: 'rUBy' } });
        const byName = names(list());
        fireEvent.change(search, { target: { value: '12' } });
        const byId = names(list());
        fireEvent.change(search, { target: { value: 'license:ffff' } });
        const byLicence = names(list());
        fireEvent.change(search, { target: { value: 'nobody' } });

        expect(byName).toEqual(['Ruby Vex']);
        expect(byId).toEqual(['Bastos']);
        expect(byLicence).toEqual(['Bastos']);
        expect(getByText(en.online.noMatch)).not.toBeNull();
    });

    it('should sort by name, ID, the longest session or the highest ping', () => {
        const { getByRole } = column();
        const list = () => getByRole('complementary', { name: en.online.label });
        const sortBy = (sort: string) => fireEvent.click(getByRole('button', { name: sort }));

        const byName = names(list());
        sortBy(en.online.sorts.id);
        const byId = names(list());
        sortBy(en.online.sorts.time);
        const byTime = names(list());
        sortBy(en.online.sorts.ping);

        expect(byName).toEqual(['Bastos', 'Ruby Vex', en.players.now.confirming]);
        expect(byId).toEqual(['Ruby Vex', en.players.now.confirming, 'Bastos']);
        expect(byTime).toEqual(['Ruby Vex', 'Bastos', en.players.now.confirming]);
        expect(names(list())).toEqual(['Bastos', 'Ruby Vex', en.players.now.confirming]);
    });

    it('should name a labelled player by their label, found by its name, its whole ID or the FiveM name', () => {
        PLAYERS.push(
            player({
                netId: 8,
                player: 11,
                name: 'Ada',
                label: { name: 'Mara Quinn', id: 'CHAR-1234', resource: 'identity' },
            }),
        );
        try {
            const { getByRole } = column();
            const search = getByRole('searchbox', { name: en.online.search });
            const list = () => getByRole('complementary', { name: en.online.label });

            const sorted = names(list());
            const mara = getByRole('link', {
                name: en.online.row('Mara Quinn', 8, '1 min', en.online.pingUnknown),
            });
            fireEvent.change(search, { target: { value: 'quinn' } });
            const byLabel = names(list());
            fireEvent.change(search, { target: { value: 'char-1234' } });
            const byId = names(list());
            fireEvent.change(search, { target: { value: 'ada' } });
            const byFiveM = names(list());

            expect(sorted).toEqual(['Bastos', 'Mara Quinn', 'Ruby Vex', en.players.now.confirming]);
            expect(mara.querySelector('[title]')?.getAttribute('title')).toBe(en.players.label.fivem('Ada'));
            expect(byLabel).toEqual(['Mara Quinn']);
            expect(byId).toEqual(['Mara Quinn']);
            expect(byFiveM).toEqual(['Mara Quinn']);
        } finally {
            PLAYERS.pop();
        }
    });

    it('should say who joined last, and how long ago', () => {
        const { getByText } = column();

        expect(getByText(en.online.joined(en.online.someone(5), '12 s'))).not.toBeNull();
    });

    it('should fold to a strip with the count, and stay folded in this browser', () => {
        const first = column();
        fireEvent.click(first.getByRole('button', { name: en.online.hide }));
        const folded = first.queryByRole('searchbox');
        const kept = localStorage.getItem(COLUMN_KEY);
        cleanup();

        const again = column();
        const strip = again.getByRole('button', { name: en.online.show('3') });
        fireEvent.click(strip);

        expect(folded).toBeNull();
        expect(kept).toBe('folded');
        expect(again.getByRole('searchbox', { name: en.online.search })).not.toBeNull();
        expect(localStorage.getItem(COLUMN_KEY)).toBeNull();
    });

    it('should open the drawer from the strip where the screen is too narrow for the column', () => {
        const onOpen = vi.fn();
        const { getByRole, queryByRole } = column({ wide: false, onOpen });

        const strip = getByRole('button', { name: en.online.show('3') });
        fireEvent.click(strip);

        expect(strip.getAttribute('aria-expanded')).toBe('false');
        expect(queryByRole('searchbox')).toBeNull();
        expect(onOpen).toHaveBeenCalledOnce();
    });

    it('should offer a message and a kick from a row only to an account that may send them', () => {
        const viewer = column();
        const unseen = viewer.queryByRole('button', { name: en.moderation.actions('Ruby Vex') });
        cleanup();

        const { getByRole } = column({ me: KICKER });
        const opener = getByRole('button', { name: en.moderation.actions('Ruby Vex') });
        const menu = within(document.getElementById(opener.getAttribute('aria-controls') ?? '')!);
        const offered = menu.getAllByRole('menuitem', { hidden: true }).map((item) => item.textContent);
        fireEvent.click(menu.getByRole('menuitem', { name: en.moderation.kick, hidden: true }));
        const dialog = within(getByRole('dialog', { name: en.moderation.kickDialog.title('Ruby Vex') }));

        expect(unseen).toBeNull();
        expect(offered).toEqual([en.moderation.openProfile, en.moderation.message, en.moderation.kick]);
        expect(dialog.getByText(en.moderation.player(3, PLAYERS[0]?.license ?? null))).not.toBeNull();
        expect(getByRole('button', { name: en.moderation.actions(en.online.someone(5)) })).not.toBeNull();
    });

    it('should ban a player from their row, once their profile is written, and give the ban ID', async () => {
        const sent: unknown[] = [];
        vi.stubGlobal(
            'fetch',
            vi.fn(async (input: string, init: RequestInit) => {
                if (init.method === 'POST' && String(input) === '/api/servers/default/bans') {
                    sent.push(JSON.parse(String(init.body)));
                    return Response.json({ code: 'NEW1-2345' });
                }
                return Response.json(String(input).endsWith('/online') ? { players: PLAYERS } : []);
            }),
        );
        const { getByRole, queryByRole, findByText } = column({ me: BANNER });
        const confirming = queryByRole('button', { name: en.moderation.actions(en.online.someone(5)) });
        const opener = getByRole('button', { name: en.moderation.actions('Bastos') });
        const menu = within(document.getElementById(opener.getAttribute('aria-controls') ?? '')!);
        fireEvent.click(menu.getByRole('menuitem', { name: en.moderation.openProfile, hidden: true }));
        fireEvent.click(menu.getByRole('menuitem', { name: en.moderation.ban, hidden: true }));
        const dialog = within(getByRole('dialog', { name: en.bans.dialog.titlePlayer('Bastos') }));
        const dropped = dialog.queryByText(en.bans.dialog.online('Bastos'));
        fireEvent.change(dialog.getByLabelText(en.bans.dialog.reason), { target: { value: 'Aimbot' } });
        fireEvent.click(
            dialog.getByRole('button', { name: en.bans.dialog.submit(en.bans.dialog.lengths.day) }),
        );

        expect(await findByText(en.bans.banned('NEW1-2345'))).not.toBeNull();
        expect(confirming).toBeNull();
        expect(navigate).toHaveBeenCalledWith({ to: '/players/$id', params: { id: '9' } });
        expect(dropped).not.toBeNull();
        expect(sent).toEqual([
            { player: 9, identifiers: [], reason: 'Aimbot', minutes: 1440, scope: 'everyServer' },
        ]);
        // The ban drops them: the column reads who is connected without waiting for its next turn.
        await waitFor(
            () =>
                expect(fetch).toHaveBeenCalledWith('/api/servers/default/players/online', expect.anything()),
            { timeout: 3_000 },
        );
    });

    it('should keep who just left at the foot, by the name they went by, with why and a ban', async () => {
        answering({ [DROP_LOG]: { rows: DROPS, next: null } });
        const words = en.online.left;
        const { findByRole, getByRole, getByLabelText } = column({ me: BANNER });
        const left = await findByRole('region', { name: words.title });
        const rows = rowsOf(left);
        const profile = within(left).getByRole('link', { name: 'Karim Benali' }).getAttribute('href');

        fireEvent.change(getByLabelText(en.online.search), { target: { value: 'zed' } });
        const found = within(left)
            .getAllByRole('link')
            .map((link) => link.textContent);
        fireEvent.click(within(left).getByRole('button', { name: en.bans.dialog.titlePlayer('Zed_62') }));

        expect(rows).toEqual([
            `Karim Benali${words.reason(words.how.kick('1 min'), 'RDM')}${en.moderation.ban}`,
            `Zed_62${words.how.crash('9 min')}${en.moderation.ban}`,
        ]);
        expect(profile).toBe('/players/21');
        expect(found).toEqual(['Zed_62']);
        expect(getByRole('dialog', { name: en.bans.dialog.titlePlayer('Zed_62') })).not.toBeNull();
    });

    it('should say who of them is banned, and offer no second ban', async () => {
        answering({
            [DROP_LOG]: { rows: DROPS, next: null },
            '/api/servers/default/bans': { bans: [{ player: 21 }] },
        });
        const words = en.online.left;
        const { findByRole } = column({ me: BANNER });
        const left = await findByRole('region', { name: words.title });

        await waitFor(() =>
            expect(rowsOf(left)).toEqual([
                `Karim Benali${words.reason(words.how.kick('1 min'), en.bans.profile.banned)}`,
                `Zed_62${words.how.crash('9 min')}${en.moderation.ban}`,
            ]),
        );
    });

    it('should look past the players a stop of FXServer dropped for who left before it', async () => {
        const stopped = drop({
            id: 9,
            at: ago(MINUTE),
            category: 'serverStop',
            player: { id: 40, license: 'license:40', name: 'Still here', label: null },
        });
        answering({
            [DROP_LOG]: { rows: [stopped], next: '9' },
            [`${DROP_LOG}&before=9`]: { rows: DROPS, next: null },
        });
        const { findByRole } = column();
        const left = await findByRole('region', { name: en.online.left.title });

        expect(rowsOf(left)).toHaveLength(2);
    });

    it('should read a departure again once it is written, when the first read came too soon', async () => {
        const answers: Record<string, unknown> = { [DROP_LOG]: { rows: [], next: null } };
        answering(answers);
        const { client, findByRole } = column();
        await waitFor(() => expect(fetch).toHaveBeenCalledWith(DROP_LOG, expect.anything()));
        const reads = () => vi.mocked(fetch).mock.calls.filter(([input]) => input === DROP_LOG).length;
        client.setQueryData(onlineQuery.queryKey, { players: PLAYERS.slice(1) });
        await waitFor(() => expect(reads()).toBe(2));
        answers[DROP_LOG] = { rows: DROPS, next: null };

        const left = await findByRole('region', { name: en.online.left.title }, { timeout: 4_000 });
        expect(within(left).getByRole('link', { name: 'Ruby Vex' })).not.toBeNull();
        expect(reads()).toBe(3);
    });

    it('should fold who just left in this browser, and offer no ban to who may not ban', async () => {
        answering({ [DROP_LOG]: { rows: DROPS, next: null } });
        const { findByRole } = column();
        const left = await findByRole('region', { name: en.online.left.title });
        const buttons = within(left).getAllByRole('button').length;
        fireEvent.click(within(left).getByRole('button', { expanded: true }));
        const listed = within(left).queryAllByRole('listitem').length;

        expect(buttons).toBe(1);
        expect(listed).toBe(0);
        expect(localStorage.getItem(DEPARTURES_KEY)).toBe('folded');
    });

    it('should watch a player from their row, only while the views run and the account may watch', () => {
        const off = column({ me: WATCHER });
        const whileOff = off.queryByRole('button', { name: en.views.watchName('Ruby Vex') });
        cleanup();
        const denied = column({ views: true });
        const withoutPermission = denied.queryByRole('button', { name: en.views.watchName('Ruby Vex') });
        cleanup();

        const { getByRole } = column({ me: WATCHER, views: true });
        fireEvent.click(getByRole('button', { name: en.views.watchName('Ruby Vex') }));

        expect(whileOff).toBeNull();
        expect(withoutPermission).toBeNull();
        expect(getByRole('dialog', { name: en.views.title('Ruby Vex') })).not.toBeNull();
        expect(getByRole('button', { name: en.views.watchName(en.online.someone(5)) })).not.toBeNull();
    });

    it("should record a player's deaths from their row's menu, and stop it for one already marked", async () => {
        const marked: RecordingMark = {
            license: 'license:ffffffffffffffffffffffffffffffffffffffff',
            name: 'Bastos',
            player: 9,
            markedBy: 'grace',
            markedAt: ago(MINUTE),
            note: null,
        };
        const sent: string[] = [];
        vi.stubGlobal(
            'fetch',
            vi.fn(async (input: string, init: RequestInit) => {
                const route = `${init.method ?? 'GET'} ${String(input).replace(/^\/api/, '')}`;
                if (route === 'GET /servers/default/recordings/marks') {
                    return Response.json([marked]);
                }
                if (route.startsWith('PUT /servers/default/recordings/marks/')) {
                    sent.push(`${route} ${String(init.body)}`);
                    return Response.json({ ...marked, license: PLAYERS[0]?.license, note: 'RDM' });
                }
                return Response.json({ code: 'not_found', params: {} }, { status: 404 });
            }),
        );
        const unseen = column({ me: KICKER });
        const items = (name: string) => {
            const opener = unseen.queryByRole('button', { name: en.moderation.actions(name) });
            return opener === null
                ? []
                : within(document.getElementById(opener.getAttribute('aria-controls') ?? '')!)
                      .getAllByRole('menuitem', { hidden: true })
                      .map((item) => item.textContent);
        };
        const withoutPermission = items('Ruby Vex');
        cleanup();

        const { getByRole, getByLabelText } = column({ me: RECORDER });
        const menuOf = (name: string) =>
            within(
                document.getElementById(
                    getByRole('button', { name: en.moderation.actions(name) }).getAttribute(
                        'aria-controls',
                    ) ?? '',
                )!,
            );
        await waitFor(() =>
            expect(
                menuOf('Bastos').getByRole('menuitem', { name: en.recordings.mark.stopAction, hidden: true }),
            ).not.toBeNull(),
        );
        fireEvent.click(
            menuOf('Ruby Vex').getByRole('menuitem', { name: en.recordings.mark.action, hidden: true }),
        );
        const dialog = within(getByRole('dialog', { name: en.recordings.mark.title('Ruby Vex') }));
        fireEvent.change(dialog.getByLabelText(en.recordings.mark.note, { exact: false }), {
            target: { value: ' RDM ' },
        });
        fireEvent.click(dialog.getByRole('button', { name: en.recordings.mark.submit }));

        await waitFor(() => expect(dialog.getByText(en.recordings.mark.marked('Ruby Vex'))).not.toBeNull());
        expect(withoutPermission).not.toContain(en.recordings.mark.action);
        expect(sent).toEqual([
            `PUT /servers/default/recordings/marks/${encodeURIComponent(PLAYERS[0]?.license ?? '')} {"note":"RDM"}`,
        ]);
        expect(getByLabelText(en.recordings.mark.recorded)).not.toBeNull();
    });

    it('should leave the page alone while the players feature is turned off', async () => {
        vi.stubGlobal(
            'fetch',
            vi.fn(async () =>
                Response.json({ code: 'feature_disabled', params: { feature: 'players' } }, { status: 409 }),
            ),
        );
        const { container } = column({ listed: false });

        await waitFor(() => expect(container.innerHTML).toBe(''));
    });
});
