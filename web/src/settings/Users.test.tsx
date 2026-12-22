import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import type { DiscordRole } from '../api/generated/DiscordRole';
import type { PermissionInfo } from '../api/generated/PermissionInfo';
import type { Role } from '../api/generated/Role';
import { Permission } from '../api/generated/Permission';
import type { ServerList } from '../api/generated/ServerList';
import type { User } from '../api/generated/User';
import { formatPermissions } from '../auth/permissions';
import { en } from '../i18n/english';
import { OWNER, openSettings } from './fixtures';

const words = en.users.roles;

const CATALOG: PermissionInfo[] = [
    { bit: 14, key: 'playersView', area: 'players', danger: 'sensitive', implies: '10000' },
    { bit: 16, key: 'dropsView', area: 'drops', danger: 'normal', implies: '0' },
    { bit: 29, key: 'playersKick', area: 'players', danger: 'sensitive', implies: '4000' },
];

const MODERATORS: Role = {
    id: 7,
    name: 'Moderators',
    permissions: '20014000',
    holders: 1,
    discordLinks: ['300'],
    servers: null,
    version: 2,
    createdAt: '2026-12-01T10:00:00Z',
};

const DISCORD_ROLES: DiscordRole[] = [
    { id: '400', name: 'Admin', color: 0xe74c3c, position: 2, managed: false, everyone: false },
    { id: '300', name: 'Moderator', color: 0x3498db, position: 1, managed: false, everyone: false },
    { id: '1200', name: '@everyone', color: 0, position: 0, managed: false, everyone: true },
];

const ADA: User = {
    id: 4,
    username: 'ada.lovelace',
    isOwner: false,
    permissions: '20014000',
    ownPermissions: '0',
    servers: null,
    roles: [],
    discordRoles: [7],
    discordId: '500000000000000001',
    mustChangePassword: false,
    twoFactor: false,
    version: 1,
    createdAt: '2026-12-01T10:00:00Z',
    lastLoginAt: null,
};

const GRACE: User = {
    id: 5,
    username: 'grace',
    isOwner: false,
    permissions: '14000',
    ownPermissions: '4000',
    servers: ['test'],
    roles: [],
    discordRoles: [],
    discordId: null,
    mustChangePassword: false,
    twoFactor: false,
    version: 1,
    createdAt: '2026-12-01T10:00:00Z',
    lastLoginAt: null,
};

const server = (id: string, name: string) => ({
    id,
    name,
    version: 1,
    createdAt: '2026-12-01T10:00:00Z',
    state: 'online' as const,
    permissions: '1',
});

const ONE_SERVER: ServerList = { servers: [server('default', 'Server')], several: false, hub: false };

const serve = (servers = ONE_SERVER, roles: Role[] | null = [MODERATORS]) => {
    const sent: { route: string; body: unknown }[] = [];
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string, init: RequestInit) => {
            const route = `${init.method ?? 'GET'} ${String(input).replace(/^\/api/, '')}`;
            const body = init.body === undefined ? undefined : (JSON.parse(String(init.body)) as unknown);
            if (init.method !== undefined && init.method !== 'GET') {
                sent.push({ route, body });
            }
            switch (route) {
                case 'GET /users':
                    return Response.json([
                        {
                            ...OWNER,
                            ownPermissions: '0',
                            servers: null,
                            roles: [],
                            discordRoles: [],
                            discordId: null,
                            version: 1,
                            createdAt: '2026-12-01T10:00:00Z',
                            lastLoginAt: null,
                        },
                        ADA,
                        GRACE,
                    ]);
                case 'GET /roles':
                    return roles === null
                        ? Response.json({ code: 'internal', params: {} }, { status: 500 })
                        : Response.json(roles);
                case 'GET /servers':
                    return Response.json(servers);
                case 'GET /permissions':
                    return Response.json(CATALOG);
                case 'GET /settings/discord':
                    return Response.json({
                        clientId: '1',
                        guildId: '1200',
                        panelAddress: 'https://panel.example.com',
                        redirectUri: '',
                        version: 1,
                        updatedAt: '2026-12-01T10:00:00Z',
                        lastSync: null,
                    });
                case 'GET /settings/discord/roles':
                    return Response.json(DISCORD_ROLES);
                case 'POST /roles':
                    return roles?.some((role) => role.name === (body as { name: string }).name)
                        ? Response.json({ code: 'name_taken', params: {} }, { status: 409 })
                        : Response.json(
                              {
                                  ...MODERATORS,
                                  id: 8,
                                  name: 'Support',
                                  discordLinks: [],
                                  version: 1,
                                  holders: 0,
                              },
                              { status: 201 },
                          );
                case 'POST /users':
                    return Response.json(
                        { user: { ...GRACE, id: 6, username: 'linus' }, temporaryPassword: 'x'.repeat(20) },
                        { status: 201 },
                    );
                case 'PATCH /users/5':
                    return Response.json({ ...GRACE, servers: null, version: 2 });
                case 'PUT /roles/8/discord':
                    return Response.json({
                        ...MODERATORS,
                        id: 8,
                        name: 'Support',
                        discordLinks: ['400'],
                        version: 2,
                        holders: 0,
                    });
                default:
                    return Response.json({ code: 'not_found', params: {} }, { status: 404 });
            }
        }),
    );
    return sent;
};

