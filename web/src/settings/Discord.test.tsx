import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import type { DiscordSettings } from '../api/generated/DiscordSettings';
import type { User } from '../api/generated/User';
import { en } from '../i18n/english';
import { openSettings } from './fixtures';

const words = en.settings.discord;
const items = en.settings.items;

const STORED: DiscordSettings = {
    clientId: '1100000000000000001',
    guildId: '1200000000000000002',
    panelAddress: 'https://panel.example.com',
    redirectUri: 'https://panel.example.com/api/auth/discord/callback',
    version: 3,
    updatedAt: '2026-12-03T18:04:00Z',
    lastSync: null,
};

const ADA: User = {
    id: 4,
    username: 'ada.lovelace',
    isOwner: false,
    permissions: '20000000',
    ownPermissions: '0',
    servers: null,
    roles: [],
    discordRoles: [],
    discordId: '500000000000000001',
    mustChangePassword: false,
    twoFactor: false,
    version: 1,
    createdAt: '2026-12-01T10:00:00Z',
    lastLoginAt: null,
};

/** The Discord category over a server that holds `now`, each save kept in the list returned. */
const serve = (now: DiscordSettings | null) => {
    const sent: unknown[] = [];
    let forgotten = false;
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string, init: RequestInit) => {
            const route = `${init.method ?? 'GET'} ${String(input).replace(/^\/api/, '')}`;
            if (route === 'GET /settings/discord') {
                return Response.json(forgotten ? null : now);
            }
            if (route === 'PUT /settings/discord') {
                const body = JSON.parse(String(init.body)) as Record<string, string>;
                sent.push(body);
                return Response.json({ ...STORED, ...body, version: (now?.version ?? 0) + 1 });
            }
            if (route === 'DELETE /settings/discord') {
                forgotten = true;
                return new Response(null, { status: 204 });
            }
            if (route === 'GET /users') {
                return Response.json([ADA]);
            }
            if (route === 'GET /roles') {
                return Response.json([]);
            }
            return Response.json({ code: 'not_found', params: {} }, { status: 404 });
        }),
    );
    return sent;
};

const field = (label: string) => screen.getByLabelText<HTMLInputElement>(label);
const save = () => fireEvent.click(screen.getByRole('button', { name: en.settings.bar.save }));

describe('Discord sign-in settings', () => {
    beforeAll(() => {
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

    it('should walk through the setup and send both secrets on the first save', async () => {
        const sent = serve(null);
        await openSettings('/settings/discord');

        expect(await screen.findByText(words.steps.title)).not.toBeNull();
        fireEvent.change(field(items.discordApplication.label), { target: { value: '1100000000000000001' } });
        fireEvent.change(field(items.discordSecret.label), { target: { value: 'secret' } });
        fireEvent.change(field(items.discordBot.label), { target: { value: 'token' } });
        fireEvent.change(field(items.discordGuild.label), { target: { value: '1200000000000000002' } });
        fireEvent.change(field(items.discordAddress.label), {
            target: { value: 'https://panel.example.com' },
        });
        expect(field(items.discordRedirect.label).value).toBe(
            'https://panel.example.com/api/auth/discord/callback',
        );
        save();

        await waitFor(() => expect(sent).toHaveLength(1));
        expect(sent[0]).toEqual({
            clientId: '1100000000000000001',
            guildId: '1200000000000000002',
            panelAddress: 'https://panel.example.com',
            clientSecret: 'secret',
            botToken: 'token',
        });
        expect(await screen.findByText(words.turnedOn)).not.toBeNull();
    });

    it('should keep the stored secrets unless one is replaced, and list the staff on Discord', async () => {
        const sent = serve(STORED);
        await openSettings('/settings/discord');

        expect(await screen.findAllByText(en.settings.secret.saved)).toHaveLength(2);
        fireEvent.click(
            screen.getByRole('button', { name: en.settings.secret.replaceThe(words.secretNames.botToken) }),
        );
        fireEvent.change(field(items.discordBot.label), { target: { value: 'new-token' } });
        save();

        await waitFor(() => expect(sent).toHaveLength(1));
        expect(sent[0]).toEqual({
            clientId: STORED.clientId,
            guildId: STORED.guildId,
            panelAddress: STORED.panelAddress,
            botToken: 'new-token',
            version: 3,
        });
        const staff = screen.getByRole('region', { name: words.staff });
        expect(within(staff).getByText('ada.lovelace')).not.toBeNull();
        expect(within(staff).getByText(words.noAccess)).not.toBeNull();
    });

    it('should say nothing more of the last save once it is turned off', async () => {
        serve(STORED);
        await openSettings('/settings/discord');
        fireEvent.change(await screen.findByLabelText(items.discordApplication.label), {
            target: { value: '1100000000000000009' },
        });
        save();
        expect(await screen.findByText(words.saved)).not.toBeNull();

        fireEvent.click(screen.getByRole('button', { name: words.turnOff.button }));
        fireEvent.click(await screen.findByRole('button', { name: words.turnOff.submit }));
        expect(await screen.findByText(words.steps.title)).not.toBeNull();
        expect(screen.queryByText(words.saved)).toBeNull();
    });

    it('should say when Discord refused the last reading of the roles', async () => {
        serve({ ...STORED, lastSync: { at: '2026-12-06T14:32:00Z', failure: 'botToken' } });
        await openSettings('/settings/discord');

        expect(await screen.findByText(/Discord refused the bot’s token/)).not.toBeNull();
        expect(screen.getByText(words.keptMeanwhile)).not.toBeNull();
    });
});
