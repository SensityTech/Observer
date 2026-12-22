import {
    isCancelledError,
    type EnsureQueryDataOptions,
    type QueryClient,
    type QueryKey,
} from '@tanstack/react-query';
import {
    createRootRouteWithContext,
    createRoute,
    createRouter,
    notFound,
    Outlet,
    redirect,
} from '@tanstack/react-router';
import { meQuery, setupQuery } from './api/auth';
import { Permission } from './api/generated/Permission';
import { launchQuery } from './api/launch';
import { allows, landing, pendingStep, shownOn } from './auth/me';
import { ReauthDialog } from './auth/ReauthDialog';
import { RequireOwner, RequirePermission } from './auth/RequirePermission';
import { changesSearch, resourceSearch } from './changes/search';
import { clothingSearch } from './clothing/search';
import { parseDiagnosticsSearch, type DiagnosticsSearch } from './diagnostics/search';
import { parseDropsSearch, type DropsSearch } from './drops/search';
import { parseEntitiesSearch, type EntitiesSearch } from './entities/search';
import { parseLogsSearch, type LogsSearch } from './logs/search';
import { parseMapSearch, type MapSearch } from './map/search';
import { parseStatisticsSearch, type StatisticsSearch } from './statistics/search';
import { parseOverviewSearch, type OverviewSearch } from './overview/period';
import { lazyCode } from './lib/lazyCode';
import { LoginPage } from './pages/LoginPage';
import { NotFoundPage } from './pages/NotFoundPage';
import { OverviewPage } from './pages/OverviewPage';
import { PasswordChangePage } from './pages/PasswordChangePage';
import { TwoFactorSetupPage } from './pages/TwoFactorSetupPage';
import { RouteError } from './pages/RouteError';
import { SetupPage } from './pages/SetupPage';
import { firstCategory, isCategory, type CategoryId } from './settings/catalog';
import { AppShell } from './shell/AppShell';
import { FocusShell } from './shell/FocusShell';
import type { Me } from './api/generated/Me';
import { nodesQuery } from './api/nodes';
import { serversQuery } from './api/servers';
import { currentPlace, setCurrentPlace } from './servers/current';
import { resolvePlace } from './servers/places';

