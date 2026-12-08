import {
    createMemoryHistory,
    createRootRoute,
    createRoute,
    createRouter,
    Outlet,
    RouterProvider,
    useSearch,
} from '@tanstack/react-router';
import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import type { Me } from '../api/generated/Me';
import { Permission } from '../api/generated/Permission';
import { MeContext } from '../auth/me';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { parseStatisticsSearch } from './search';
import { StatisticsHead } from './StatisticsHead';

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

/** The head on the statistics' own address, its view read from it as the page does. */
function StatisticsAt() {
    const search = parseStatisticsSearch(useSearch({ strict: false }));
    return <StatisticsHead view={search.tab ?? 'timeline'} search={search} />;
}

const navigation = () => within(screen.getByRole('navigation', { name: en.statistics.tabs.label }));

/** The head at the last of `entries`, each view on the route it lives on, as the panel has them. */
const head = async (me: Me, ...entries: string[]) => {
    const root = createRootRoute({ component: Outlet });
    const router = createRouter({
        routeTree: root.addChildren([
            createRoute({ getParentRoute: () => root, path: '/statistics', component: StatisticsAt }),
            createRoute({
                getParentRoute: () => root,
                path: '/statistics/stability',
                component: () => <StatisticsHead view="stability" />,
            }),
            createRoute({ getParentRoute: () => root, path: '/players', component: () => null }),
        ]),
        history: createMemoryHistory({ initialEntries: entries, initialIndex: entries.length - 1 }),
    });
    render(
        <I18nProvider>
            <MeContext value={me}>
                <RouterProvider router={router} />
            </MeContext>
        </I18nProvider>,
    );
    await settle();
    return {
        nav: navigation(),
        router,
        open: async (name: string) => {
            fireEvent.click(navigation().getByRole('link', { name }));
            await settle();
        },
        back: async () => {
            router.history.back();
            await settle();
        },
    };
};

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

const EVERYTHING = [Permission.DashboardView, Permission.DropsView, Permission.PlayersView];

const words = en.statistics.tabs;

describe('StatisticsHead', () => {
    afterEach(cleanup);

    it('should list every view the account opens, the stability one current on its own address', async () => {
        const { nav } = await head(account(...EVERYTHING), '/statistics/stability?range=30d');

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
        const { nav } = await head(account(Permission.DropsView), '/statistics/stability');

        expect(nav.getAllByRole('link').map((link) => link.textContent)).toEqual([words.stability]);
    });

    it('should leave the stability view out for who may not see the drops', async () => {
        const { nav } = await head(account(Permission.DashboardView), '/statistics?tab=measures');

        expect(nav.queryByRole('link', { name: words.stability })).toBeNull();
        expect(nav.getByRole('link', { name: words.measures }).getAttribute('aria-current')).toBe('page');
    });

    it('should leave a step Back returns to when going to the stability view, the timeline kept', async () => {
        const { router, open, back } = await head(account(...EVERYTHING), '/players', '/statistics?range=7d');

        await open(words.stability);
        const opened = router.state.location.pathname;
        await back();

        expect(opened).toBe('/statistics/stability');
        expect(router.state.location.href).toBe('/statistics?range=7d');
    });

    it('should leave a step Back returns to when leaving the stability view, its filters kept', async () => {
        const { router, open, back } = await head(
            account(...EVERYTHING),
            '/players/7',
            '/statistics/stability?range=90d&profile=7',
        );

        await open(words.timeline);
        const opened = router.state.location.pathname;
        await back();

        expect(opened).toBe('/statistics');
        expect(router.state.location.href).toBe('/statistics/stability?range=90d&profile=7');
    });

    it('should change views on the statistics address in place, as tabs do', async () => {
        const { router, open, back } = await head(account(...EVERYTHING), '/players', '/statistics');

        await open(words.measures);
        const opened = router.state.location.href;
        await back();

        expect(opened).toBe('/statistics?tab=measures');
        expect(router.state.location.pathname).toBe('/players');
    });
});
