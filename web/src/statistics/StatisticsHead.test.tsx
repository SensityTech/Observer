import {
    createMemoryHistory,
    createRootRoute,
    createRoute,
    createRouter,
    Outlet,
    RouterProvider,
} from '@tanstack/react-router';
import { act, cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import type { Me } from '../api/generated/Me';
import { Permission } from '../api/generated/Permission';
import { MeContext } from '../auth/me';
import { en } from '../i18n/en';
import { I18nProvider } from '../i18n/I18nProvider';
import { parseStatisticsSearch } from './search';
import { StatisticsHead, type View } from './StatisticsHead';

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

const head = async (me: Me, path: string, view: View) => {
    const root = createRootRoute({ component: Outlet });
    const shown = () => <StatisticsHead view={view} search={parseStatisticsSearch({})} />;
    const router = createRouter({
        routeTree: root.addChildren([
            createRoute({ getParentRoute: () => root, path: '/statistics', component: shown }),
            createRoute({ getParentRoute: () => root, path: '/statistics/stability', component: shown }),
            createRoute({ getParentRoute: () => root, path: '/players', component: () => null }),
        ]),
        history: createMemoryHistory({ initialEntries: [path] }),
    });
    render(
        <I18nProvider>
            <MeContext value={me}>
                <RouterProvider router={router} />
            </MeContext>
        </I18nProvider>,
    );
    await act(() => new Promise((resolve) => setTimeout(resolve, 0)));
    return within(screen.getByRole('navigation', { name: en.statistics.tabs.label }));
};

const words = en.statistics.tabs;

describe('StatisticsHead', () => {
    afterEach(cleanup);

    it('should list every view the account opens, the stability one current on its own address', async () => {
        const nav = await head(
            account(Permission.DashboardView, Permission.DropsView, Permission.PlayersView),
            '/statistics/stability?range=30d',
            'stability',
        );

        expect(nav.getAllByRole('link').map((link) => link.textContent)).toEqual([
            words.timeline,
            words.measures,
            words.insights,
            words.stability,
            words.players,
        ]);
        expect(nav.getByRole('link', { name: words.stability }).getAttribute('aria-current')).toBe('page');
        expect(nav.getByRole('link', { name: words.measures }).getAttribute('href')).toBe(
            '/statistics?tab=measures',
        );
    });

    it('should leave the views of the dashboard out for who sees only the drops', async () => {
        const nav = await head(account(Permission.DropsView), '/statistics/stability', 'stability');

        expect(nav.getAllByRole('link').map((link) => link.textContent)).toEqual([words.stability]);
    });

    it('should leave the stability view out for who may not see the drops', async () => {
        const nav = await head(account(Permission.DashboardView), '/statistics?tab=measures', 'measures');

        expect(nav.queryByRole('link', { name: words.stability })).toBeNull();
        expect(nav.getByRole('link', { name: words.measures }).getAttribute('aria-current')).toBe('page');
    });
});
