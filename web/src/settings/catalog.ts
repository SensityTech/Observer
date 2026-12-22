import type { Feature } from '../api/generated/Feature';
import type { Me } from '../api/generated/Me';
import { Permission } from '../api/generated/Permission';
import { allows } from '../auth/me';
import type { PermissionName } from '../auth/permissions';
import type { Messages } from '../i18n/en';

/** When a change takes effect, which each row and the save bar say. */
export type Applies =
    'now' | 'nextDownload' | 'nextStart' | 'observerStart' | 'withinHour' | 'nextRun' | 'cleanup' | 'file';

export type SettingId =
    | 'dataPath'
    | 'cfgFile'
    | 'build'
    | 'edition'
    | 'onesync'
    | 'autoStart'
    | 'txadminEvents'
    | 'hangDetection'
    | 'hangTimeout'
    | 'stopHold'
    | 'extraArguments'
    | 'scheduleEnabled'
    | 'scheduleMode'
    | 'scheduleTimes'
    | 'scheduleInterval'
    | 'timeZone'
    | 'warnings'
    | 'skipAfterStart'
    | 'skipWhenEmpty'
    | 'memoryLimit'
    | 'notifications'
    | 'keepBuilds'
    | 'autoRollback'
    | 'branches'
    | 'followLatest'
    | 'archiveMode'
    | 'archiveBudget'
    | 'archiveRate'
    | 'archiveFolder'
    | 'backupsBeforeRestarts'
    | 'backupsTimes'
    | 'backupsDestinations'
    | 'backupsLast'
    | 'refusalLanguage'
    | 'refusalMessage'
    | 'tokenMatches'
    | 'banTemplates'
    | 'kickMessage'
    | 'allowlistEnabled'
    | 'allowlistMessage'
    | 'maintenanceMessage'
    | 'maintenancePasses'
    | 'maintenanceServerName'
    | 'mapImagery'
    | 'mapImage'
    | 'mapBounds'
    | 'mapTiers'
    | 'mapCadence'
    | 'entitiesCadence'
    | 'recordingsMinutes'
    | 'recordingsKeep'
    | 'recordingsKiller'
    | 'logsRetention'
    | 'logsPrivate'
    | 'logsChannels'
    | 'logsAlerts'
    | 'switchSftp'
    | 'switchChanges'
    | 'switchTools'
    | 'switchDiagnostics'
    | 'switchMetrics'
    | 'switchPlayers'
    | 'switchDrops'
    | 'switchUpdates'
    | 'autoInstall'
    | 'switchDebug'
    | 'switchEntities'
    | 'switchLogs'
    | 'switchClothing'
    | 'switchViews'
    | 'switchRestore'
    | 'switchCrashKnowledge'
    | 'switchServers'
    | 'switchHub'
    | 'switchNode'
    | 'switchRecordings'
    | 'nodeHostCode'
    | 'nodeLoopbackPanel'
    | 'changesEnabled'
    | 'startEvent'
    | 'extensions'
    | 'excluded'
    | 'hidden'
    | 'maxText'
    | 'budget'
    | 'retentionDays'
    | 'hashRate'
    | 'verifyDays'
    | 'sessionDays'
    | 'linkDays'
    | 'addressDays'
    | 'dayDays'
    | 'profileDays'
    | 'playersImport'
    | 'statisticsKept'
    | 'toolAtStart'
    | 'toolDifferences'
    | 'toolEscrowed'
    | 'toolExcluded'
    | 'listen'
    | 'hosts'
    | 'trustedProxies'
    | 'accounts'
    | 'roles'
    | 'livekitUrl'
    | 'livekitKey'
    | 'livekitSecret'
    | 'livekitOff'
    | 'discordApplication'
    | 'discordSecret'
    | 'discordBot'
    | 'discordGuild'
    | 'discordAddress'
    | 'discordRedirect'
    | 'discordStaff'
    | 'discordOff'
    | 'sftpAddress'
    | 'fileGroups'
    | 'filePeople'
    | 'filePipelines'
    | 'fileSessions'
    | 'fileLimits'
    | 'language'
    | 'password'
    | 'twoFactor'
    | 'twoFactorRequired'
    | 'reauthentication'
    | 'sessions'
    | 'sshKeys'
    | 'clothingExports'
    | 'clothingLogBuilds'
    | 'clothingKeepVersions'
    | 'clothingKeepTrash'
    | 'clothingTextureBudget'
    | 'clothingStreamBudget'
    | 'clothingWorkThreads'
    | 'clothingPrune'
    | 'clothingDropFolder'
    | 'clothingStore'
    | 'clothingPedPreview'
    | 'clothingPed'
    | 'clothingPedAnimations'
    | 'clothingPedClips';