// Pages beyond the Overview load when someone opens them: the statistics and their charts, the
// console's virtual list and colour parser, the restart schedule, the diagnostics, the players and
// their drops, the changes and their diffs, server setup and server tools, the settings and the
// audit log are no one's landing page.
const ConsolePage = lazyCode(() =>
    import('./pages/ConsolePage').then((page) => ({ default: page.ConsolePage })),
);
const ResourcesPage = lazyCode(() =>
    import('./pages/ResourcesPage').then((page) => ({ default: page.ResourcesPage })),
);
const SchedulePage = lazyCode(() =>
    import('./pages/SchedulePage').then((page) => ({ default: page.SchedulePage })),
);
const ArtifactsPage = lazyCode(() =>
    import('./pages/ArtifactsPage').then((page) => ({ default: page.ArtifactsPage })),
);
const ServerSetupPage = lazyCode(() =>
    import('./pages/ServerSetupPage').then((page) => ({ default: page.ServerSetupPage })),
);
const ToolsPage = lazyCode(() => import('./pages/ToolsPage').then((page) => ({ default: page.ToolsPage })));
const CfgPage = lazyCode(() => import('./pages/CfgPage').then((page) => ({ default: page.CfgPage })));
const ArchetypesPage = lazyCode(() =>
    import('./pages/ArchetypesPage').then((page) => ({ default: page.ArchetypesPage })),
);
const HeavyAssetsPage = lazyCode(() =>
    import('./pages/ToolWarningsPage').then((page) => ({
        default: () => <page.ToolWarningsPage kind="heavy" />,
    })),
);
const MissingFilesPage = lazyCode(() =>
    import('./pages/ToolWarningsPage').then((page) => ({
        default: () => <page.ToolWarningsPage kind="missing" />,
    })),
);
const ReadinessPage = lazyCode(() =>
    import('./pages/ReadinessPage').then((page) => ({ default: page.ReadinessPage })),
);
const ClothingPage = lazyCode(() =>
    import('./pages/ClothingPage').then((page) => ({ default: page.ClothingPage })),
);
const ClothingEditorPage = lazyCode(() =>
    import('./pages/ClothingEditorPage').then((page) => ({ default: page.ClothingEditorPage })),
);
const ClothingImportPage = lazyCode(() =>
    import('./pages/ClothingImportPage').then((page) => ({ default: page.ClothingImportPage })),
);
const ClothingProjectPage = lazyCode(() =>
    import('./pages/ClothingProjectPage').then((page) => ({ default: page.ClothingProjectPage })),
);
const BackupsPage = lazyCode(() =>
    import('./pages/BackupsPage').then((page) => ({ default: page.BackupsPage })),
);
const AuditPage = lazyCode(() => import('./pages/AuditPage').then((page) => ({ default: page.AuditPage })));
const NodeAuditPage = lazyCode(() =>
    import('./pages/NodeAuditPage').then((page) => ({ default: page.NodeAuditPage })),
);
const AboutPage = lazyCode(() => import('./pages/AboutPage').then((page) => ({ default: page.AboutPage })));
const DocsPage = lazyCode(() => import('./pages/DocsPage').then((page) => ({ default: page.DocsPage })));
const DiagnosticsPage = lazyCode(() =>
    import('./pages/DiagnosticsPage').then((page) => ({ default: page.DiagnosticsPage })),
);
const DebugEventsPage = lazyCode(() =>
    import('./pages/DebugEventsPage').then((page) => ({ default: page.DebugEventsPage })),
);
const DebugBagsPage = lazyCode(() =>
    import('./pages/DebugBagsPage').then((page) => ({ default: page.DebugBagsPage })),
);
const DebugHttpPage = lazyCode(() =>
    import('./pages/DebugHttpPage').then((page) => ({ default: page.DebugHttpPage })),
);
const DebugThreadsPage = lazyCode(() =>
    import('./pages/DebugThreadsPage').then((page) => ({ default: page.DebugThreadsPage })),
);
const DebugProfilerPage = lazyCode(() =>
    import('./pages/DebugProfilerPage').then((page) => ({ default: page.DebugProfilerPage })),
);
const PlayersPage = lazyCode(() =>
    import('./pages/PlayersPage').then((page) => ({ default: page.PlayersPage })),
);
const BansPage = lazyCode(() => import('./pages/BansPage').then((page) => ({ default: page.BansPage })));
const AllowlistPage = lazyCode(() =>
    import('./pages/AllowlistPage').then((page) => ({ default: page.AllowlistPage })),
);
const MapPage = lazyCode(() => import('./pages/MapPage').then((page) => ({ default: page.MapPage })));
const RecordingsPage = lazyCode(() =>
    import('./pages/RecordingsPage').then((page) => ({ default: page.RecordingsPage })),
);
const RecordingPage = lazyCode(() =>
    import('./pages/RecordingPage').then((page) => ({ default: page.RecordingPage })),
);
const PlayerPage = lazyCode(() =>
    import('./pages/PlayerPage').then((page) => ({ default: page.PlayerPage })),
);
const ChangesPage = lazyCode(() =>
    import('./pages/ChangesPage').then((page) => ({ default: page.ChangesPage })),
);
const ChangesResourcePage = lazyCode(() =>
    import('./pages/ChangesResourcePage').then((page) => ({ default: page.ChangesResourcePage })),
);
const DropsPage = lazyCode(() => import('./pages/DropsPage').then((page) => ({ default: page.DropsPage })));
const CrashKnowledgePage = lazyCode(() =>
    import('./pages/CrashKnowledgePage').then((page) => ({ default: page.CrashKnowledgePage })),
);
const LogsPage = lazyCode(() => import('./pages/LogsPage').then((page) => ({ default: page.LogsPage })));
const EntitiesPage = lazyCode(() =>
    import('./pages/EntitiesPage').then((page) => ({ default: page.EntitiesPage })),
);
const StatisticsPage = lazyCode(() =>
    import('./pages/StatisticsPage').then((page) => ({ default: page.StatisticsPage })),
);
const StartsPage = lazyCode(() =>
    import('./pages/StartsPage').then((page) => ({ default: page.StartsPage })),
);
const ConsoleFindingsPage = lazyCode(() =>
    import('./pages/ConsoleFindingsPage').then((page) => ({ default: page.ConsoleFindingsPage })),
);
const SettingsPage = lazyCode(() =>
    import('./pages/SettingsPage').then((page) => ({ default: page.SettingsPage })),
);
const SettingsCategory = lazyCode(() =>
    import('./settings/Category').then((page) => ({ default: page.SettingsCategory })),
);

type RouterContext = { queryClient: QueryClient };

