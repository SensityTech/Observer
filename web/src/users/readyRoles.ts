import { Permission } from '../api/generated/Permission';
import type { PermissionInfo } from '../api/generated/PermissionInfo';
import { closeImplications, type PermissionName } from '../auth/permissions';

const SUPPORT: PermissionName[] = ['DashboardView', 'PlayersView', 'PlayersMessage', 'LogsView'];

const MODERATOR: PermissionName[] = [
    ...SUPPORT,
    'PlayersKick',
    'PlayersBan',
    'PlayersMap',
    'PlayersWatch',
    'RecordingsView',
];

/**
 * The usual jobs of a staff, as permissions to start a role from. None holds one the catalog marks
 * critical: those are ticked by hand.
 */
const READY_ROLES = {
    support: SUPPORT,
    moderator: MODERATOR,
    administrator: [
        ...MODERATOR,
        'BansLift',
        'BansEdit',
        'AllowlistManage',
        'PlayerIdentifiersView',
        'PlayersAnnounce',
        'RecordingsManage',
        'ServerControl',
        'ScheduleManage',
        'ResourcesControl',
        'ConsoleView',
        'EntitiesDelete',
        'LogsPrivate',
        'BackupsRun',
        'DiagnosticsView',
        'ChangesView',
        'ArtifactsView',
        'SettingsView',
    ],
    developer: [
        'DashboardView',
        'ConsoleView',
        'ResourcesControl',
        'DiagnosticsView',
        'CrashNotesWrite',
        'ChangesView',
        'LogsView',
        'LogsDownload',
        'EntitiesView',
        'ClothingManage',
        'ClothingDeploy',
        'ArtifactsView',
    ],
} satisfies Record<string, PermissionName[]>;

export type ReadyRole = keyof typeof READY_ROLES;

export const readyRoles = Object.keys(READY_ROLES) as ReadyRole[];

export const readyPermissions = (role: ReadyRole, catalog: readonly PermissionInfo[]) =>
    closeImplications(
        READY_ROLES[role].reduce((mask, name) => mask | Permission[name], 0n),
        catalog,
    );