const timesRead = (path: string) =>
    vi.mocked(fetch).mock.calls.filter(([input]) => String(input) === `/api${path}`).length;

describe('Roles in Users and permissions', () => {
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

    it('should list each role with the Discord roles that give it, and a Discord account with its roles', async () => {
        serve();
        await openSettings('/settings/users');

        const roles = await screen.findByRole('table', { name: words.caption });
        expect(within(roles).getByText('Moderators')).not.toBeNull();
        expect(await within(roles).findByText('Moderator')).not.toBeNull();
        const accounts = screen.getByRole('table', { name: en.users.caption });
        const row = within(accounts).getByText('ada.lovelace').closest('tr');
        expect(row).not.toBeNull();
        expect(within(row as HTMLElement).getByText(en.users.discord)).not.toBeNull();
        expect(within(row as HTMLElement).getByText('Moderators')).not.toBeNull();
    });

    it('should limit a new role to the servers ticked, and to one at least', async () => {
        const sent = serve({
            servers: [server('default', 'Los Santos'), server('test', 'Test')],
            several: true,
            hub: false,
        });
        await openSettings('/settings/users');

        fireEvent.click(await screen.findByRole('button', { name: words.add }));
        const dialog = within(await screen.findByRole('dialog'));
        fireEvent.change(dialog.getByLabelText(words.dialog.name), { target: { value: 'Support' } });
        fireEvent.click(await dialog.findByRole('button', { name: en.users.serversChoice.reach.some }));
        fireEvent.click(dialog.getByRole('button', { name: words.dialog.create }));
        expect(await dialog.findByText(en.users.serversChoice.choose)).not.toBeNull();
        fireEvent.click(dialog.getByLabelText('Test'));
        fireEvent.click(dialog.getByRole('button', { name: words.dialog.create }));

        await waitFor(() => expect(sent).toHaveLength(1));
        expect(sent[0]).toEqual({
            route: 'POST /roles',
            body: { name: 'Support', permissions: '0', servers: ['test'] },
        });
    });

    it('should say where an account limited to some servers holds its own permissions', async () => {
        serve({
            servers: [server('default', 'Los Santos'), server('test', 'Test')],
            several: true,
            hub: false,
        });
        await openSettings('/settings/users');

        const accounts = await screen.findByRole('table', { name: en.users.caption });
        const row = within(accounts).getByText('grace').closest('tr') as HTMLElement;
        expect(await within(row).findByText(en.users.onServers('Test'))).not.toBeNull();
        const ada = within(accounts).getByText('ada.lovelace').closest('tr') as HTMLElement;
        expect(within(ada).queryByText(/only$/)).toBeNull();
    });

    it('should limit a new account to the servers ticked, and to one at least', async () => {
        const sent = serve({
            servers: [server('default', 'Los Santos'), server('test', 'Test')],
            several: true,
            hub: false,
        });
        await openSettings('/settings/users');

        fireEvent.click(await screen.findByRole('button', { name: en.users.add }));
        const dialog = within(await screen.findByRole('dialog'));
        fireEvent.change(dialog.getByLabelText(en.users.create.username), { target: { value: 'linus' } });
        fireEvent.click(await dialog.findByRole('button', { name: en.users.serversChoice.reach.some }));
        fireEvent.click(dialog.getByRole('button', { name: en.users.create.submit }));
        expect(await dialog.findByText(en.users.serversChoice.choose)).not.toBeNull();
        fireEvent.click(dialog.getByLabelText('Test'));
        fireEvent.click(dialog.getByRole('button', { name: en.users.create.submit }));

        await waitFor(() => expect(sent).toHaveLength(1));
        expect(sent[0]).toEqual({
            route: 'POST /users',
            body: { username: 'linus', permissions: '0', servers: ['test'], roles: [] },
        });
    });

    it('should give a new account the roles ticked', async () => {
        const sent = serve();
        await openSettings('/settings/users');

        fireEvent.click(await screen.findByRole('button', { name: en.users.add }));
        const dialog = within(await screen.findByRole('dialog'));
        fireEvent.change(dialog.getByLabelText(en.users.create.username), { target: { value: 'linus' } });
        fireEvent.click(await dialog.findByLabelText(/^Moderators/));
        const read = timesRead('/roles');
        fireEvent.click(dialog.getByRole('button', { name: en.users.create.submit }));

        await waitFor(() => expect(sent).toHaveLength(1));
        expect(sent[0]).toEqual({
            route: 'POST /users',
            body: { username: 'linus', permissions: '0', servers: null, roles: [7] },
        });
        // The roles say how many accounts hold them.
        await waitFor(() => expect(timesRead('/roles')).toBe(read + 1));
    });

    it('should say that the roles could not be read rather than leave them out of a new account', async () => {
        serve(ONE_SERVER, null);
        await openSettings('/settings/users');

        fireEvent.click(await screen.findByRole('button', { name: en.users.add }));
        const dialog = within(await screen.findByRole('dialog'));

        expect(await dialog.findByText(words.loadFailed)).not.toBeNull();
    });

    it('should start a new role from a ready-made one, and keep the name typed over it', async () => {
        const sent = serve(ONE_SERVER, []);
        await openSettings('/settings/users');

        fireEvent.click(await screen.findByRole('button', { name: words.start.ready.moderator.name }));
        const dialog = within(await screen.findByRole('dialog'));
        const name = dialog.getByLabelText<HTMLInputElement>(words.dialog.name);
        expect(name.value).toBe(words.start.ready.moderator.name);
        fireEvent.change(name, { target: { value: 'Night team' } });
        fireEvent.change(dialog.getByLabelText(words.start.label), { target: { value: 'support' } });
        expect(name.value).toBe('Night team');
        expect(dialog.getByText(words.start.ready.support.about)).not.toBeNull();
        await dialog.findByLabelText(en.permissions.playersView.name);
        fireEvent.click(dialog.getByRole('button', { name: words.dialog.create }));

        await waitFor(() => expect(sent).toHaveLength(1));
        const { DashboardView, PlayersView, DropsView, PlayersMessage, LogsView } = Permission;
        expect(sent[0]).toEqual({
            route: 'POST /roles',
            body: {
                name: 'Night team',
                permissions: formatPermissions(
                    DashboardView | PlayersView | DropsView | PlayersMessage | LogsView,
                ),
                servers: null,
            },
        });
    });

    it('should start a ready-made role with only what its editor may give', async () => {
        const sent = serve(ONE_SERVER, []);
        const { DashboardView, LogsView, UsersManage } = Permission;
        const me = {
            ...OWNER,
            isOwner: false,
            permissions: formatPermissions(UsersManage | DashboardView | LogsView),
        };
        await openSettings('/settings/users', { me });

        fireEvent.click(await screen.findByRole('button', { name: words.start.ready.support.name }));
        const dialog = within(await screen.findByRole('dialog'));
        await dialog.findByLabelText(en.permissions.playersView.name);
        fireEvent.click(dialog.getByRole('button', { name: words.dialog.create }));

        await waitFor(() => expect(sent).toHaveLength(1));
        expect(sent[0]).toEqual({
            route: 'POST /roles',
            body: {
                name: words.start.ready.support.name,
                permissions: formatPermissions(DashboardView | LogsView),
                servers: null,
            },
        });
    });

    it('should say on its name that another role has it, not an account', async () => {
        serve();
        await openSettings('/settings/users');

        fireEvent.click(await screen.findByRole('button', { name: words.add }));
        const dialog = within(await screen.findByRole('dialog'));
        const name = dialog.getByLabelText(words.dialog.name);
        fireEvent.change(name, { target: { value: 'Moderators' } });
        fireEvent.click(dialog.getByRole('button', { name: words.dialog.create }));

        expect(await dialog.findByText(words.dialog.nameTaken)).not.toBeNull();
        expect(name.getAttribute('aria-invalid')).toBe('true');
        expect(dialog.queryByText(en.errors.name_taken)).toBeNull();
    });

    it('should copy a role where it holds, without the Discord roles that give it', async () => {
        const sent = serve(
            { servers: [server('default', 'Los Santos'), server('test', 'Test')], several: true, hub: false },
            [{ ...MODERATORS, servers: ['test'] }],
        );
        await openSettings('/settings/users');

        fireEvent.click(await screen.findByRole('button', { name: words.copyFor('Moderators') }));
        const dialog = within(await screen.findByRole('dialog'));
        const name = words.start.copyName('Moderators');
        expect(dialog.getByLabelText<HTMLInputElement>(words.dialog.name).value).toBe(name);
        fireEvent.click(dialog.getByRole('button', { name: words.dialog.create }));

        await waitFor(() => expect(sent).toHaveLength(1));
        expect(sent[0]).toEqual({
            route: 'POST /roles',
            body: { name, permissions: '20014000', servers: ['test'] },
        });
    });

    it('should open an account limited to some servers with them ticked, and widen it to every one', async () => {
        const sent = serve({
            servers: [server('default', 'Los Santos'), server('test', 'Test')],
            several: true,
            hub: false,
        });
        await openSettings('/settings/users');

        const accounts = await screen.findByRole('table', { name: en.users.caption });
        const row = within(within(accounts).getByText('grace').closest('tr') as HTMLElement);
        fireEvent.click(row.getByRole('button', { name: en.users.actionsFor('grace') }));
        fireEvent.click(row.getByRole('menuitem', { name: en.users.edit, hidden: true }));
        const dialog = within(await screen.findByRole('dialog'));
        const test = await dialog.findByLabelText<HTMLInputElement>('Test');
        expect(test.checked).toBe(true);
        expect(dialog.getByLabelText<HTMLInputElement>('Los Santos').checked).toBe(false);
        fireEvent.click(dialog.getByRole('button', { name: en.users.serversChoice.reach.every }));
        fireEvent.click(dialog.getByRole('button', { name: en.users.editDialog.submit }));

        await waitFor(() => expect(sent).toHaveLength(1));
        expect(sent[0]).toEqual({
            route: 'PATCH /users/5',
            body: { permissions: '4000', servers: null, roles: [], version: 1 },
        });
    });

    it('should make a role, then link it to a Discord role', async () => {
        const sent = serve();
        await openSettings('/settings/users');

        fireEvent.click(await screen.findByRole('button', { name: words.add }));
        const dialog = within(await screen.findByRole('dialog'));
        fireEvent.change(dialog.getByLabelText(words.dialog.name), { target: { value: 'Support' } });
        const pick = await dialog.findByLabelText<HTMLSelectElement>(words.dialog.links);
        await waitFor(() => expect(pick.disabled).toBe(false));
        fireEvent.change(pick, { target: { value: '400' } });
        expect(dialog.getByText('Admin')).not.toBeNull();
        fireEvent.click(dialog.getByRole('button', { name: words.dialog.create }));

        await waitFor(() => expect(sent).toHaveLength(2));
        expect(sent[0]).toEqual({
            route: 'POST /roles',
            body: { name: 'Support', permissions: '0', servers: null },
        });
        expect(sent[1]).toEqual({ route: 'PUT /roles/8/discord', body: { links: ['400'], version: 1 } });
        expect(await screen.findByText(words.created('Support'))).not.toBeNull();
    });
});