/**
 * A query's data for a guard. A fetch cancelled because the last component reading the query
 * left, as StrictMode's second mount does, is no answer: the guard asks again rather than fail.
 */
const ensure = async <TData, TKey extends QueryKey>(
    queryClient: QueryClient,
    query: EnsureQueryDataOptions<TData, Error, TData, TKey>,
) => {
    try {
        return await queryClient.ensureQueryData(query);
    } catch (error) {
        if (!isCancelledError(error)) {
            throw error;
        }
        return queryClient.ensureQueryData(query);
    }
};

/** Where a signed-out visitor belongs: the setup page until the owner exists, the sign-in after. */
const signedOut = async (queryClient: QueryClient) =>
    redirect({ to: (await ensure(queryClient, setupQuery)).required ? '/setup' : '/login' });

const rootRoute = createRootRouteWithContext<RouterContext>()({
    component: () => (
        <>
            <Outlet />
            <ReauthDialog />
        </>
    ),
    notFoundComponent: NotFoundPage,
    errorComponent: RouteError,
});

const setupRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/setup',
    beforeLoad: async ({ context: { queryClient } }) => {
        if (!(await ensure(queryClient, setupQuery)).required) {
            throw redirect({ to: '/login' });
        }
    },
    component: SetupPage,
});

const loginRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/login',
    beforeLoad: async ({ context: { queryClient } }) => {
        const me = await ensure(queryClient, meQuery);
        if (me !== null) {
            throw redirect({
                to: pendingStep(me) ?? landing(await onShownServer(queryClient, me)),
            });
        }
        if ((await ensure(queryClient, setupQuery)).required) {
            throw redirect({ to: '/setup' });
        }
    },
    component: LoginPage,
});

const passwordRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/password',
    beforeLoad: async ({ context: { queryClient } }) => {
        const me = await ensure(queryClient, meQuery);
        if (me === null) {
            throw await signedOut(queryClient);
        }
        if (!me.mustChangePassword) {
            throw redirect({ to: pendingStep(me) ?? landing(await onShownServer(queryClient, me)) });
        }
    },
    component: PasswordChangePage,
});

const twoFactorRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/two-factor',
    beforeLoad: async ({ context: { queryClient } }) => {
        const me = await ensure(queryClient, meQuery);
        if (me === null) {
            throw await signedOut(queryClient);
        }
        const step = pendingStep(me);
        if (step !== '/two-factor') {
            throw redirect({ to: step ?? landing(await onShownServer(queryClient, me)) });
        }
    },
    component: TwoFactorSetupPage,
});

/**
 * The account with what it holds on the place shown, once the lists are read. A server it may not
 * see, or a node gone, gives way to the first server it may, as the rail's switcher would, before
 * the landing is chosen: an account limited to some servers holds nothing on the others.
 */
const onShownServer = async (queryClient: QueryClient, me: Me) => {
    const list = await ensure(queryClient, serversQuery).catch(() => undefined);
    // A node's server, or an account that holds nothing here and may hold something on a node's.
    const nodes =
        currentPlace().node === null && list?.servers.length !== 0
            ? undefined
            : await ensure(queryClient, nodesQuery).catch(() => undefined);
    setCurrentPlace(resolvePlace(currentPlace(), list, nodes));
    return shownOn(me, currentPlace(), list, nodes);
};

/** The account a signed-in screen opens for, or where a visitor without one belongs. */
const signedIn = async ({ context: { queryClient } }: { context: RouterContext }) => {
    const account = await ensure(queryClient, meQuery);
    if (account === null) {
        throw await signedOut(queryClient);
    }
    // The API refuses everything else until then; the panel goes straight to the form.
    const step = pendingStep(account);
    if (step !== null) {
        throw redirect({ to: step });
    }
    const me = await onShownServer(queryClient, account);
    return { me };
};

const panelRoute = createRoute({
    getParentRoute: () => rootRoute,
    id: 'panel',
    beforeLoad: signedIn,
    component: AppShell,
});

/** Flows on the whole screen, without the panel's rail and columns. */
const focusRoute = createRoute({
    getParentRoute: () => rootRoute,
    id: 'focus',
    beforeLoad: signedIn,
    component: FocusShell,
});

const overviewRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/',
    validateSearch: (search: Record<string, unknown>): OverviewSearch => parseOverviewSearch(search),
    beforeLoad: async ({ context: { me, queryClient } }) => {
        if (!allows(me, Permission.DashboardView)) {
            throw redirect({ to: landing(me) });
        }
        // Until the server is set up, the owner lands on its setup. Settings that cannot be read
        // leave the Overview to say so.
        if (me.isOwner && (await ensure(queryClient, launchQuery).catch(() => undefined)) === null) {
            throw redirect({ to: '/server/setup' });
        }
    },
    component: OverviewPage,
});