export type CategoryId =
    | 'launch'
    | 'restarts'
    | 'builds'
    | 'backups'
    | 'bans'
    | 'allowlist'
    | 'maintenance'
    | 'map'
    | 'entities'
    | 'clothing'
    | 'logs'
    | 'features'
    | 'updates'
    | 'servers'
    | 'nodes'
    | 'node'
    | 'data'
    | 'tools'
    | 'panel'
    | 'users'
    | 'livekit'
    | 'discord'
    | 'files'
    | 'account';

export type CategoryGroup = 'server' | 'observer' | 'people';

/** The owner alone, for what no permission grants; any one of a list of permissions; or anyone signed in. */
type Access = 'owner' | 'everyone' | PermissionName[];

export type Category = {
    id: CategoryId;
    group: CategoryGroup;
    access: Access;
    /**
     * In the order the category shows them; a setting without `applies` is read or acted on, not saved.
     * One marked `owner` shows to the owner alone, in a category others may open.
     */
    settings: { id: SettingId; applies?: Applies; owner?: true }[];
};

export const CATEGORIES: readonly Category[] = [
    {
        id: 'launch',
        group: 'server',
        access: 'owner',
        settings: [
            { id: 'dataPath', applies: 'nextStart' },
            { id: 'cfgFile', applies: 'nextStart' },
            { id: 'build' },
            { id: 'edition' },
            { id: 'onesync', applies: 'nextStart' },
            { id: 'autoStart', applies: 'observerStart' },
            { id: 'txadminEvents', applies: 'nextStart' },
            { id: 'hangDetection', applies: 'now' },
            { id: 'hangTimeout', applies: 'now' },
            { id: 'stopHold', applies: 'now' },
            { id: 'extraArguments', applies: 'nextStart' },
        ],
    },
    {
        id: 'restarts',
        group: 'server',
        access: ['DashboardView', 'ScheduleManage', 'ServerControl'],
        settings: [
            { id: 'scheduleEnabled', applies: 'now' },
            { id: 'scheduleMode', applies: 'now' },
            { id: 'scheduleTimes', applies: 'now' },
            { id: 'scheduleInterval', applies: 'now' },
            { id: 'timeZone', applies: 'now' },
            { id: 'warnings', applies: 'now' },
            { id: 'skipAfterStart', applies: 'now' },
            { id: 'skipWhenEmpty', applies: 'now' },
            { id: 'memoryLimit', applies: 'now' },
        ],
    },
    {
        id: 'builds',
        group: 'server',
        access: ['ArtifactsView'],
        settings: [
            { id: 'keepBuilds', applies: 'cleanup' },
            { id: 'autoRollback', applies: 'now' },
            { id: 'followLatest', applies: 'now' },
            { id: 'branches', applies: 'now' },
            { id: 'archiveMode', applies: 'now' },
            { id: 'archiveBudget', applies: 'now' },
            { id: 'archiveRate', applies: 'nextDownload' },
            { id: 'archiveFolder', applies: 'observerStart' },
        ],
    },
    {
        id: 'backups',
        group: 'server',
        access: ['BackupsView'],
        settings: [
            { id: 'backupsBeforeRestarts' },
            { id: 'backupsTimes' },
            { id: 'backupsDestinations' },
            { id: 'backupsLast' },
        ],
    },
    {
        id: 'bans',
        group: 'server',
        access: ['SettingsView'],
        settings: [
            { id: 'refusalLanguage', applies: 'now' },
            { id: 'refusalMessage', applies: 'now' },
            { id: 'tokenMatches', applies: 'now' },
            { id: 'banTemplates', applies: 'now' },
            { id: 'kickMessage', applies: 'now' },
        ],
    },
    {
        id: 'allowlist',
        group: 'server',
        access: ['SettingsView'],
        settings: [
            { id: 'allowlistEnabled', applies: 'now' },
            { id: 'allowlistMessage', applies: 'now' },
        ],
    },
    {
        id: 'maintenance',
        group: 'server',
        access: ['SettingsView'],
        settings: [
            { id: 'maintenanceMessage', applies: 'now' },
            { id: 'maintenancePasses', applies: 'now' },
            { id: 'maintenanceServerName', applies: 'now' },
        ],
    },
    {
        id: 'map',
        group: 'server',
        access: ['SettingsView', 'PlayersMap'],
        settings: [
            { id: 'mapImagery', applies: 'now' },
            { id: 'mapImage' },
            { id: 'mapBounds', applies: 'now' },
            { id: 'mapTiers', applies: 'now' },
            { id: 'mapCadence', applies: 'now' },
        ],
    },
    {
        id: 'entities',
        group: 'server',
        access: ['SettingsView'],
        settings: [{ id: 'entitiesCadence', applies: 'now' }],
    },
    {
        id: 'clothing',
        group: 'server',
        access: ['ClothingView'],
        settings: [
            { id: 'clothingExports', applies: 'now' },
            { id: 'clothingLogBuilds', applies: 'now' },
            { id: 'clothingKeepVersions', applies: 'now' },
            { id: 'clothingKeepTrash', applies: 'now' },
            { id: 'clothingTextureBudget', applies: 'now' },
            { id: 'clothingStreamBudget', applies: 'now' },
            { id: 'clothingDropFolder', applies: 'now' },
            { id: 'clothingPedPreview', applies: 'now' },
            { id: 'clothingPed' },
            { id: 'clothingPedAnimations', applies: 'now' },
            { id: 'clothingPedClips' },
            { id: 'clothingPrune' },
            { id: 'clothingStore' },
            { id: 'clothingWorkThreads', applies: 'now' },
        ],
    },
    {
        id: 'logs',
        group: 'server',
        access: ['SettingsView'],
        settings: [
            { id: 'logsRetention', applies: 'withinHour' },
            { id: 'logsPrivate', applies: 'now' },
            { id: 'logsChannels', applies: 'now' },
            { id: 'logsAlerts', applies: 'now' },
        ],
    },
    {
        id: 'features',
        group: 'observer',
        access: ['SettingsView'],
        settings: [
            { id: 'switchSftp' },
            { id: 'switchChanges' },
            { id: 'switchTools' },
            { id: 'switchDiagnostics' },
            { id: 'switchMetrics' },
            { id: 'switchPlayers' },
            { id: 'switchDrops' },
            { id: 'switchUpdates' },
            { id: 'switchDebug' },
            { id: 'switchEntities' },
            { id: 'switchLogs' },
            { id: 'switchClothing' },
            { id: 'switchViews' },
            { id: 'switchRecordings' },
            { id: 'switchRestore' },
            { id: 'switchCrashKnowledge' },
            { id: 'switchServers' },
            { id: 'switchHub' },
            { id: 'switchNode' },
            { id: 'recordingsMinutes', applies: 'now' },
            { id: 'recordingsKeep', applies: 'now' },
            { id: 'recordingsKiller', applies: 'now' },
        ],
    },
    {
        id: 'livekit',
        group: 'observer',
        access: 'owner',
        settings: [
            { id: 'livekitUrl', applies: 'now' },
            { id: 'livekitKey', applies: 'now' },
            { id: 'livekitSecret', applies: 'now' },
            { id: 'livekitOff' },
        ],
    },
    {
        id: 'updates',
        group: 'observer',
        access: 'owner',
        settings: [{ id: 'autoInstall', applies: 'now' }],
    },
    {
        id: 'data',
        group: 'observer',
        access: 'owner',
        settings: [
            { id: 'changesEnabled', applies: 'nextStart' },
            { id: 'startEvent', applies: 'nextStart' },
            { id: 'extensions', applies: 'nextStart' },
            { id: 'excluded', applies: 'nextStart' },
            { id: 'hidden', applies: 'nextStart' },
            { id: 'maxText', applies: 'nextStart' },
            { id: 'budget', applies: 'withinHour' },
            { id: 'retentionDays', applies: 'withinHour' },
            { id: 'hashRate', applies: 'nextStart' },
            { id: 'verifyDays', applies: 'nextStart' },
            { id: 'sessionDays', applies: 'withinHour' },
            { id: 'linkDays', applies: 'withinHour' },
            { id: 'addressDays', applies: 'withinHour' },
            { id: 'dayDays', applies: 'withinHour' },
            { id: 'profileDays', applies: 'withinHour' },
            { id: 'playersImport' },
            { id: 'statisticsKept' },
        ],
    },
    {
        id: 'tools',
        group: 'observer',
        access: 'owner',
        settings: [
            { id: 'toolAtStart', applies: 'nextRun' },
            { id: 'toolDifferences', applies: 'nextRun' },
            { id: 'toolEscrowed', applies: 'nextRun' },
            { id: 'toolExcluded', applies: 'nextRun' },
        ],
    },
    {
        id: 'servers',
        group: 'observer',
        access: 'owner',
        settings: [],
    },
    {
        id: 'nodes',
        group: 'observer',
        access: 'owner',
        settings: [],
    },
    {
        id: 'node',
        group: 'observer',
        access: 'owner',
        settings: [
            { id: 'nodeHostCode', applies: 'now' },
            { id: 'nodeLoopbackPanel', applies: 'now' },
        ],
    },
    {
        id: 'panel',
        group: 'observer',
        access: 'owner',
        settings: [
            { id: 'listen', applies: 'file' },
            { id: 'hosts', applies: 'file' },
            { id: 'trustedProxies', applies: 'file' },
        ],
    },
    {
        id: 'users',
        group: 'people',
        access: ['UsersManage'],
        settings: [
            { id: 'accounts' },
            { id: 'roles' },
            { id: 'twoFactorRequired', owner: true },
            { id: 'reauthentication', owner: true },
        ],
    },
    {
        id: 'discord',
        group: 'people',
        access: 'owner',
        settings: [
            { id: 'discordApplication', applies: 'now' },
            { id: 'discordSecret', applies: 'now' },
            { id: 'discordBot', applies: 'now' },
            { id: 'discordGuild', applies: 'now' },
            { id: 'discordAddress', applies: 'now' },
            { id: 'discordRedirect' },
            { id: 'discordStaff' },
            { id: 'discordOff' },
        ],
    },
    {
        id: 'files',
        group: 'people',
        access: ['FilesManage'],
        settings: [
            { id: 'sftpAddress' },
            { id: 'fileGroups' },
            { id: 'filePeople' },
            { id: 'filePipelines' },
            { id: 'fileSessions' },
            { id: 'fileLimits', applies: 'now' },
        ],
    },
    {
        id: 'account',
        group: 'people',
        access: 'everyone',
        settings: [
            { id: 'language' },
            { id: 'password' },
            { id: 'twoFactor' },
            { id: 'sessions' },
            { id: 'sshKeys' },
            { id: 'notifications', applies: 'now' },
        ],
    },
];

