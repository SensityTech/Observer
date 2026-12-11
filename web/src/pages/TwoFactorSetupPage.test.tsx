/// <reference types="vitest/jsdom" />
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { createMemoryHistory, createRootRoute, createRouter, RouterProvider } from '@tanstack/react-router';
import { cleanup, render, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { meQuery } from '../api/auth';
import type { Me } from '../api/generated/Me';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { TwoFactorSetupPage } from './TwoFactorSetupPage';

const account = (discord: boolean): Me => ({
    id: 2,
    username: discord ? 'grace.hopper' : 'grace',
    isOwner: false,
    permissions: '100',
    mustChangePassword: false,
    discord,
    twoFactor: false,
    mustSetUpTwoFactor: true,
});

/** The page the panel opens on for `me` while the owner asks for two-factor authentication. */
const page = (me: Me) => {
    const queryClient = new QueryClient();
    queryClient.setQueryData(meQuery.queryKey, me);
    const root = createRootRoute({ component: TwoFactorSetupPage });
    const router = createRouter({ routeTree: root, history: createMemoryHistory({ initialEntries: ['/'] }) });
    return render(
        <QueryClientProvider client={queryClient}>
            <I18nProvider>
                <RouterProvider router={router} />
            </I18nProvider>
        </QueryClientProvider>,
    );
};

describe('TwoFactorSetupPage', () => {
    beforeEach(() => {
        vi.stubGlobal('scrollTo', () => {});
        vi.stubGlobal('matchMedia', () => ({
            matches: true,
            addEventListener: () => {},
            removeEventListener: () => {},
        }));
    });

    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('should tell an account that signs in with Discord to turn it on there, as it has nothing to set up here', async () => {
        const { findByRole } = page(account(true));

        const main = await findByRole('main');
        expect(within(main).getByText(en.twoFactorRequired.discordLead)).not.toBeNull();
        expect(
            within(main).getByRole('button', { name: en.twoFactorRequired.discordSignOut }),
        ).not.toBeNull();
        expect(within(main).queryByRole('button', { name: en.myAccount.twoFactor.setUp })).toBeNull();
    });

    it('should offer an account with a password to set it up here', async () => {
        const { findByRole } = page(account(false));

        const main = await findByRole('main');
        expect(within(main).getByText(en.twoFactorRequired.lead)).not.toBeNull();
        expect(within(main).getByRole('button', { name: en.myAccount.twoFactor.setUp })).not.toBeNull();
    });
});