// The tab, the ranges, the zoom and the lanes are in the address, so that a view is shared by its link.
const startsRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/starts',
    component: () => (
        <RequirePermission name="DashboardView">
            <StartsPage />
        </RequirePermission>
    ),
});

const findingsRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/findings',
    component: () => (
        <RequirePermission name="ConsoleView">
            <ConsoleFindingsPage />
        </RequirePermission>
    ),
});

const statisticsRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/statistics',
    validateSearch: (search: Record<string, unknown>): StatisticsSearch => parseStatisticsSearch(search),
    // Who sees the drops but not the dashboard opens the one view they may read.
    beforeLoad: ({ context: { me } }) => {
        if (!allows(me, Permission.DashboardView) && allows(me, Permission.DropsView)) {
            throw redirect({ to: '/statistics/stability', replace: true });
        }
    },
    component: () => (
        <RequirePermission name="DashboardView">
            <StatisticsPage />
        </RequirePermission>
    ),
});

const consoleRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/console',
    component: () => (
        <RequirePermission name="ConsoleView">
            <ConsolePage />
        </RequirePermission>
    ),
});

const resourcesRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/resources',
    component: () => (
        <RequirePermission name={['DashboardView', 'ResourcesControl']}>
            <ResourcesPage />
        </RequirePermission>
    ),
});

const scheduleRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/schedule',
    component: () => (
        <RequirePermission name={['DashboardView', 'ScheduleManage', 'ServerControl']}>
            <SchedulePage />
        </RequirePermission>
    ),
});

const artifactsRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/artifacts',
    component: () => (
        <RequirePermission name="ArtifactsView">
            <ArtifactsPage />
        </RequirePermission>
    ),
});

const diagnosticsRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/diagnostics',
    validateSearch: (search: Record<string, unknown>): DiagnosticsSearch => parseDiagnosticsSearch(search),
    component: () => (
        <RequirePermission name="DiagnosticsView">
            <DiagnosticsPage />
        </RequirePermission>
    ),
});

// What the resources count reads like the diagnostics: the same permission opens both.
const debugEventsRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/debug/events',
    component: () => (
        <RequirePermission name="DiagnosticsView">
            <DebugEventsPage />
        </RequirePermission>
    ),
});

const debugBagsRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/debug/state-bags',
    component: () => (
        <RequirePermission name="DiagnosticsView">
            <DebugBagsPage />
        </RequirePermission>
    ),
});

const debugHttpRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/debug/http',
    component: () => (
        <RequirePermission name="DiagnosticsView">
            <DebugHttpPage />
        </RequirePermission>
    ),
});

const debugThreadsRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/debug/threads',
    component: () => (
        <RequirePermission name="DiagnosticsView">
            <DebugThreadsPage />
        </RequirePermission>
    ),
});

const debugProfilerRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/debug/profiler',
    component: () => (
        <RequirePermission name="DiagnosticsView">
            <DebugProfilerPage />
        </RequirePermission>
    ),
});

const playersRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/players',
    component: () => (
        <RequirePermission name="PlayersView">
            <PlayersPage />
        </RequirePermission>
    ),
});

// An entity the list sends here is in the address: the map opens on it, its layer on.
const mapRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/map',
    validateSearch: (search: Record<string, unknown>): MapSearch => parseMapSearch(search),
    component: () => (
        <RequirePermission name="PlayersMap">
            <MapPage />
        </RequirePermission>
    ),
});
const bansRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/bans',
    component: () => (
        <RequirePermission name="BansView">
            <BansPage />
        </RequirePermission>
    ),
});
const allowlistRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/allowlist',
    component: () => (
        <RequirePermission name="PlayersView">
            <AllowlistPage />
        </RequirePermission>
    ),
});
const recordingsRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/recordings',
    component: () => (
        <RequirePermission name="RecordingsView">
            <RecordingsPage />
        </RequirePermission>
    ),
});
const recordingRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/recordings/$id',
    component: () => (
        <RequirePermission name="RecordingsView">
            <RecordingPage />
        </RequirePermission>
    ),
});
const playerRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/players/$id',
    component: () => (
        <RequirePermission name="PlayersView">
            <PlayerPage />
        </RequirePermission>
    ),
});

