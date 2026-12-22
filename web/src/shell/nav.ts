import {
    Ban,
    Blocks,
    BookOpen,
    Boxes,
    Clapperboard,
    CalendarClock,
    ChartLine,
    Contact,
    DatabaseBackup,
    DatabaseZap,
    FileCog,
    Gauge,
    GitCompare,
    Globe,
    LayoutDashboard,
    ListChecks,
    Logs,
    Map as MapIcon,
    Package,
    Radar,
    Rocket,
    ScanSearch,
    ScrollText,
    Shirt,
    Settings,
    SquareTerminal,
    Stethoscope,
    Timer,
    Wrench,
    type LucideIcon,
} from 'lucide-react';

import type { Me } from '../api/generated/Me';
import { Permission } from '../api/generated/Permission';
import { allows } from '../auth/me';
import type { Messages } from '../i18n/en';

export type NavEntry = {
    to:
        | '/'
        | '/statistics'
        | '/starts'
        | '/findings'
        | '/console'
        | '/logs'
        | '/resources'
        | '/schedule'
        | '/artifacts'
        | '/diagnostics'
        | '/debug/events'
        | '/debug/state-bags'
        | '/debug/http'
        | '/debug/threads'
        | '/debug/profiler'
        | '/players'
        | '/map'
        | '/bans'
        | '/allowlist'
        | '/recordings'
        | '/changes'
        | '/docs'
        | '/entities'
        | '/settings'
        | '/tools'
        | '/cfg'
        | '/backups'
        | '/clothing'
        | '/audit';
    label: string;
    icon: LucideIcon;
    /**
     * A permission, any one of a list, the owner alone for what no permission grants, or every
     * account.
     */
    access: bigint | bigint[] | 'owner' | 'everyone';
    /** Shows how many alerts are live. */
    alerts?: boolean;
    /** Shows how many alerts of the log channels came since the Logs page showed them. */
    logAlerts?: boolean;
    /** Shows how many requests wait while the allowlist is on. */
    waiting?: boolean;
    /**
     * Stays current on the pages under it, as a player's profile is under the players and a resource
     * under the changes, and whatever its address holds, as the statistics' views.
     */
    nested?: boolean;
};

/** Whether the account opens an entry. */
export const opensEntry = (me: Me, { access }: Pick<NavEntry, 'access'>) =>
    access === 'everyone'
        ? true
        : access === 'owner'
          ? me.isOwner
          : (Array.isArray(access) ? access : [access]).some((permission) => allows(me, permission));

/**
 * The panel's pages as the rail lists them, by what one comes for: a person, the server's setup,
 * what the server did, the upkeep. The documentation and the settings sit at the rail's foot.
 */