export const GROUPS: readonly CategoryGroup[] = ['server', 'observer', 'people'];

/** The switch of each optional feature; when a switch applies, the API says, feature by feature. */
export const SWITCH_OF = {
    sftp: 'switchSftp',
    changes: 'switchChanges',
    tools: 'switchTools',
    diagnostics: 'switchDiagnostics',
    metrics: 'switchMetrics',
    players: 'switchPlayers',
    drops: 'switchDrops',
    updates: 'switchUpdates',
    debug: 'switchDebug',
    entities: 'switchEntities',
    logs: 'switchLogs',
    clothing: 'switchClothing',
    views: 'switchViews',
    restore: 'switchRestore',
    crashKnowledge: 'switchCrashKnowledge',
    servers: 'switchServers',
    hub: 'switchHub',
    node: 'switchNode',
    recordings: 'switchRecordings',
} satisfies Record<Feature, SettingId>;

/** When each setting applies, found by its id. */
export const APPLIES = new Map(
    CATEGORIES.flatMap(({ settings }) => settings.map(({ id, applies }) => [id, applies] as const)),
);

/** The address of a setting's row: its category's page, scrolled to it. */
export const anchorOf = (id: SettingId) => `setting-${id}`;

export const opens = (me: Me, { access }: Category) =>
    access === 'everyone'
        ? true
        : access === 'owner'
          ? me.isOwner
          : access.some((name) => allows(me, Permission[name]));