// Statistics' stability view. The range, the chart and the log's filters are in the address, so
// other pages link to a narrowed view: the profile to a player's drops, Diagnostics to a crash's.
const stabilityRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/statistics/stability',
    validateSearch: (search: Record<string, unknown>): DropsSearch => parseDropsSearch(search),
    component: () => (
        <RequirePermission name="DropsView">
            <DropsPage />
        </RequirePermission>
    ),
});

// What the staff found out about crashes, read with the drops; the page says when it is off.
const crashKnowledgeRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/statistics/stability/knowledge',
    component: () => (
        <RequirePermission name="DropsView">
            <CrashKnowledgePage />
        </RequirePermission>
    ),
});

// The drops had a page of their own: its address, bookmarked or linked, leads to the same view.
const dropsRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/drops',
    validateSearch: (search: Record<string, unknown>): DropsSearch => parseDropsSearch(search),
    beforeLoad: ({ search }) => {
        throw redirect({ to: '/statistics/stability', search, replace: true });
    },
});

const dropsKnowledgeRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/drops/knowledge',
    beforeLoad: () => {
        throw redirect({ to: '/statistics/stability/knowledge', replace: true });
    },
});

// The channel, the player, the search and the period are in the address, so that a profile can link
// to a player's lines.
const logsRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/logs',
    validateSearch: (search: Record<string, unknown>): LogsSearch => parseLogsSearch(search),
    component: () => (
        <RequirePermission name="LogsView">
            <LogsPage />
        </RequirePermission>
    ),
});

// The filters, the sort and the page are in the address, so that a link opens the list as it was.
const entitiesRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/entities',
    validateSearch: (search: Record<string, unknown>): EntitiesSearch => parseEntitiesSearch(search),
    component: () => (
        <RequirePermission name="EntitiesView">
            <EntitiesPage />
        </RequirePermission>
    ),
});

const clothingRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/clothing',
    component: () => (
        <RequirePermission name="ClothingView">
            <ClothingPage />
        </RequirePermission>
    ),
});

// The part of a resource and the garment it opens are in the address, so a finding links to one.
const clothingProjectRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/clothing/$id',
    validateSearch: clothingSearch,
    component: () => (
        <RequirePermission name="ClothingView">
            <ClothingProjectPage />
        </RequirePermission>
    ),
});

const clothingImportRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/clothing/$id/import',
    component: () => (
        <RequirePermission name="ClothingManage">
            <ClothingImportPage />
        </RequirePermission>
    ),
});

// The editor takes the whole window, as Vestium does, outside the panel's rail and columns.
const clothingEditorRoute = createRoute({
    getParentRoute: () => focusRoute,
    path: '/clothing/$id/editor',
    component: () => (
        <RequirePermission name="ClothingView">
            <ClothingEditorPage />
        </RequirePermission>
    ),
});

const changesRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/changes',
    validateSearch: changesSearch,
    component: () => (
        <RequirePermission name="ChangesView">
            <ChangesPage />
        </RequirePermission>
    ),
});

const changesResourceRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/changes/resource',
    validateSearch: resourceSearch,
    component: () => (
        <RequirePermission name="ChangesView">
            <ChangesResourcePage />
        </RequirePermission>
    ),
});

// Launch settings are the owner's alone; the setup is a flow of its own, without a page to refuse
// from, so anyone else goes back to where they land.
const serverSetupRoute = createRoute({
    getParentRoute: () => focusRoute,
    path: '/server/setup',
    beforeLoad: ({ context: { me } }) => {
        if (!me.isOwner) {
            throw redirect({ to: landing(me) });
        }
    },
    component: ServerSetupPage,
});

// The tools read the whole server folder and write into it: the owner's, as the server setup is.
const toolsRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/tools',
    component: () => (
        <RequireOwner>
            <ToolsPage />
        </RequireOwner>
    ),
});

const archetypesRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/tools/duplicate-archetypes',
    component: () => (
        <RequireOwner>
            <ArchetypesPage />
        </RequireOwner>
    ),
});

const heavyAssetsRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/tools/heavy-assets',
    component: () => (
        <RequireOwner>
            <HeavyAssetsPage />
        </RequireOwner>
    ),
});

const readinessRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/tools/enhanced-readiness',
    component: () => (
        <RequireOwner>
            <ReadinessPage />
        </RequireOwner>
    ),
});

const missingFilesRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/tools/missing-files',
    component: () => (
        <RequireOwner>
            <MissingFilesPage />
        </RequireOwner>
    ),
});

