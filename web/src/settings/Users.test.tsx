import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import type { DiscordRole } from '../api/generated/DiscordRole';
import type { PermissionInfo } from '../api/generated/PermissionInfo';
import type { Role } from '../api/generated/Role';
import type { ServerList } from '../api/generated/ServerList';
import type { User } from '../api/generated/User';
import { en } from '../i18n/en';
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
    roles: [],
    discordRoles: [7],
    discordId: '500000000000000001',
    mustChangePassword: false,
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

const ONE_SERVER: ServerList = { servers: [server('default', 'Server')], several: false };

const serve = (servers = ONE_SERVER) => {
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
                            roles: [],
                            discordRoles: [],
                            discordId: null,
                            version: 1,
                            createdAt: '2026-12-01T10:00:00Z',
                            lastLoginAt: null,
                        },
                        ADA,
                    ]);
                case 'GET /roles':
                    return Response.json([MODERATORS]);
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
                    return Response.json(
                        { ...MODERATORS, id: 8, name: 'Support', discordLinks: [], version: 1, holders: 0 },
                        { status: 201 },
                    );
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

describe('Roles in Users and permissions', () => {
    beforeAll(() => {
        // jsdom has the element but not its modal methods.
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
        });
        await openSettings('/settings/users');

        fireEvent.click(await screen.findByRole('button', { name: words.add }));
        const dialog = within(await screen.findByRole('dialog'));
        fireEvent.change(dialog.getByLabelText(words.dialog.name), { target: { value: 'Support' } });
        fireEvent.click(await dialog.findByRole('button', { name: words.dialog.reach.some }));
        fireEvent.click(dialog.getByRole('button', { name: words.dialog.create }));
        expect(await dialog.findByText(words.dialog.chooseServer)).not.toBeNull();
        fireEvent.click(dialog.getByLabelText('Test'));
        fireEvent.click(dialog.getByRole('button', { name: words.dialog.create }));

        await waitFor(() => expect(sent).toHaveLength(1));
        expect(sent[0]).toEqual({
            route: 'POST /roles',
            body: { name: 'Support', permissions: '0', servers: ['test'] },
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
