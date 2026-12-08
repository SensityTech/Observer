import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import { meQuery } from '../api/auth';
import { send } from '../api/client';
import type { Me } from '../api/generated/Me';
import { saveSessionKey } from '../api/session';
import { en } from '../i18n/en';
import { I18nProvider } from '../i18n/I18nProvider';
import { ReauthDialog } from './ReauthDialog';

const ADA: Me = {
    id: 4,
    username: 'ada.lovelace',
    isOwner: false,
    permissions: '80',
    mustChangePassword: false,
    twoFactor: false,
    mustSetUpTwoFactor: false,
    discord: true,
};

const mount = () => {
    const client = new QueryClient();
    client.setQueryData(meQuery.queryKey, ADA);
    render(
        <I18nProvider>
            <QueryClientProvider client={client}>
                <ReauthDialog />
            </QueryClientProvider>
        </I18nProvider>,
    );
};

describe('Confirming who one is through Discord', () => {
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
        window.history.replaceState(null, '', '/');
    });

    it('should send a Discord account to Discord, to come back to this page', async () => {
        window.history.replaceState(null, '', '/settings/users?tab=1');
        saveSessionKey('key');
        const sent: unknown[] = [];
        const assign = vi.fn();
        vi.stubGlobal('location', {
            ...window.location,
            assign,
            pathname: '/settings/users',
            search: '?tab=1',
        });
        vi.stubGlobal(
            'fetch',
            vi.fn(async (input: string, init: RequestInit) => {
                if (String(input) === '/api/auth/discord/reauth') {
                    sent.push(JSON.parse(String(init.body)));
                    return Response.json({ url: 'https://discord.com/oauth2/authorize?x' });
                }
                return Response.json({ code: 'reauth_required', params: {} }, { status: 403 });
            }),
        );
        mount();

        void send('POST', '/users').catch(() => {});
        fireEvent.click(await screen.findByRole('button', { name: en.reauth.discordSubmit }));

        await waitFor(() => expect(assign).toHaveBeenCalledWith('https://discord.com/oauth2/authorize?x'));
        expect(sent).toEqual([{ returnTo: '/settings/users?tab=1' }]);
        expect(screen.queryByLabelText(en.reauth.password)).toBeNull();
    });

    it('should say why, once back from a confirmation Discord refused', async () => {
        window.history.replaceState(null, '', '/settings#discord-error=discord_other_account');
        mount();

        expect(await screen.findByText(en.errors.discord_other_account)).not.toBeNull();
        expect(window.location.hash).toBe('');
    });
});