export const navSections = (t: Messages) => ({
    main: [
        { to: '/', label: t.nav.overview, icon: LayoutDashboard, access: Permission.DashboardView },
        { to: '/console', label: t.nav.console, icon: SquareTerminal, access: Permission.ConsoleView },
        { to: '/logs', label: t.nav.logs, icon: Logs, access: Permission.LogsView, logAlerts: true },
        {
            to: '/resources',
            label: t.nav.resources,
            icon: Blocks,
            access: [Permission.DashboardView, Permission.ResourcesControl],
        },
    ] satisfies NavEntry[],
    people: [
        { to: '/players', label: t.nav.players, icon: Contact, access: Permission.PlayersView, nested: true },
        { to: '/map', label: t.nav.map, icon: MapIcon, access: Permission.PlayersMap },
        { to: '/bans', label: t.nav.bans, icon: Ban, access: Permission.BansView },
        {
            to: '/allowlist',
            label: t.nav.allowlist,
            icon: ListChecks,
            access: Permission.PlayersView,
            waiting: true,
        },
        {
            to: '/recordings',
            label: t.nav.recordings,
            icon: Clapperboard,
            access: Permission.RecordingsView,
            nested: true,
        },
    ] satisfies NavEntry[],
    server: [
        {
            to: '/schedule',
            label: t.nav.schedule,
            icon: CalendarClock,
            access: [Permission.DashboardView, Permission.ScheduleManage, Permission.ServerControl],
        },
        { to: '/cfg', label: t.nav.cfg, icon: FileCog, access: 'owner' },
        { to: '/artifacts', label: t.nav.artifacts, icon: Package, access: Permission.ArtifactsView },
        {
            to: '/clothing',
            label: t.nav.clothing,
            icon: Shirt,
            access: Permission.ClothingView,
            nested: true,
        },
        { to: '/backups', label: t.nav.backups, icon: DatabaseBackup, access: Permission.BackupsView },
        {
            to: '/changes',
            label: t.nav.changes,
            icon: GitCompare,
            access: Permission.ChangesView,
            nested: true,
        },
    ] satisfies NavEntry[],
    insights: [
        {
            to: '/statistics',
            label: t.nav.statistics,
            icon: ChartLine,
            access: [Permission.DashboardView, Permission.DropsView],
            nested: true,
        },
        { to: '/starts', label: t.nav.starts, icon: Rocket, access: Permission.DashboardView },
        { to: '/findings', label: t.nav.findings, icon: ScanSearch, access: Permission.ConsoleView },
        {
            to: '/entities',
            label: t.nav.entities,
            icon: Boxes,
            access: Permission.EntitiesView,
            nested: true,
        },
        {
            to: '/diagnostics',
            label: t.nav.diagnostics,
            icon: Stethoscope,
            access: Permission.DiagnosticsView,
            alerts: true,
        },
    ] satisfies NavEntry[],
    // For the day something misbehaves: the rail keeps them folded under one line.
    debug: [
        { to: '/debug/events', label: t.nav.debugEvents, icon: Radar, access: Permission.DiagnosticsView },
        {
            to: '/debug/state-bags',
            label: t.nav.debugBags,
            icon: DatabaseZap,
            access: Permission.DiagnosticsView,
        },
        { to: '/debug/http', label: t.nav.debugHttp, icon: Globe, access: Permission.DiagnosticsView },
        { to: '/debug/threads', label: t.nav.debugThreads, icon: Timer, access: Permission.DiagnosticsView },
        {
            to: '/debug/profiler',
            label: t.nav.debugProfiler,
            icon: Gauge,
            access: Permission.DiagnosticsView,
        },
    ] satisfies NavEntry[],
    maintenance: [
        { to: '/tools', label: t.nav.tools, icon: Wrench, access: 'owner', nested: true },
        { to: '/audit', label: t.nav.audit, icon: ScrollText, access: Permission.AuditView },
    ] satisfies NavEntry[],
    // Every account reads the documentation, which holds no secret, and opens its own settings and
    // the categories its permissions open.
    settings: [
        { to: '/docs', label: t.nav.docs, icon: BookOpen, access: 'everyone' },
        { to: '/settings', label: t.nav.settings, icon: Settings, access: 'everyone', nested: true },
    ] satisfies NavEntry[],
});

/** Every page the rail lists, in its order. */
export const navEntries = (t: Messages): NavEntry[] => Object.values(navSections(t)).flat();

/** What the page at `path` goes by: its entry's name, or its own when the rail does not lead there. */
export const pageName = (t: Messages, path: string): string | undefined => {
    const apart: Partial<Record<string, string>> = {
        '/about': t.account.about,
        '/server/setup': t.nav.serverSetup,
    };
    return entryOf(navEntries(t), path)?.label ?? apart[path];
};

/** The entry of the page at `path`, which may be one under it, as a player's profile is under the players. */
export const entryOf = (entries: readonly NavEntry[], path: string) =>
    entries
        .filter(({ to }) => path === to || (to !== '/' && path.startsWith(`${to}/`)))
        .toSorted((a, b) => b.to.length - a.to.length)[0];
