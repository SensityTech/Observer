import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import type { Me } from '../api/generated/Me';
import { Permission } from '../api/generated/Permission';
import { MeContext } from '../auth/me';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { DEFAULT_SERVER, setCurrentPlace, setCurrentServer } from '../servers/current';
import { WatchButton } from './WatchButton';

const account = (...held: bigint[]): Me => ({
    id: 2,
    username: 'kenji',
    isOwner: false,
    permissions: held.reduce((mask, permission) => mask | permission, 0n).toString(16),
    mustChangePassword: false,
    twoFactor: false,
    mustSetUpTwoFactor: false,
    discord: false,
});

/**
 * The button for `me`, the server answering that the views run or not, and that the owner set up
 * LiveKit or not; the paths asked, in order, and what has the owner forget the LiveKit server.
 */
const button = async (me: Me, running: boolean, livekit = true) => {
    const asked: string[] = [];
    const status = { running, livekit };
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: RequestInfo | URL) => {
            const url = new URL(String(input), 'http://localhost');
            asked.push(url.pathname);
            return url.pathname.endsWith('/views/status')
                ? Response.json(status)
                : Response.json({ code: 'feature_disabled', params: { feature: 'views' } }, { status: 404 });
        }),
    );
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
        <I18nProvider>
            <QueryClientProvider client={client}>
                <MeContext value={me}>
                    <WatchButton watched={{ netId: 4, name: 'Ada' }} />
                </MeContext>
            </QueryClientProvider>
        </I18nProvider>,
    );
    await act(() => new Promise((resolve) => setTimeout(resolve, 0)));
    const forget = () => {
        status.livekit = false;
        return act(() => client.refetchQueries());
    };
    return { asked, forget };
};

describe('WatchButton', () => {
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
        setCurrentServer(DEFAULT_SERVER);
    });

    it('should offer to watch once the server says the views run, without reading the views under way', async () => {
        const { asked } = await button(account(Permission.PlayersView, Permission.PlayersWatch), true);

        expect(await screen.findByRole('button', { name: en.views.watch })).not.toBeNull();
        expect(asked).toEqual(['/api/servers/default/views/status']);
    });

    it('should offer nothing while the views are off, and ask nothing that the server refuses', async () => {
        const { asked } = await button(account(Permission.PlayersView, Permission.PlayersWatch), false);
        await waitFor(() => expect(asked).toHaveLength(1));

        expect(screen.queryByRole('button')).toBeNull();
        expect(asked).toEqual(['/api/servers/default/views/status']);
    });

    it('should offer nothing while the owner has not set up the LiveKit server the views go through', async () => {
        const { asked } = await button(account(Permission.PlayersView, Permission.PlayersWatch), true, false);
        await waitFor(() => expect(asked).toHaveLength(1));

        expect(screen.queryByRole('button')).toBeNull();
    });

    it('should leave a view open once the owner has forgotten the LiveKit server, as it goes on', async () => {
        const { forget } = await button(account(Permission.PlayersView, Permission.PlayersWatch), true);
        fireEvent.click(await screen.findByRole('button', { name: en.views.watch }));
        await forget();

        expect(screen.getByRole('dialog', { name: en.views.title('Ada') })).toBeTruthy();
        fireEvent.click(screen.getAllByRole('button', { name: en.views.close }).at(-1)!);
        expect(screen.queryByRole('button')).toBeNull();
    });

    it("should offer nothing on a node's server, whose view the hub cannot pass on", async () => {
        setCurrentPlace({ node: 'paris', server: 'default' });
        const { asked } = await button(account(Permission.PlayersView, Permission.PlayersWatch), true);

        expect(screen.queryByRole('button')).toBeNull();
        expect(asked).toEqual([]);
    });

    it('should ask nothing for an account that may not watch', async () => {
        const { asked } = await button(account(Permission.PlayersView), true);

        expect(screen.queryByRole('button')).toBeNull();
        expect(asked).toEqual([]);
    });
});