export const isCategory = (id: string): id is CategoryId => CATEGORIES.some((category) => category.id === id);

/** Where `/settings` leads: the first category the user opens, their own account at worst. */
export const firstCategory = (me: Me): CategoryId =>
    CATEGORIES.find((category) => opens(me, category))?.id ?? 'account';

export type Match = { category: Category; id: SettingId; applies?: Applies };

/** Lower case without accents, so that `Onesync` or `fingerprint` finds what is written otherwise. */
const folded = (text: string) =>
    text
        .normalize('NFD')
        .replace(/\p{Diacritic}/gu, '')
        .toLowerCase();

/**
 * The settings of the categories the user opens whose name, explanation or category holds every
 * word of the query, in the order the categories show them.
 */
export const search = (t: Messages, me: Me, query: string): Match[] => {
    const words = folded(query).split(/\s+/).filter(Boolean);
    if (words.length === 0) {
        return [];
    }
    return CATEGORIES.filter((category) => opens(me, category)).flatMap((category) =>
        category.settings
            .filter(({ owner }) => owner !== true || me.isOwner)
            .filter(({ id }) => {
                const { label, about } = t.settings.items[id];
                const text = folded(`${label} ${about} ${t.settings.categories[category.id].name}`);
                return words.every((word) => text.includes(word));
            })
            .map(({ id, applies }) => ({ category, id, applies })),
    );
};