// The cfg holds the server's secrets and decides what it runs: the owner's, as the launch settings are.
const cfgRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/cfg',
    component: () => (
        <RequireOwner>
            <CfgPage />
        </RequireOwner>
    ),
});

const backupsRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/backups',
    component: () => (
        <RequirePermission name="BackupsView">
            <BackupsPage />
        </RequirePermission>
    ),
});

const auditRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/audit',
    component: () => (
        <RequirePermission name="AuditView">
            <AuditPage />
        </RequirePermission>
    ),
});

const nodeAuditRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/audit/nodes',
    component: () => (
        <RequirePermission name="AuditView">
            <NodeAuditPage />
        </RequirePermission>
    ),
});

// Every category guards itself, as the pages it took in did: the API refuses the rest anyway.
const settingsRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/settings',
    component: SettingsPage,
});

const settingsIndexRoute = createRoute({
    getParentRoute: () => settingsRoute,
    path: '/',
    beforeLoad: ({ context: { me } }) => {
        throw redirect({ to: '/settings/$category', params: { category: firstCategory(me) }, replace: true });
    },
});

const settingsCategoryRoute = createRoute({
    getParentRoute: () => settingsRoute,
    path: '$category',
    beforeLoad: ({ params }) => {
        if (!isCategory(params.category)) {
            throw notFound();
        }
    },
    component: SettingsCategory,
});

/** A page that became a category of the settings: its address, bookmarked or linked, leads there. */
const moved = <Path extends string>(path: Path, category: CategoryId) =>
    createRoute({
        getParentRoute: () => panelRoute,
        path,
        beforeLoad: ({ location }) => {
            throw redirect({
                to: '/settings/$category',
                params: { category },
                hash: location.hash === '' ? undefined : location.hash,
                replace: true,
            });
        },
    });

const serverRoute = moved('/server', 'launch');
const usersRoute = moved('/users', 'users');
const filesRoute = moved('/files', 'files');
const accountRoute = moved('/account', 'account');

// Any signed-in account may read it: only strangers are kept from the list of what Observer runs.
const aboutRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/about',
    component: AboutPage,
});

// The contract Observer ships holds no secret: any signed-in account reads it, as the About page.
// What the server does of it comes only to those who see the dashboard: the API leaves it out.
const docsRoute = createRoute({
    getParentRoute: () => panelRoute,
    path: '/docs',
    component: DocsPage,
});

const routeTree = rootRoute.addChildren([
    setupRoute,
    loginRoute,
    passwordRoute,
    twoFactorRoute,
    panelRoute.addChildren([
        overviewRoute,
        statisticsRoute,
        startsRoute,
        findingsRoute,
        consoleRoute,
        resourcesRoute,
        scheduleRoute,
        artifactsRoute,
        diagnosticsRoute,
        debugEventsRoute,
        debugBagsRoute,
        debugHttpRoute,
        debugThreadsRoute,
        debugProfilerRoute,
        playersRoute,
        playerRoute,
        recordingsRoute,
        recordingRoute,
        mapRoute,
        bansRoute,
        allowlistRoute,
        changesRoute,
        changesResourceRoute,
        stabilityRoute,
        crashKnowledgeRoute,
        dropsRoute,
        dropsKnowledgeRoute,
        entitiesRoute,
        logsRoute,
        serverRoute,
        toolsRoute,
        archetypesRoute,
        heavyAssetsRoute,
        missingFilesRoute,
        readinessRoute,
        cfgRoute,
        backupsRoute,
        clothingRoute,
        clothingProjectRoute,
        clothingImportRoute,
        usersRoute,
        filesRoute,
        auditRoute,
        nodeAuditRoute,
        settingsRoute.addChildren([settingsIndexRoute, settingsCategoryRoute]),
        accountRoute,
        aboutRoute,
        docsRoute,
    ]),
    focusRoute.addChildren([serverSetupRoute, clothingEditorRoute]),
]);

export const createPanelRouter = (queryClient: QueryClient) =>
    createRouter({
        routeTree,
        context: { queryClient },
        defaultPreload: 'intent',
        // The query cache already holds what the routes read.
        defaultPreloadStaleTime: 0,
    });

declare module '@tanstack/react-router' {
    interface Register {
        router: ReturnType<typeof createPanelRouter>;
    }
    interface HistoryState {
        /** Set on the way back to the players list from a profile just forgotten. */
        forgotten?: boolean;
    }
}
