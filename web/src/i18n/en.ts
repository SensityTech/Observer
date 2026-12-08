// The source catalog. Every other locale is typed against it, so a key missing there fails the type
// check. Messages that take values are functions; they format with the helpers bound to this locale.

import type { ReactNode } from 'react';

import type { ActorKind } from '../api/generated/ActorKind';
import type { Applies } from '../api/generated/Applies';
import type { ApplyMode } from '../api/generated/ApplyMode';
import type { ArchetypeType } from '../api/generated/ArchetypeType';
import type { ArgumentChangeKind } from '../api/generated/ArgumentChangeKind';
import type { ArtifactSettingsProblem } from '../api/generated/ArtifactSettingsProblem';
import type { KeptSource } from '../api/generated/KeptSource';
import type { KeptKind } from '../api/generated/KeptKind';
import type { KeepMode } from '../api/generated/KeepMode';
import type { ArchiveSettingsProblem } from '../api/generated/ArchiveSettingsProblem';
import type { ArchiveJobKind } from '../api/generated/ArchiveJobKind';
import type { AuditAction } from '../api/generated/AuditAction';
import type { BackupError } from '../api/generated/BackupError';
import type { BackupPhase } from '../api/generated/BackupPhase';
import type { BanFilter } from '../api/generated/BanFilter';
import type { BanState } from '../api/generated/BanState';
import type { BagKind } from '../api/generated/BagKind';
import type { CfgRefusal } from '../api/generated/CfgRefusal';
import type { DebugWindow } from '../api/generated/DebugWindow';
import type { Edition } from '../api/generated/Edition';
import type { EditionClue } from '../api/generated/EditionClue';
import type { EventWay } from '../api/generated/EventWay';
import type { FindingSeverity } from '../api/generated/FindingSeverity';
import type { BeforeRestarts } from '../api/generated/BeforeRestarts';
import type { BuildPlatform } from '../api/generated/BuildPlatform';
import type { CfgFileProblem } from '../api/generated/CfgFileProblem';
import type { CfgFileState } from '../api/generated/CfgFileState';
import type { ChartCategory } from '../api/generated/ChartCategory';
import type { CommandRefusal } from '../api/generated/CommandRefusal';
import type { ConsoleRule } from '../api/generated/ConsoleRule';
import type { Contest } from '../api/generated/Contest';
import type { ConvarFlag } from '../api/generated/ConvarFlag';
import type { ConvarKind } from '../api/generated/ConvarKind';
import type { CrashForm } from '../api/generated/CrashForm';
import type { DatabaseEngine } from '../api/generated/DatabaseEngine';
import type { Difference } from '../api/generated/Difference';
import type { Differences } from '../api/generated/Differences';
import type { DropCategory } from '../api/generated/DropCategory';
import type { DropKind } from '../api/generated/DropKind';
import type { CrashConfidence } from '../api/generated/CrashConfidence';
import type { CrashNoteOrigin } from '../api/generated/CrashNoteOrigin';
import type { DropsRange } from '../api/generated/DropsRange';
import type { EndpointProtocol } from '../api/generated/EndpointProtocol';
import type { EntityKind } from '../api/generated/EntityKind';
import type { EntityOutcome } from '../api/generated/EntityOutcome';
import type { EnvironmentFact } from '../api/generated/EnvironmentFact';
import type { ErrorCode } from '../api/generated/ErrorCode';
import type { EscrowPolicy } from '../api/generated/EscrowPolicy';
import type { Feature } from '../api/generated/Feature';
import type { AudioFamily } from '../api/generated/clothing/AudioFamily';
import type { ComparedField } from '../clothing/compare';
import type { ClothingFeature } from '../clothing/features';
import type { GarmentSort } from '../clothing/model';
import type { ClothingTab } from '../clothing/search';
import type { Gender as ClothingGender } from '../api/generated/clothing/Gender';
import type { ClothingTarget } from '../api/generated/clothing/ClothingTarget';
import type { CompactionOptions } from '../api/generated/clothing/CompactionOptions';
import type { TextureCompression } from '../api/generated/clothing/TextureCompression';
import type { UnchangedCause } from '../api/generated/clothing/UnchangedCause';
import type { DeployOutcome } from '../api/generated/clothing/DeployOutcome';
import type { FormatLanguage } from '../api/generated/clothing/FormatLanguage';
import type { Issue } from '../api/generated/clothing/Issue';
import type { PackageSkipped } from '../api/generated/clothing/PackageSkipped';
import type { PackMode } from '../api/generated/clothing/PackMode';
import type { UnresolvedReason } from '../api/generated/clothing/UnresolvedReason';
import type { VersionCause } from '../api/generated/clothing/VersionCause';
import type { Severity as ClothingSeverity } from '../api/generated/clothing/Severity';
import type { SetAsideReason } from '../api/generated/clothing/SetAsideReason';
import type { Slot } from '../api/generated/clothing/Slot';
import type { FeatureTask } from '../api/generated/FeatureTask';
import type { FileChangeKind } from '../api/generated/FileChangeKind';
import type { FileFlag } from '../api/generated/FileFlag';
import type { FileFormat } from '../api/generated/FileFormat';
import type { FileKind } from '../api/generated/FileKind';
import type { FieldProblem } from '../api/generated/FieldProblem';
import type { FileProblem } from '../api/generated/FileProblem';
import type { FindingKind } from '../api/generated/FindingKind';
import type { FindingParams } from '../api/generated/FindingParams';
import type { FolderProblem } from '../api/generated/FolderProblem';
import type { Game } from '../api/generated/Game';
import type { HealthProblem } from '../api/generated/HealthProblem';
import type { HitchVerdict } from '../api/generated/HitchVerdict';
import type { IdentifierKind } from '../api/generated/IdentifierKind';
import type { InstallFailure } from '../api/generated/InstallFailure';
import type { JobKind } from '../api/generated/JobKind';
import type { JobStep } from '../api/generated/JobStep';
import type { LaunchProblem } from '../api/generated/LaunchProblem';
import type { LeaveReason } from '../api/generated/LeaveReason';
import type { LicenceState } from '../api/generated/LicenceState';
import type { LineKind } from '../api/generated/LineKind';
import type { LiveChangeKind } from '../api/generated/LiveChangeKind';
import type { LogLevel } from '../api/generated/LogLevel';
import type { MapImagery } from '../api/generated/MapImagery';
import type { ModelInfoKind } from '../api/generated/ModelInfoKind';
import type { NewFolderProblem } from '../api/generated/NewFolderProblem';
import type { NoticeReason } from '../api/generated/NoticeReason';
import type { NotWritable } from '../api/generated/NotWritable';
import type { OneSync } from '../api/generated/OneSync';
import type { Outcome } from '../api/generated/Outcome';
import type { PartialReason } from '../api/generated/PartialReason';
import type { PermissionArea } from '../api/generated/PermissionArea';
import type { PlayerSort } from '../api/generated/PlayerSort';
import type { PlayerViewEnd } from '../api/generated/PlayerViewEnd';
import type { PlayersFileProblem } from '../api/generated/PlayersFileProblem';
import type { PortProblem } from '../api/generated/PortProblem';
import type { ProfilerFailure } from '../api/generated/ProfilerFailure';
import type { Protection } from '../api/generated/Protection';
import type { Range } from '../api/generated/Range';
import type { ReadinessNoteKind } from '../api/generated/ReadinessNoteKind';
import type { ReadinessRule } from '../api/generated/ReadinessRule';
import type { ReadinessSeverity } from '../api/generated/ReadinessSeverity';
import type { ResourceChangeKind } from '../api/generated/ResourceChangeKind';
import type { ResourceState } from '../api/generated/ResourceState';
import type { RestorePhase } from '../api/generated/RestorePhase';
import type { DiskCfg } from '../api/generated/DiskCfg';
import type { DiskProblem } from '../api/generated/DiskProblem';
import type { DiskStart } from '../api/generated/DiskStart';
import type { ScheduleMode } from '../api/generated/ScheduleMode';
import type { ScheduleProblem } from '../api/generated/ScheduleProblem';
import type { ServerFolder } from '../api/generated/ServerFolder';
import type { ServerProgram } from '../api/generated/ServerProgram';
import type { ServerState } from '../api/generated/ServerState';
import type { Severity } from '../api/generated/Severity';
import type { SftpAuth } from '../api/generated/SftpAuth';
import type { SnapshotState } from '../api/generated/SnapshotState';
import type { SourceKind } from '../api/generated/SourceKind';
import type { SpawnFailure } from '../api/generated/SpawnFailure';
import type { StartCause } from '../api/generated/StartCause';
import type { StartKind } from '../api/generated/StartKind';
import type { StopSource } from '../api/generated/StopSource';
import type { SupportLevel } from '../api/generated/SupportLevel';
import type { TextureLeft } from '../api/generated/TextureLeft';
import type { TileKind } from '../api/generated/TileKind';
import type { ToolCloseReason } from '../api/generated/ToolCloseReason';
import type { ToolFileFormat } from '../api/generated/ToolFileFormat';
import type { ToolMode } from '../api/generated/ToolMode';
import type { ToolNoteKind } from '../api/generated/ToolNoteKind';
import type { ToolRunMode } from '../api/generated/ToolRunMode';
import type { ToolRunOutcome } from '../api/generated/ToolRunOutcome';
import type { ToolTrigger } from '../api/generated/ToolTrigger';
import type { TrendVerdict } from '../api/generated/TrendVerdict';
import type { RollbackReason } from '../api/generated/RollbackReason';
import type { UpdateBlock } from '../api/generated/UpdateBlock';
import type { UpdateStep } from '../api/generated/UpdateStep';
import type { UpdateWhen } from '../api/generated/UpdateWhen';
import type { VehicleClass } from '../api/generated/VehicleClass';
import type { DestinationKind } from '../api/backups';
import type { ResourceVerb } from '../api/resources';
import { parsePermissions, permissionKeys, type PermissionKey } from '../auth/permissions';
import type { InvisibleKind } from '../changes/invisible';
import type { DocMatch } from '../docs/model';
import type { LinkState } from '../live/realtime';
import type { LevelFilter as LogLevelFilter, Period as LogPeriod } from '../logs/search';
import type { ObserverChannel } from '../logs/words';
import type { WordKind } from '../console/complete';
import type { DiskFilter } from '../resources/disk';
import type { ListOrder, Filter as ResourceFilter } from '../resources/list';
import type { NotifyEvent, NotifyKind } from '../notify/events';
import type { Applies as SettingApplies, CategoryGroup, CategoryId, SettingId } from '../settings/catalog';
import type { LaunchStep, SetupStep } from '../setup/state';
import { formatBytes, formatDuration, formatNumber, plural } from './format';
import { numberParam, stringParam } from './params';

type Params = Record<string, unknown>;
export type ErrorMessage = string | ((params: Params) => string);

const count = (value: number, forms: { one: string; other: string }) =>
    `${formatNumber('en', value)} ${plural('en', value, forms)}`;

/** A clothing edit as a version's cause names it, read as words; one the panel does not know stays as it is. */
const EDIT_NAMES: Record<string, string> = {
    removeItems: 'a deletion',
    replaceWithDummies: 'a reservation of places',
    renameItem: 'a rename',
    moveItem: 'a move in the slot',
    changeSlot: 'a change of slot',
    changeGender: 'a change of gender',
    setSkin: 'a change of skin tone',
    setHighHeels: 'a heel height',
    setHairSwitch: 'the hair under a mask',
    setHairScale: 'the hair under a hat',
    setPropRenderAlpha: 'a prop’s transparency',
    setAudioPreset: 'a sound',
    setBehaviourFlags: 'the flags',
    setShopHidden: 'the shops',
    setTags: 'the tags',
    setCreator: 'the creator',
    duplicateItems: 'a copy',
    addDummies: 'reserved places added',
    removeTexture: 'a texture removed',
    moveTexture: 'a texture moved',
    addDummyTexture: 'a letter held',
    transferTexture: 'a texture given to another garment',
    sortTextures: 'the textures reordered',
    addTextures: 'textures added',
    replaceTexture: 'a texture replaced',
    attachEnhanced: 'Gen9 files added',
    clearEnhanced: 'Gen9 files taken off',
    attachFirstPerson: 'a first-person model added',
    clearFirstPerson: 'a first-person model taken off',
    attachPhysics: 'cloth physics added',
    clearPhysics: 'cloth physics taken off',
    addPack: 'a new pack',
    updatePack: 'a pack’s settings',
    removePack: 'a pack removed',
    moveToPack: 'a move to another pack',
    compactPacks: 'the packs compacted',
    rebalanceProps: 'the props rebalanced',
    setOptions: 'the build options',
    setDetails: 'the resource’s details',
    setDuplicateExclusions: 'the duplicates kept',
    setFormat: 'an output format',
    removeFormat: 'an output format removed',
    duplicateTexture: 'a texture duplicated',
    optimiseTextures: 'textures optimised',
    cleanModels: 'models cleaned',
    changeModels: 'a model changed',
    replaceEmbedded: 'an embedded texture replaced',
    generateLods: 'levels of detail made',
    setDisabledRules: 'the checks turned off',
    setWaiver: 'a check let pass',
    mergeAddonPacks: 'the addon packs merged',
    keepSuiteNames: 'the names of further collections already built kept',
};

const list = (items: string[]) => new Intl.ListFormat('en', { type: 'conjunction' }).format(items);

/** What the API refuses of a licence typed with a note: the allowlist's, the maintenance list's. */
const licenceOrNote = (params: Params) =>
    stringParam(params, 'field') === 'note'
        ? typeof params.maxNote === 'number'
            ? `Write a note of ${formatNumber('en', params.maxNote)} characters at most.`
            : 'This note is too long.'
        : 'This is not a licence: give license: and its 40 hex digits, or the 40 digits alone.';

const ORDINAL_SUFFIXES: Partial<Record<Intl.LDMLPluralRule, string>> = { one: 'st', two: 'nd', few: 'rd' };

/** `1st`, `2nd`, `3rd`, `11th`. */
const ordinal = (value: number) =>
    `${formatNumber('en', value)}${ORDINAL_SUFFIXES[new Intl.PluralRules('en', { type: 'ordinal' }).select(value)] ?? 'th'}`;

const permissions = {
    dashboardView: { name: 'View the dashboard', description: 'Server state, statistics and charts.' },
    consoleView: {
        name: 'View the console',
        description: 'The live FXServer output, which can show player addresses.',
    },
    consoleWrite: {
        name: 'Send console commands',
        description: 'Any command FXServer accepts, which reaches everything the server can.',
    },
    serverControl: {
        name: 'Start and stop the server',
        description:
            'Start, stop and restart FXServer, now or once at a set time, and kick everyone connected at once.',
    },
    scheduleManage: {
        name: 'Manage the schedule',
        description: 'Add, change and remove scheduled restarts.',
    },
    artifactsView: { name: 'View builds', description: 'The FXServer builds installed and available.' },
    artifactsManage: {
        name: 'Manage builds',
        description: 'Download, install and switch FXServer builds, which changes what the host runs.',
    },
    usersManage: {
        name: 'Manage users',
        description: 'Create accounts and grant them the permissions you hold yourself.',
    },
    auditView: {
        name: 'View the audit log',
        description: 'Every action taken in Observer, by whom and from where.',
    },
    settingsView: { name: 'View settings', description: "Observer's configuration." },
    settingsManage: { name: 'Change settings', description: "Change Observer's configuration." },
    logsDownload: { name: 'Download logs', description: "Observer's and FXServer's log files." },
    diagnosticsView: {
        name: 'View diagnostics',
        description:
            'Processes FXServer starts and their command lines, its connections, crash and hang analyses.',
    },
    filesManage: {
        name: 'Manage file access',
        description:
            "Give accounts Read and Assets groups over the server's files, take access away and end sessions.",
    },
    playersView: {
        name: 'View players',
        description: "Who is connected, and each player's names, licence, play time and disconnections.",
    },
    playerIdentifiersView: {
        name: 'View player identifiers',
        description:
            'Every identifier a player showed, hardware tokens included, and the other licences they link to.',
    },
    dropsView: {
        name: 'View player drops',
        description: 'Drop rates, categories, crash signatures and kicking resources, without any player.',
    },
    changesView: {
        name: 'View changes',
        description:
            'What each start of the server ran from: resources, versions, files, sizes and who changed them.',
    },
    changesContent: {
        name: 'Read changed files',
        description:
            "Line diffs and whole files of the server's resources, secrets hidden. The server's code is its most valuable asset.",
    },
    backupsView: {
        name: 'View backups',
        description:
            "The game database's backups: when they run, where their copies go and what they weigh, without any password or key.",
    },
    backupsRun: {
        name: 'Run backups',
        description: 'Back up the game database now, or cancel the backup under way.',
    },
    backupsDownload: {
        name: 'Download backups',
        description:
            'A backup is the whole game database: every player, and whatever secrets resources keep in it.',
    },
    backupsRestore: {
        name: 'Restore backups',
        description:
            'Write a backup back over the game database while FXServer is stopped: every player goes back to that time.',
    },
    bansView: {
        name: 'View bans',
        description: 'Who is banned, why, for how long and by whom, with their names and licences.',
    },
    playersBan: {
        name: 'Ban players',
        description: 'Keep a player out of the server, and drop them if they are connected.',
    },
    bansLift: {
        name: 'Lift bans',
        description: 'Let a banned player back in, whoever banned them.',
    },
    playersMap: {
        name: 'See the live map',
        description: 'Where every connected player stands, as the server sees it, a few times a minute.',
    },
    resourcesControl: {
        name: 'Start and stop resources',
        description:
            'Start, stop and restart a resource of the running server, and have FXServer read its resource folders again.',
    },
    entitiesView: {
        name: 'See the entities',
        description:
            "The server's vehicles, peds and objects: their model, the resource that created them and where they stand. Who owns one also takes See the live map.",
    },
    entitiesDelete: {
        name: 'Delete entities',
        description:
            'Delete vehicles, peds and objects from the game, up to a hundred at a time. Players near them see them vanish.',
    },
    playersKick: {
        name: 'Kick players',
        description: 'Drop a connected player, who reads the kick message and can connect again.',
    },
    playersAnnounce: {
        name: 'Send announcements',
        description: "Write to every connected player, through whatever the server's resources show.",
    },
    playersMessage: {
        name: 'Message players',
        description: "Write to one connected player, through whatever the server's resources show.",
    },
    bansEdit: {
        name: 'Edit bans',
        description:
            'Change the reason or the end of an active ban, whoever made it. A ban made to end sooner lets its player back in sooner.',
    },
    allowlistManage: {
        name: 'Manage the allowlist',
        description:
            'Approve or deny the players who ask to get in, approve a licence ahead of a first visit, and take an approval back.',
    },
    logsView: {
        name: 'Read the log channels',
        description:
            "What the server's resources write to their channels, and Observer's own: connections, bans, kicks, messages and the server's starts and crashes.",
    },
    logsPrivate: {
        name: 'Read the private channels',
        description:
            "The channels the owner keeps private and the lines a resource marks private, the console's commands and the staff's actions among them.",
    },
    logsExport: {
        name: 'Export the log channels',
        description:
            'Download the lines a filter of the Logs page shows, of the channels the account reads, as CSV or JSON lines. Each export is in the audit log.',
    },
    clothingView: {
        name: 'See the clothing',
        description:
            'The clothing projects, their garments, versions and findings, and where each deployment stands.',
    },
    clothingManage: {
        name: 'Manage the clothing',
        description:
            'Create and take over clothing projects, import and edit garments, undo, restore a version or the trash. Every change goes in place at the next start.',
    },
    clothingDeploy: {
        name: 'Deploy the clothing',
        description: 'Put back the resource before the latest deployment, at the next start.',
    },
    playersWatch: {
        name: "Watch a player's view",
        description:
            'See live what a connected player sees in their game, and who else watches. The player is not told.',
    },
    crashNotesWrite: {
        name: 'Write the crash knowledge',
        description:
            'Write and edit what a crash means, note what was found on a player’s crash, and import or export the knowledge file shared with other servers.',
    },
} satisfies Record<PermissionKey, { name: string; description: string }>;

const permissionNames = (hex: string) =>
    list(permissionKeys(parsePermissions(hex)).map((key) => permissions[key].name));

const isPermissionKey = (key: string): key is PermissionKey => Object.hasOwn(permissions, key);

const features = {
    sftp: 'File access over SFTP',
    changes: 'File changes',
    tools: 'Server tools',
    diagnostics: 'Diagnostics',
    metrics: 'Statistics',
    players: 'Players',
    drops: 'Player drops',
    updates: 'Updates',
    debug: 'Debug',
    entities: 'Entities',
    logs: 'Log channels',
    clothing: 'Clothing',
    views: 'Player views',
    restore: 'Database restores',
    crashKnowledge: 'Crash knowledge',
    servers: 'Several servers',
    hub: 'Hub',
    node: 'Node',
} satisfies Record<Feature, string>;

const isFeature = (key: string): key is Feature => Object.hasOwn(features, key);

const backupProblems = {
    launchNotConfigured: 'Set the server up first: the connection comes from its cfg.',
    sourceMissing: 'The cfg sets no mysql_connection_string.',
    sourceUnreadable: 'The connection cannot be used as it is written.',
    clientMissing: 'No dump tool was found. Install the MariaDB or MySQL client on this host.',
    dumpFailed: 'The dump tool failed.',
    dumpIncomplete: 'The dump ended before its last line.',
    verifyFailed: 'The file read back is not the one written.',
    diskFull: 'The disk is full.',
    io: 'A file could not be written or read.',
    unreachable: 'The host does not answer.',
    authentication: 'The login was refused.',
    hostKeyUnknown: "The server's host key is not trusted yet. Test the connection, then trust its key.",
    hostKeyMismatch: 'The server showed another host key than the trusted one.',
    hostKeyAlgorithm: 'The server offers only RSA host keys: give it an Ed25519 one.',
    permissionDenied: 'Permission denied.',
    remote: 'The remote end refused the request.',
    tooLarge: 'The file is larger than one upload takes.',
    timedOut: 'It took too long.',
    insideServerFolder: "The folder is inside the server's, which its resources read.",
    cancelled: 'Cancelled.',
    interrupted: 'Observer stopped during the backup.',
    safetyBackupFailed: 'The backup of the database as it was could not be made, so nothing was restored.',
    restoreFailed: "The database refused the backup's SQL.",
} satisfies Record<BackupError, string>;

const updateBlocks = {
    developmentBuild:
        'This Observer was built from source, not downloaded from a release: update it by building it again.',
    noReleaseKey:
        'This Observer was built without the key releases are signed with, so it cannot tell a genuine release: install the next one by hand.',
    readOnly:
        'The account that runs Observer cannot write next to its executable, so it cannot replace it. Under systemd, keep Observer out of /usr and /etc.',
} satisfies Record<UpdateBlock, string>;

const isUpdateBlock = (key: string): key is UpdateBlock => Object.hasOwn(updateBlocks, key);

const commandRefusals = {
    empty: 'Type a command first.',
    tooLong: 'This command is too long: 1,024 bytes at most.',
    controlCharacter: 'Remove the control characters from the command.',
    reserved: 'observer_cmd is reserved to Observer: no account can send it.',
} satisfies Record<CommandRefusal, string>;

const isCommandRefusal = (key: string): key is CommandRefusal => Object.hasOwn(commandRefusals, key);

// What failed, without the folders it names: those are the owner's, and the console has them.
const spawnFailures = {
    notConfigured: 'no launch settings are saved.',
    invalidSettings: 'this host refuses its launch settings.',
    notABuild: 'the build folder holds no FXServer program.',
    missingData: 'the server data folder does not exist.',
    cfgUnreadable: 'the server cfg cannot be read.',
    bridge: 'the observer bridge could not be written into the build.',
    spawn: 'the system refused to start the process.',
} satisfies Record<SpawnFailure, string>;

const isSpawnFailure = (key: string): key is SpawnFailure => Object.hasOwn(spawnFailures, key);

const healthProblems = {
    httpLate: 'its HTTP endpoint answers late',
    heartbeatLate: 'the bridge heartbeat is late',
    mainThreadStalled: 'its main thread stalled',
    probeUnauthorized: 'its performance probe refuses Observer',
    watchdogBark: 'its watchdog reported a stuck thread',
} satisfies Record<HealthProblem, string>;

const playersFileProblems = {
    missing: 'Nothing is at this path on the host.',
    notAFile: 'This is not a plain file: a folder, a link or a device.',
    tooLarge: 'This file is over 512 MB, more than a players database holds.',
    unreadable: 'Observer cannot read this file: check its permissions.',
    notPlayersDatabase: "This file is not txAdmin's players database.",
    unsupportedVersion:
        'txAdmin wrote this file in a format Observer does not read. Open it once with a current txAdmin, then import it again.',
    notLocal: 'Give the full path of a file on this host, not a network share or a relative path.',
} satisfies Record<PlayersFileProblem, string>;

const isPlayersFileProblem = (key: string): key is PlayersFileProblem =>
    Object.hasOwn(playersFileProblems, key);

const ranges = {
    '1h': '1h',
    '6h': '6h',
    '24h': '24h',
    '7d': '7d',
    '30d': '30d',
} satisfies Record<Range, string>;

/** An endpoint a finding names: `the TCP endpoint 0.0.0.0:30120`. */
const endpointOf = ({ protocol, address }: FindingParams) => {
    const name = protocol === 'udp' ? 'UDP' : 'TCP';
    return address === undefined ? `a ${name} endpoint` : `the ${name} endpoint ${address}`;
};

// What a finding of the cfg says; the panel shows its file and line beside it.
const cfgFindings = {
    noEndpoint: () =>
        'Adds no endpoint: FXServer would listen nowhere, so neither players nor Observer could reach it.',
    endpointInvalid: (params) => `Adds ${endpointOf(params)}, which is not one ip:port address.`,
    endpointOnPanel: (params) =>
        `Adds ${endpointOf(params)} on the panel's port: FXServer and Observer cannot both listen there.`,
    endpointOnOtherServer: (params) =>
        `Adds ${endpointOf(params)}, which the server ${params.server ?? ''} adds too: only one of them can listen there.`,
    endpointUnpaired: (params) =>
        `Adds ${endpointOf(params)} without its ${params.protocol === 'udp' ? 'TCP' : 'UDP'} twin: players cannot connect.`,
    endpointDuplicate: (params) => `Adds ${endpointOf(params)} again.`,
    endpointReserved: (params) =>
        `Adds ${endpointOf(params)} among txAdmin's ports, 40120 to 40150: fine under Observer, but a txAdmin running on this host takes them.`,
    portInUse: (params) =>
        `Adds ${endpointOf(params)} on a port FXServer cannot listen on now: another program holds it, or the system reserves it.`,
    startsMonitor: (params) =>
        `Starts txAdmin's ${params.name ?? ''} resource, which only runs under txAdmin.`,
    setsServerMode: () => "Sets txAdminServerMode: FXServer starts txAdmin's monitor resource by itself.",
    setsMonitorMode: () => 'Sets monitorMode, which only txAdmin reads.',
    setsObserverConvar: (params) =>
        `Sets ${params.name ?? ''}, which Observer sets at each launch: Observer's value wins.`,
    plusCommand: (params) => `Writes ${params.name ?? ''}, which FXServer only reads on its command line.`,
    licenceMissing: () => 'Sets no licence key: FXServer stops at start.',
    licenceUnusable: (params) =>
        params.licence === 'placeholder'
            ? 'Sets a placeholder for the licence key: FXServer stops at start.'
            : 'Sets a licence key that does not look like one Cfx.re gives.',
    maxClientsInvalid: (params) => `Sets sv_maxclients to ${params.value ?? ''}, outside 1 to 2048.`,
    maxClientsNeedOneSync: (params) =>
        `Allows ${count(params.count ?? 0, { one: 'player', other: 'players' })}: more than 32 needs OneSync on.`,
    gameInvalid: (params) => `Sets gamename to ${params.value ?? ''}, neither gta5 nor rdr3.`,
    gameTwice: (params) => `Sets gamename again, to ${params.value ?? ''}.`,
    gameMismatch: (params) =>
        params.value === undefined
            ? 'Sets no gamename, so FXServer runs GTA V, not RedM.'
            : `Sets gamename to ${params.value}, another game than this server's edition runs.`,
    noEffectOnEnhanced: (params) =>
        `Sets ${params.name ?? ''}, which does nothing on FiveM Enhanced${params.instead === undefined ? '' : `: Cfx.re points to ${params.instead}`}.`,
    removedOnEnhanced: (params) =>
        `Runs ${params.name ?? ''}, which FiveM Enhanced no longer has${params.instead === undefined ? '' : `: use ${params.instead} instead`}.`,
    poolFixedOnEnhanced: (params) =>
        `Grows the pool ${params.name ?? ''}, which FiveM Enhanced does not grow.`,
    endpointsOnEnhanced: (params) =>
        `Adds a second ${params.protocol === 'udp' ? 'UDP' : 'TCP'} endpoint, ${params.address ?? ''}: FiveM Enhanced takes one of each.`,
    gameBuildOnEnhanced: (params) =>
        `Sets sv_enforceGameBuild to ${params.value ?? ''}: FiveM Enhanced runs the latest game build, or the base game with 1.`,
    resourceMissing: (params) =>
        `Starts ${params.name ?? ''}, which is no resource of the server folder or of the build.`,
    resourceMissingMore: (params) =>
        `Starts ${count(params.count ?? 0, { one: 'more resource that is', other: 'more resources that are' })} missing.`,
    execMissing: (params) => `Runs ${params.target ?? ''}, which cannot be read.`,
    execOutside: (params) =>
        `Runs ${params.target ?? ''}, outside the server folder: FXServer runs it, Observer did not check it.`,
    execResource: (params) =>
        `Runs ${params.target ?? ''} from a resource: FXServer runs it, Observer did not check it.`,
    execTooDeep: (params) =>
        `Runs ${params.target ?? ''}, more than 5 files deep: FXServer runs it, Observer did not check it.`,
    execRepeated: (params) =>
        `Runs ${params.target ?? ''} again: FXServer runs it each time, and a loop never ends.`,
    editedByTxAdmin: (params) =>
        `Holds ${count(params.count ?? 0, { one: 'line', other: 'lines' })} txAdmin commented out: Observer leaves them as they are.`,
} satisfies Record<FindingKind, (params: FindingParams) => string>;

/** What else could put another file in a `.ytyp`'s place. */
const contestText = (by: Contest) => {
    switch (by.kind) {
        case 'sameName':
            return `${by.path} in ${by.resource} has the same name and may be loaded in its place`;
        case 'sibling':
            return `${by.path}, of the same name in the same resource, may be sent in its place`;
        case 'requested':
            return `${by.resource} requests it with DLC_ITYP_REQUEST`;
        case 'manifest':
            return `${by.path} in ${by.resource} lists it`;
    }
};

const notWritableText = (why: NotWritable) => {
    switch (why.kind) {
        case 'layout':
            return `its layout is not one the fix is proven on (${why.detail})`;
        case 'readOnly':
            return 'it is read-only';
        case 'linked':
            return 'it is reached through a link';
        case 'refused':
            return 'Observer never changes it';
    }
};

/** Why the duplicate archetypes tool leaves a group, naming the file or resource in question. */
const leaveReasonText = (reason: LeaveReason) => {
    switch (reason.kind) {
        case 'definitionsDiffer':
            return 'The copies differ, and only identical copies are fixed.';
        case 'severalResources':
            return 'The copies are in several resources, which can start and stop apart.';
        case 'escrowed':
            return 'A copy is in a resource protected by the asset escrow: pass its files and entries on to its author.';
        case 'interior':
            return 'A copy defines an interior (an MLO), whose removal could take the whole interior away.';
        case 'mixedSources':
            return 'A .ytyp copy meets a .meta one.';
        case 'contested':
            return `${reason.file}: ${contestText(reason.by)}.`;
        case 'manifestDependent':
            return `${reason.file} is listed by ${reason.manifest}, which may load it only with the maps that need it.`;
        case 'notWritable':
            return `${reason.file} cannot be changed: ${notWritableText(reason.why)}.`;
        case 'excluded':
            return `${reason.resource} is excluded in the settings.`;
    }
};

const fileFormats = {
    rsc7: 'RSC7',
    escrowed: 'escrowed',
    pso: 'PSO',
    rbf: 'RBF',
    xml: 'XML',
    empty: 'empty',
    unknown: 'unknown',
} satisfies Record<FileFormat, string>;

const fileProblemText = (problem: FileProblem) => {
    switch (problem.kind) {
        case 'format':
            if (problem.found === 'escrowed') {
                return 'Encrypted by the asset escrow.';
            }
            return problem.found === 'empty'
                ? 'The file is empty.'
                : `Its format is not one the tool reads: ${fileFormats[problem.found]}.`;
        case 'invalid':
            return `Not valid: ${problem.error}`;
        case 'io':
            return `Could not be read: ${problem.error}`;
    }
};

export const en = {
    app: {
        name: 'Observer',
        skipToContent: 'Skip to content',
        plainHttp: {
            title: 'Unencrypted connection.',
            body: 'Passwords and console commands travel in clear text. Put Observer behind an HTTPS proxy or reach it over a VPN.',
        },
    },
    common: {
        cancel: 'Cancel',
        close: 'Close',
        copy: 'Copy',
        copied: 'Copied',
        copyBlocked: 'Copying is blocked here: the text is selected, copy it with your keyboard.',
        copyBlockedValue: (value: string) => `Copying is blocked here. The full value is ${value}.`,
        showPassword: 'Show the password',
        loading: 'Loading',
        retry: 'Try again',
        reload: 'Reload',
        optional: 'optional',
        today: 'Today',
        yesterday: 'Yesterday',
        todayInline: 'today',
        yesterdayInline: 'yesterday',
        labelled: (label: string, value: string) => `${label}: ${value}`,
    },
    nav: {
        label: 'Sidebar',
        sections: 'Sections',
        open: 'Open the menu',
        close: 'Close the menu',
        overview: 'Overview',
        statistics: 'Statistics',
        starts: 'Starts',
        findings: 'Console findings',
        console: 'Console',
        resources: 'Resources',
        groupPlayers: 'Players',
        groupServer: 'Server',
        groupInsights: 'Insights',
        groupDebug: 'Debug',
        debugEvents: 'Events',
        debugBags: 'State bags',
        debugHttp: 'HTTP requests',
        debugThreads: 'Threads',
        debugProfiler: 'Profiler',
        logs: 'Logs',
        maintenance: 'Maintenance',
        docs: 'Documentation',
        settings: 'Settings',
        schedule: 'Restarts',
        artifacts: 'FXServer builds',
        audit: 'Audit log',
        diagnostics: 'Diagnostics',
        players: 'Players',
        map: 'Live map',
        bans: 'Bans',
        entities: 'Entities',
        allowlist: 'Allowlist',
        waitingCount: (value: number) => count(value, { one: 'request waiting', other: 'requests waiting' }),
        changes: 'File changes',
        tools: 'Tools',
        cfg: 'server.cfg',
        backups: 'Backups',
        clothing: 'Clothing',
        alertCount: (value: number) => count(value, { one: 'alert', other: 'alerts' }),
        logAlertCount: (value: number) => count(value, { one: 'new log alert', other: 'new log alerts' }),
    },
    theme: {
        label: 'Theme',
        dark: 'Dark',
        light: 'Light',
        switchToDark: 'Switch to dark theme',
        switchToLight: 'Switch to light theme',
    },
    language: {
        current: (language: string) => `Language: ${language}`,
        menu: 'Languages',
    },
    shell: {
        server: 'Game server',
        serverUnknown: 'port not known yet',
        serverSwitch: 'Server',
        serverIdle: (name: string) => `${name} (not running)`,
        port: (port: string) => `port ${port}`,
        nodeSwitch: 'Node',
        thisObserver: 'This Observer',
        nodeAway: (name: string, state: string) => `${name} (${state})`,
        node: {
            offline: (name: string) => `${name} is offline.`,
            lastSeen: (when: string) => `Last seen ${when}.`,
            offlineAbout:
                'Its servers show as they were then, and nothing can be done on them until it is back.',
            outdated: (name: string) => `${name} needs an update.`,
            outdatedAbout: (version: string | null) =>
                version === null
                    ? "It runs another version of Observer than this hub's: nothing goes through until one of them is updated."
                    : `It runs Observer ${version}, another version than this hub's: nothing goes through until one of them is updated.`,
            unpaired: (name: string) => `${name} is not paired.`,
            unpairedAbout:
                'Nothing goes through until it pairs again, with the string Settings › Nodes shows.',
            featureThere:
                "On a node's server, this feature is turned on and off in the node's own panel, under Settings › Features.",
        },
    },
    status: {
        label: 'Server status',
        state: 'State',
        edition: 'Edition',
        enhanced: 'Enhanced',
        build: 'Build',
        playerCount: (online: string, max: string | null) => (max === null ? online : `${online} / ${max}`),
        unknown: 'n/a',
        upFor: (uptime: string) => `up ${uptime}`,
        forTime: (lasted: string) => `for ${lasted}`,
        waitingFor: (resources: number) =>
            `waiting for ${count(resources, { one: 'resource', other: 'resources' })}`,
        resources: (started: number, of: number | null) =>
            of === null
                ? count(started, { one: 'resource', other: 'resources' })
                : `${formatNumber('en', started)} of ${count(of, { one: 'resource', other: 'resources' })}`,
        nextRestart: 'Next restart',
        none: 'None',
        inTime: (left: string) => `in ${left}`,
        probation: 'probation',
        nextBuild: (build: string) => `next ${build}`,
        // How the panel's own figures arrive, shown only while they no longer arrive live.
        linkLabel: 'Live link',
        link: {
            connecting: 'Connecting',
            live: 'Live',
            offline: 'Offline',
            // Only another Observer version or an ended session refuses the link: a reload settles both.
            refused: 'Reload needed',
        } satisfies Record<LinkState, string>,
    },
    online: {
        label: 'Players online',
        title: 'Online now',
        slots: (max: string) => `/ ${max} slots`,
        of: (max: string) => `/ ${max}`,
        count: (online: string, max: string | null) =>
            max === null ? `${online} connected` : `${online} of ${max} slots taken`,
        trend: 'Players over the last hour',
        search: 'Find a player',
        searchHint: 'Name, ID or licence',
        sort: 'Sort the players by',
        sorts: { name: 'Name', id: 'ID', time: 'Time', ping: 'Ping' },
        hide: 'Hide the players column',
        show: (players: string) => `Show the players online, ${players}`,
        close: 'Close the players list',
        empty: 'Nobody is connected.',
        noMatch: 'No player matches.',
        loading: 'Reading who is connected',
        failed: 'Who is connected could not be read. It is read again in 10 s.',
        highPing: 'High ping',
        pingUnknown: 'n/a',
        row: (name: string, id: number, time: string, ping: string) =>
            `${name}, ID ${id}, connected for ${time}, ping ${ping}`,
        joined: (name: string, ago: string) => `${name} joined · ${ago} ago`,
        someone: (id: number) => `Player ${id}`,
    },
    account: {
        menu: (username: string) => `Account menu for ${username}`,
        owner: 'Owner',
        permissions: (value: number) => count(value, { one: 'permission', other: 'permissions' }),
        myAccount: 'My account',
        signOut: 'Sign out',
        about: 'About Observer',
    },
    palette: {
        label: 'Go to a page, a setting or a player',
        placeholder: 'A page, a setting, an event, a player online',
        results: 'Results',
        page: 'Page',
        tool: 'Tool',
        doc: (kind: string) => `Documentation · ${kind}`,
        docKinds: {
            section: 'Section',
            event: 'Event',
            export: 'Export',
            txadmin: "txAdmin's event",
        } satisfies Record<DocMatch['kind'], string>,
        setting: (category: string) => `Setting · ${category}`,
        player: (netId: number) => `Player online · #${netId}`,
        none: 'Nothing matches.',
    },
    debug: {
        counting: (since: string, reporting: number) =>
            `counting since ${since} · ${count(reporting, { one: 'resource reports', other: 'resources report' })}`,
        silent: (resources: number) =>
            `${count(resources, { one: 'started resource does', other: 'started resources do' })} not`,
        silentAbout:
            'A resource counts where it runs Lua on the server. Maps, clothes and client-only resources have nothing to count there, and resources in JavaScript or C# do not count yet.',
        silentMore: (more: number) => `and ${formatNumber('en', more)} more`,
        window: 'Window',
        windows: { '1m': '1 min', '5m': '5 min', '15m': '15 min' } satisfies Record<DebugWindow, string>,
        pause: 'Pause',
        resume: 'Resume',
        paused: 'Paused: this page stopped refreshing. The server keeps counting.',
        truncated:
            'There was more than Observer keeps apart: the busiest rows are here, and the rest was left out.',
        loadFailed: 'The counts could not be read.',
        aSecond: 'a second',
        aMinute: 'a minute',
        rate: (value: string) => `${value} a second`,
        underTenth: '< 0.1',
        bytesRate: (bytes: string) => `${bytes}/s`,
        sizes: (each: string, largest: string) => `${each} · ${largest}`,
        resources: (names: string[], more: number) =>
            more === 0 ? list(names) : `${names[0]} and ${count(more, { one: 'other', other: 'others' })}`,
        resourceCount: (resources: number) => count(resources, { one: 'resource', other: 'resources' }),
        player: (netId: number) => `#${netId}`,
        unnamed: 'Unnamed',
        left: 'no longer online',
        search: 'Find',
        noMatch: 'Nothing matches.',
        off: {
            title: 'Debug is off',
            about: "Events, state bags, HTTP requests and how long Lua threads run are counted inside each resource, and FXServer's own profiler can be run from the panel. Nothing counts until you turn this on.",
            turnOn: 'Turn on at the next start',
            ownerOnly: 'The owner turns it on, here or in Settings, under Features.',
            locked: 'observer.toml turns Debug off on this host: only a change there turns it on.',
            changes: 'What turning it on changes',
            points: [
                {
                    title: 'Two lines in the build',
                    text: "At each start, Observer adds one line at the top and one at the end of the build's citizen/scripting/lua/scheduler.lua, and keeps the original beside it. Turned off, the file is the original again at the next start.",
                },
                {
                    title: 'Each resource counts for itself',
                    text: "Names, counts, sizes and times, sent once a second on the channel the bridge already reports on. Nothing is added to your resources' folders.",
                },
                {
                    title: 'Never the content',
                    text: 'No event payload, no state bag value, no path, query or body of a request. Observer keeps names and numbers, and for a thread that ran long, the file and line it waited at, as an error would show them.',
                },
                {
                    title: 'Fifteen minutes, in memory',
                    text: 'The pages show the last 1, 5 or 15 minutes and forget the rest. Only the hosts each resource has called are written down, to mark the new ones.',
                },
                {
                    title: 'A cost to watch',
                    text: 'Each resource does a little more on every event it sends or receives, and each time one of its threads waits. See what that makes on your server, and turn Debug off once you have your answer: the resources stop counting at the next start of FXServer.',
                },
                {
                    title: 'Lua first',
                    text: 'Resources in JavaScript or C# do not count yet. Each page says how many started resources do not report.',
                },
            ],
        },
        waiting: {
            title: 'On, waiting for a start',
            running:
                'FXServer started before Debug was on, so its resources do not count yet. They will from its next start: restart it from the bar above when it suits you.',
            stopped: 'FXServer is not running. Its resources count from its next start.',
            turnOff: 'Turn off',
        },
        notInEdition: {
            title: 'Not on FiveM Enhanced yet',
            about: 'FiveM Enhanced builds have no Lua scheduler for Observer to hook, so the resources of this server count nothing: no events, state bags, HTTP requests or thread times. The server starts as usual, and Observer leaves its build alone.',
        },
        refused: {
            title: 'On, but the build refused it',
            about: "Observer left the build's scheduler as it was at this start, so nothing is counted. FXServer started all the same.",
            said: (reason: string) => `What happened: ${reason}`,
        },
        events: {
            title: 'Events',
            lead: 'What each resource sends and receives, counted inside the resources themselves. Names, counts and sizes: never what an event carries.',
            totals: {
                toClients: 'To clients',
                fromClients: 'From clients',
                local: 'Between resources',
                localAbout: 'stay on the server',
                handlers: 'In handlers',
                handlersUnit: 'ms a second',
                handlersAbout: 'of the main thread',
                refused: 'Refused',
                refusedIn: (window: string) => `in ${window}`,
                refusedBy: (players: number) =>
                    players === 0 ? 'none' : `from ${count(players, { one: 'client', other: 'clients' })}`,
            },
            traffic: (window: string) => `Traffic with clients, last ${window}`,
            trafficTo: 'to clients',
            trafficFrom: 'from clients',
            trafficLabel: (to: string, from: string) =>
                `Bytes a second with clients over the window: ${to} to clients and ${from} from clients at the end.`,
            view: 'Group by',
            views: { events: 'By event', resources: 'By resource', players: 'By player', refused: 'Refused' },
            find: 'Event or resource',
            none: 'No event in this window.',
            columns: {
                event: 'Event',
                way: 'Way',
                resource: 'Resource',
                rate: 'A second',
                sizes: 'Size, each · largest',
                clients: 'With clients',
                toClients: 'To clients',
                fromClients: 'From clients',
                local: 'From the server',
                handlers: 'In handlers',
                player: 'Player',
                sent: 'Sent',
                top: 'Sends most',
                times: 'Times',
            },
            ways: {
                fromClients: 'from clients',
                toClient: 'to one client',
                toAll: 'to everyone',
                local: 'between resources',
                fromEngine: 'from the engine',
            } satisfies Record<EventWay, string>,
            staysHere: 'stays on the server',
            msEach: (ms: string) => `${ms} ms each`,
            msASecond: (ms: string) => `${ms} ms a second`,
            picked: {
                rate: 'Rate',
                size: 'Size',
                sizeValue: (each: string, largest: string) => `${each} each · ${largest} at most`,
                handler: 'In its handler',
                senders: 'Sent most by',
                sendersAbout:
                    'Counted, never read. A client far above the others is worth a look: a click opens their profile, with their history and the ban.',
            },
            refusedCard: {
                title: (refused: number, window: string) =>
                    `Refused, ${formatNumber('en', refused)} in ${window}`,
                about: 'Events a client sent that no resource opened to clients. FXServer dropped them: this is who tried.',
                all: 'See them all',
                none: 'No client sent an event that no resource opened to clients.',
                unknown: 'unknown client',
            },
        },
        bags: {
            title: 'State bags',
            lead: 'What resources write into state bags, and how much of it goes out to clients. Keys, counts and sizes: never the values.',
            totals: {
                writes: 'Writes',
                writesBy: (resources: number) =>
                    `by ${count(resources, { one: 'resource', other: 'resources' })}`,
                written: 'Written',
                writtenAbout: 'in all bags',
                sent: 'Sent to clients',
                sentShare: (share: string) => `${share} of what is written`,
                keys: 'Keys',
                keysUnit: 'written',
                keysIn: (window: string) => `in the last ${window}`,
            },
            view: 'Group by',
            views: { keys: 'By key', resources: 'By resource' },
            find: 'Key or resource',
            none: 'No state bag was written in this window.',
            columns: {
                key: 'Key',
                bag: 'Bag',
                by: 'Written by',
                rate: 'A second',
                sizes: 'Size, each · largest',
                sent: 'Sent to clients',
                resource: 'Resource',
                written: 'Written',
                keys: 'Keys',
            },
            kinds: {
                global: 'global',
                player: 'player',
                entity: 'entity',
                localEntity: 'local entity',
                other: 'other',
            } satisfies Record<BagKind, string>,
            every: 'every write',
            some: (share: string) => `${share} of the writes`,
            staysHere: 'stays on the server',
            largest: 'Largest single writes',
            largestOf: (bag: string, key: string) => `${bag} · ${key}`,
            toClients: 'sent to clients',
            reading: 'How to read it',
            readingAbout:
                'A key written often and sent to clients is traffic for every player in range of its bag. Watch the rate and what is sent together: a resource that writes a value that did not change sends it all the same.',
        },
        http: {
            title: 'HTTP requests',
            lead: 'The requests resources send out of the server. Observer keeps the host and nothing else of the address: a path or a query often holds a webhook token or a key.',
            totals: {
                requests: 'Requests',
                requestsBy: (resources: number) =>
                    `by ${count(resources, { one: 'resource', other: 'resources' })}`,
                sent: 'Sent',
                sentAbout: 'in request bodies',
                hosts: 'Hosts',
                hostsUnit: 'called',
                hostsNew: (hosts: number) =>
                    hosts === 0 ? 'all called before' : `${formatNumber('en', hosts)} never called before`,
                resources: 'Resources',
                resourcesUnit: 'call out',
                resourcesOf: (reporting: number) => `of ${formatNumber('en', reporting)} that report`,
            },
            view: 'Show',
            views: {
                all: (hosts: number) => `All hosts ${formatNumber('en', hosts)}`,
                fresh: (hosts: number) => `New hosts ${formatNumber('en', hosts)}`,
            },
            find: 'Host or resource',
            none: 'No resource sent a request in this window.',
            noneNew: 'No new host in this window.',
            columns: {
                host: 'Host',
                method: 'Method',
                resource: 'Resource',
                rate: 'A minute',
                sent: 'Sent, each',
                first: 'First called',
            },
            noBody: 'no body',
            isNew: (when: string) => `${when} · new`,
            fresh: {
                title: (hosts: number) =>
                    hosts === 1 ? 'One host is new' : `${formatNumber('en', hosts)} hosts are new`,
                about: (resource: string, host: string, when: string) =>
                    `${resource} called ${host} for the first time ${when}. A resource that starts calling a host it never called is how a backdoor shows.`,
                know: 'I know this host',
                knowNamed: (host: string) => `I know ${host}`,
                changes: 'See its file changes',
                failed: 'The host could not be marked as known.',
            },
            kept: 'What is kept',
            keptAbout:
                'The list of hosts each resource has called, with the day of its first call, so that a new one stands out. No path, no query, no body, no answer.',
            learning: (until: string) =>
                `Observer is learning the hosts your resources call until ${until}: every host seen before then is taken as known.`,
        },
        threads: {
            title: 'Threads',
            lead: "How long each resource's Lua threads run before they wait, and the moments FXServer's threads came late to their tick. While a Lua thread runs, the whole server waits for it.",
            totals: {
                lua: 'Lua time',
                luaUnit: 'ms a second',
                luaAbout: 'own time, every resource together',
                longest: 'Longest run',
                longestUnit: 'ms',
                longestAbout: (resource: string, at: string) => `${resource}, at ${at}`,
                longestNone: 'no run measured yet',
                runs: 'Runs',
                runsAbout: (past: string, floor: number) =>
                    `${past} past ${formatNumber('en', floor)} ms a minute`,
                hitches: 'Main thread hitches',
                hitchesIn: (span: string) => `in ${span}`,
                hitchesLongest: (ms: string) => `the longest ${ms} ms`,
                hitchesNone: 'its tick kept time',
            },
            chart: (span: string) => `Lua time a second, last ${span}`,
            chartOwn: 'Own time',
            chartHitch: 'Main thread hitch',
            chartTop: (ms: string) => `${ms} ms`,
            chartLabel: (ms: string, hitches: number) =>
                `Lua time a second, ${ms} ms in the latest slice; ${count(hitches, { one: 'main thread hitch', other: 'main thread hitches' })} in the window`,
            chartEmpty: 'The first five seconds are not over yet.',
            hitches: 'Hitches',
            hitchesLead:
                'FXServer reports each of its threads that came more than 150 ms late to its tick. Each hitch is set beside the runs Observer measured at that moment, to the second or so: a run that went on then is not proof that it caused it.',
            hitchTotal: (thread: string, hitches: number, floor: boolean) =>
                `${thread} ${floor ? 'at least ' : ''}${formatNumber('en', hitches)}`,
            hitchesNone: (span: string) => `No thread of FXServer came late to its tick in the last ${span}.`,
            hitchesMore: (hitches: number) =>
                `Show ${count(hitches, { one: 'older hitch', other: 'older hitches' })}`,
            hitchesListed: (shown: number) =>
                `The ${formatNumber('en', shown)} latest are listed, the main thread's first.`,
            verdicts: {
                explained: 'One run accounts for it',
                concurrent: 'Several runs, none alone',
                hostStall: 'The whole process froze',
                unexplained: 'No Lua run measured',
                notLua: 'Runs no Lua',
            } satisfies Record<HitchVerdict, string>,
            why: {
                explained: 'Running then, without waiting:',
                concurrent: 'Running then, none of them as long as the hitch:',
                hostStall: (resources: number) =>
                    `${count(resources, { one: 'resource', other: 'resources' })} ran long at the same moment. The server process itself was held up, by the host's CPU, an antivirus or swap, rather than by one script:`,
                unexplained:
                    'No Lua run was measured then: a resource in JavaScript or C#, a thread that never waits, or the engine itself.',
                notLua: (thread: string) =>
                    `${thread} runs no Lua: it sends and receives for the clients and keeps the game state. What went to clients that minute is in`,
                events: 'Events',
            },
            ranAt: 'at',
            sites: {
                '?call': 'An event handler or an export call, up to its first wait',
                '?thread': "A thread's last run, up to its end",
                '?': 'A protected file: its lines are not known',
                '': "A place the thread's stack did not show",
            } as Record<string, string>,
            lines: (first: string, last: string) => `lines ${first}–${last}`,
            view: 'Show',
            views: { resources: 'Resources', places: 'Where they waited' },
            find: 'Resource or file',
            none: 'No resource ran a Lua thread in this window.',
            nonePlaces: (floor: number) =>
                `No thread ran past ${formatNumber('en', floor)} ms in this window.`,
            columns: {
                resource: 'Resource',
                own: 'Own time',
                longest: 'Longest run',
                runs: 'Runs',
                past: (floor: number) => `Past ${formatNumber('en', floor)} ms`,
            },
            ownTip: 'What the threads ran themselves: the handlers and exports of other resources they called are left out, and counted where they ran.',
            pastTip: (floor: number) =>
                `Runs longer than ${formatNumber('en', floor)} ms. Only those say where the thread waited; shorter ones are in the totals.`,
            paused: 'Timing paused',
            pausedTip:
                'This resource waited more than 150,000 times in a second. Observer stops timing it for ten seconds, so that timing costs it nothing more, then starts again.',
            doubt: 'Times in doubt',
            doubtTip:
                'A report of this resource held more time than its second could. Its runs are listed, but none is set beside a hitch.',
            perSecond: (value: string) => `${value}/s`,
            msPerSecond: (ms: string) => `${ms} ms/s`,
            aMinute: (value: string) => `${value} a minute`,
            ms: (ms: string) => `${ms} ms`,
            pastAndAll: (past: number, floor: number, all: string) =>
                `${formatNumber('en', past)} past ${formatNumber('en', floor)} ms · ${all} ms in all`,
            hitchThen: (ms: string) => `Hitch of ${ms} ms then`,
            inHitch: (ms: string) => `In a hitch of ${ms} ms`,
            longestAt: (at: string) => `longest · ${at}`,
            floor: (floor: number) =>
                `Runs under ${formatNumber('en', floor)} ms count in the totals only. Threads in JavaScript or C# are not timed yet.`,
            notTimed: 'Threads in JavaScript or C# are not timed yet.',
        },
        profiler: {
            title: 'Profiler',
            lead: "A capture of FXServer's own profiler: what each tick of the server spent, resource by resource, over a few seconds. It needs no restart and times resources in every language.",
            off: {
                about: "FXServer's own profiler, run from here. Turned on, Debug makes it available at once, on the server that runs: it needs no restart.",
                turnOn: 'Turn on',
                points: [
                    {
                        title: 'Nothing added to the build',
                        text: 'The profiler is a command of FXServer. Observer gives each start of FXServer a token of its own to read what it recorded, whether Debug is on or off.',
                    },
                    {
                        title: 'One capture at a time',
                        text: 'Asked by whoever may type console commands, and kept in the audit log. The last five captures stay in memory until Observer stops.',
                    },
                    {
                        title: 'The other Debug pages, from the next start',
                        text: "Turned on, Debug also has the resources count their events, state bags, HTTP requests and threads from the next start of FXServer: Observer then adds two lines to the build's scheduler.lua. Their pages say what that changes.",
                    },
                ],
            },
            capture: {
                title: 'New capture',
                about: 'FXServer records each tick for as long as you choose, then Observer reads what it recorded. The server keeps running; each resource does a little more while it records.',
                length: 'Length',
                lengths: { '100': '5 s', '200': '10 s', '400': '20 s', '600': '30 s' },
                ticks: (ticks: number) => count(ticks, { one: 'tick', other: 'ticks' }),
                start: 'Start capture',
                typed: (ticks: number) => [
                    'Observer types ',
                    `profiler record ${formatNumber('en', ticks)}`,
                    ', then ',
                    'profiler view',
                    ', into the console as you.',
                ],
                recording: (ticks: number) => `Recording ${count(ticks, { one: 'tick', other: 'ticks' })}`,
                reading: 'Reading the trace',
                startedBy: (at: string, by: string) => `started at ${at} by ${by}`,
                steps: { recording: 'Recording', reading: 'Reading the trace' },
                noRight: 'Starting a capture takes Send console commands.',
                stopped: 'FXServer is not running: a capture needs it running.',
                failed: (at: string, by: string) => `The capture ${by} started at ${at} gave nothing.`,
                failures: {
                    serverRestarted: 'FXServer stopped or started again during the capture.',
                    noTrace: 'FXServer served no new trace in time.',
                    unreachable:
                        "FXServer's HTTP endpoint could not be reached, or refused Observer's token.",
                    unreadable: 'What FXServer served is not a trace of its profiler, or holds no tick.',
                    tooLarge: 'The trace was larger than Observer reads.',
                } satisfies Record<ProfilerFailure, string>,
            },
            captures: 'Captures',
            capturesAbout: 'The last five, kept until Observer stops.',
            none: 'No capture yet. Start one above while the server shows what you want to look at.',
            columns: {
                when: 'Taken',
                ticks: 'Ticks',
                median: 'Median tick',
                longest: 'Longest tick',
                slow: 'Past 150 ms',
                busiest: 'Busiest',
            },
            by: (name: string) => `by ${name}`,
            show: (at: string) => `Show the capture of ${at}`,
            heading: (at: string) => `Capture of ${at}`,
            asked: (by: string, asked: number, ticks: number) =>
                asked === ticks
                    ? `by ${by} · ${count(asked, { one: 'tick', other: 'ticks' })}`
                    : `by ${by} · ${formatNumber('en', ticks)} of ${count(asked, { one: 'tick', other: 'ticks' })} asked: the recording was stopped`,
            phoneTicks: (by: string, ticks: number) =>
                `${by} · ${count(ticks, { one: 'tick', other: 'ticks' })}`,
            phoneMedian: (ms: string) => `median ${ms} ms`,
            phoneLongest: (ms: string) => `longest ${ms} ms`,
            phoneSlow: (ticks: number) => `${formatNumber('en', ticks)} past 150 ms`,
            tiles: {
                ticks: 'Ticks',
                ticksUnit: 'ticks',
                ticksAbout: (seconds: string) => `over ${seconds} s`,
                median: 'Median tick',
                medianAbout: 'half the ticks were shorter',
                longest: 'Longest tick',
                longestAbout: (tick: number, seconds: string) =>
                    `tick ${formatNumber('en', tick)}, at ${seconds} s`,
                slow: 'Past 150 ms',
                slowAbout: "FXServer's hitch threshold",
            },
            chart: 'Each tick, in order',
            budget: '50 ms: one tick',
            hitch: '150 ms: a hitch',
            chartLabel: (ticks: number, longest: string) =>
                `${count(ticks, { one: 'tick', other: 'ticks' })}, the longest ${longest} ms`,
            first: 'tick 0',
            last: (tick: number, seconds: string) => `tick ${formatNumber('en', tick)} · ${seconds} s`,
            slowest: 'Slowest ticks',
            slowestAbout: 'The resources that ran longest in each, by own time.',
            tick: (tick: number, seconds: string) => `tick ${formatNumber('en', tick)} · ${seconds} s`,
            view: 'Show',
            views: { resources: 'Resources', events: 'Events', threads: 'Threads' },
            resourceColumns: {
                resource: 'Resource',
                own: 'Own time',
                ticks: 'Its ticks',
                events: 'Its events',
                longest: 'Longest at once',
                longestShort: 'Longest',
            },
            ownTip: 'What the resource ran itself: an event it triggered that another resource handles is counted where it ran.',
            times: (times: string) => `${times} times`,
            runs: (runs: string) => `${runs} runs`,
            inAll: 'in all',
            longest: 'longest',
            noneOf: {
                resources: 'No resource ran in this capture.',
                events: 'No resource handled an event in this capture.',
                threads: 'No Lua thread ran in this capture.',
            },
            ms: (ms: string) => `${ms} ms`,
            footnote: 'Threads are timed in Lua only. A capture of FiveM Enhanced has not been tried.',
        },
    },
    cfg: {
        title: 'server.cfg',
        meta: (lines: number, started: number) =>
            `${count(lines, { one: 'line', other: 'lines' })} · ${count(started, { one: 'starts', other: 'start' })} a resource`,
        modified: (when: string) => `last changed ${when}`,
        viewLabel: 'How to edit',
        views: { guided: 'Guided', file: 'File' },
        intro: 'Each field is a line of your file, and says which. A save rewrites only what you changed, keeps your comments and their order, and keeps the file as it was. Anything not shown here is edited under File.',
        secrets: (secrets: number) =>
            `${count(secrets, { one: 'secret of the file is', other: 'secrets of the file are' })} never shown: each stands in the text as <<secret-1>>, and stays as it is unless you type over it.`,
        reading: 'Reading the text again…',
        done: {
            saved: 'Saved. FXServer reads its cfg when it starts: the change applies at its next start.',
            restored: 'The version is back in place. It applies at the next start of FXServer.',
        },
        conflict:
            'The file changed on disk since it was read here, so nothing was saved. Copy what you need from the File view, then read the file again.',
        readAgain: 'Read the file again',
        failed: (reason: string) => `Nothing was saved. ${reason}`,
        openSetup: 'Open the server setup',
        refused: {
            notConfigured:
                'FXServer has no launch settings yet: the server setup points Observer at your server folder and its cfg.',
            missing: 'The cfg of the launch settings is not in the server folder.',
            notAFile:
                'The cfg of the launch settings is a link or a folder: Observer writes a plain file only.',
            unreadable: 'Observer cannot read the cfg of the launch settings.',
            readOnly:
                'The cfg is marked read-only on the host, so a save could not write it. Clear that mark, then read it again.',
            tooLarge: 'The cfg is over 512 KiB, more than this page edits: change it on the host.',
            notUtf8:
                'The cfg is not UTF-8 text, so a save from here would change its accented letters. Save it as UTF-8 on the host, then read it again.',
            holdsMarks:
                'The cfg holds text written like the marks that stand for its secrets here (<<secret-1>>), so this page could not tell them apart. Change that line on the host.',
        } satisfies Record<CfgRefusal, string>,
        guided: {
            list: 'What players see in the server list',
            access: 'Slots, address and keys',
            fields: {
                sv_hostname: 'Server name',
                sv_projectName: 'Project name',
                sv_projectDesc: 'Description',
                tags: 'Tags',
                locale: 'Language',
                sv_maxclients: 'Slots',
                sv_enforceGameBuild: 'Game build',
                sv_licenseKey: 'Licence key',
                steam_webApiKey: 'Steam Web API key',
            },
            at: (written: string, line: string) => `${written} · line ${line}`,
            lastOf: (written: string, line: string, times: number) =>
                `${written} · line ${line}, the last of ${formatNumber('en', times)}, which FXServer keeps`,
            absent: (line: string) => `not in the file: a save adds a ${line} line`,
            unwritable:
                'A cfg cannot hold a double quote or a line break in a value. Edit this line under File.',
            secretKept: 'Set in the file, and never shown.',
            replace: 'Replace',
            keepSecret: 'Keep the one in the file',
            endpoint: 'Game address',
            endpointAt: (tcp: string, udp: string) =>
                `endpoint_add_tcp, endpoint_add_udp · lines ${tcp} and ${udp}`,
            endpointLine: (protocol: string, address: string, line: string) =>
                `${protocol} ${address} · line ${line}`,
            noEndpoint: 'The file opens no address.',
            endpointsInFile:
                'One field edits the address when the file opens the same one on TCP and UDP, once each. Any other set is edited under File.',
            resources: 'Resources it starts, in order',
            resourcesHint: 'Off comments the line out.',
            missing: 'Not in the server folder',
            starts: (name: string) => `Start ${name}`,
            shared: 'This line holds more than one command: edit it under File.',
            added: 'Added',
            remove: (name: string) => `Do not add ${name}`,
            noResource: 'The file starts no resource.',
            missingCount: (missing: number) =>
                missing === 1
                    ? 'One line starts something the server folder does not hold: FXServer skips it at each start.'
                    : `${formatNumber('en', missing)} lines start something the server folder does not hold: FXServer skips them at each start.`,
            truncated: 'The file has more lines than are listed here.',
            add: 'Start another resource',
            addHint: 'chat, or [maps]',
            addAction: 'Add',
            notAName: 'A resource is named without a space, a quote, a semicolon or a comment sign.',
            alreadyStarted: (name: string) => `${name} is started already.`,
        },
        file: {
            label: 'The file',
            text: (file: string) => `Text of ${file}`,
            caret: (line: string, column: string) => `line ${line}, column ${column}`,
            find: 'Find',
            notFound: 'Not found',
        },
        checks: {
            title: 'Checks',
            hint: 'Read again as you type.',
            checking: 'Reading…',
            commentOut: 'Comment the line out',
            summary: (findings: number) =>
                `${count(findings, { one: 'check', other: 'checks' })} to look at in the File view`,
        },
        bar: {
            unchanged: 'No change yet',
            changed: (lines: number) => `${count(lines, { one: 'line', other: 'lines' })} changed`,
            pending: 'Changes not saved',
            applies:
                'A save applies at the next start of FXServer, asks for your password, and keeps the file as it was.',
            changes: 'See the changes',
            discard: 'Discard',
            versions: (kept: number) =>
                kept === 0 ? 'Earlier versions' : `Earlier versions · ${formatNumber('en', kept)}`,
            save: 'Save',
        },
        changes: {
            title: 'What a save changes',
            none: 'Nothing: the file already holds this text.',
            lineEnds: 'Only the line ends differ.',
            summary: (added: number, removed: number) =>
                `${count(added, { one: 'line', other: 'lines' })} added, ${formatNumber('en', removed)} removed. Secrets show as [REDACTED].`,
            more: 'More changes follow, which are not shown here.',
            lines: 'Lines changed',
        },
        versions: {
            title: 'Earlier versions',
            intro: 'The file as it was before each save from this page, the latest 20. Putting one back keeps the file as it is now as a version too.',
            none: 'None yet: the first save keeps the file as it is now.',
            row: (by: string, lines: number, size: string) =>
                `replaced by ${by} · ${count(lines, { one: 'line', other: 'lines' })} · ${size}`,
            compare: 'Compare with the file',
            hide: 'Hide',
            putBack: 'Put back',
            dirty: 'Save or discard your changes before putting a version back.',
            failed: (reason: string) => `The version was not put back. ${reason}`,
            lines: 'Lines putting it back changes',
        },
    },
    overview: {
        title: 'Overview',
        verdict: {
            fine: 'everything is fine',
            look: (things: number) => `${count(things, { one: 'thing needs', other: 'things need' })} a look`,
            unknown: 'state not known yet',
            stopped: 'the server is stopped',
            starting: 'the server is starting',
            stopping: 'the server is stopping',
        },
        tiles: {
            players: 'Players',
            of: (max: string) => `/ ${max}`,
            peak: (players: string, time: string) => `Peak ${players} at ${time}, last 24 h`,
            noPeak: 'Nobody in the last 24 h',
            tick: 'Server tick',
            overBudget: (share: string, budget: string) => `${share} of ticks over ${budget}`,
            cpu: 'CPU',
            ofCores: (cores: number) => `of ${count(cores, { one: 'core', other: 'cores' })}`,
            ofOneCore: 'of one core',
            memory: 'Memory',
            growing: (rate: string) => `${rate} per hour since the start`,
            possibleLeak: (rate: string) => `Possible leak, ${rate} per hour`,
            unknown: 'n/a',
        },
        comingUp: {
            title: 'Coming up',
            recovery: 'Restart after the failure',
            restart: 'Scheduled restart',
            afterBackup: (restart: string) => `${restart}, backed up first`,
            backup: 'Database backup',
            oneOff: 'Restart planned by hand',
            delayed: (time: string) => `Scheduled restart, moved from ${time}`,
            nextStart: (build: string) => `Build ${build} at the next start`,
            pending: (build: string) => `Build ${build} at the next scheduled restart`,
            probation: (build: string) => `Probation of build ${build} ends`,
            nothing: 'Nothing planned.',
        },
        recent: {
            title: 'Recent',
            started: (build: string | null) => (build === null ? 'Started' : `Started on build ${build}`),
            resources: (started: number) => count(started, { one: 'resource', other: 'resources' }),
            start: 'Started',
            restart: 'Restarted',
            crash: 'Crashed',
            backup: (size: string | null) =>
                size === null ? 'Database backup' : `Database backup · ${size}`,
            copies: (stored: number, total: number) =>
                `${formatNumber('en', stored)} of ${count(total, { one: 'copy', other: 'copies' })}`,
            backOnline: (after: string) => `back after ${after}`,
            nothing: 'Nothing in the last 24 hours.',
        },
        measures: 'Every measure of FXServer, the host and Observer',
        start: {
            title: (started: number) => `${count(started, { one: 'resource', other: 'resources' })} started`,
            ofPlanned: (planned: number) => `of the ${formatNumber('en', planned)} the cfg starts`,
            ofFound: (found: number) =>
                `of the ${formatNumber('en', found)} FXServer found; the cfg decides how many it starts`,
            progress: 'Resources started',
            progressText: (started: number, of: number) =>
                `${formatNumber('en', started)} of ${formatNumber('en', of)}`,
            now: 'Starting now',
            nowAt: (file: string, line: number, lasted: string) =>
                `${file} line ${formatNumber('en', line)}, for ${lasted}`,
            nowOf: (done: number, of: number) =>
                `${formatNumber('en', done)} of its ${formatNumber('en', of)} are up`,
            nowScripts: (resource: string) => `FXServer is loading the server scripts of ${resource}.`,
            quiet: 'FXServer prints nothing while it starts a resource: one with thousands of streamed files can take minutes.',
            unread: 'Observer could not read every command of the cfg, so it cannot tell which one FXServer is at.',
            over: 'Every command of the cfg that starts a resource has run. FXServer is finishing its start.',
            last: 'Last one started',
            lastAgo: (ago: string, warnings: number) =>
                warnings === 0
                    ? `${ago} ago`
                    : `${ago} ago, with ${count(warnings, { one: 'warning', other: 'warnings' })}`,
            none: 'None yet.',
            failed: (failed: number) =>
                `${count(failed, { one: 'resource', other: 'resources' })} did not start.`,
            openConsole: 'The console says why',
            silent: (silence: string, left: string) =>
                `No resource started for ${silence}. In ${left}, Observer takes this start for stuck and restarts it.`,
            overdue: (silence: string) =>
                `No resource started for ${silence}. Observer takes this start for stuck.`,
            silence: 'Silence before the start is taken for stuck',
            extend: (minutes: number) => `Give this start ${formatNumber('en', minutes)} min more`,
            extendFailed: (reason: string) => `This start was not given more time. ${reason}`,
            hangDetection: 'Hang detection',
            slowest: 'Slowest so far',
            slowestHint: 'from the resource started before each one to its own start',
            seconds: (seconds: string) => `${seconds} s`,
        },
        stateTitle: 'FXServer',
        notConfigured: 'FXServer has no launch settings yet.',
        notConfiguredOwner: 'The server setup points Observer at your server folder and its cfg.',
        notConfiguredOther: 'The owner saves them in the server setup.',
        invalid: 'This host refuses the stored launch settings.',
        invalidOwner: 'Fix them in Settings, under Launch, before the next start.',
        invalidOther: 'The owner fixes them in Settings, under Launch.',
        noBuild: 'No build is selected yet.',
        noBuildHint: 'Install or import one on the FXServer builds page.',
        openServer: 'Open the launch settings',
        openSetup: 'Set up the server',
        openArtifacts: 'Open the FXServer builds page',
        buildProbation: (build: string, until: string) => `Build ${build}, on probation until ${until}`,
        buildProbationWaiting: (build: string) => `Build ${build}, on probation`,
        buildBack: (build: string, from: string) => `Build ${build}, back from ${from}`,
        buildNextStart: (build: string, next: string) => `Build ${build}, ${next} at the next start`,
        buildPending: (build: string, pending: string) =>
            `Build ${build}, ${pending} at the next scheduled restart`,
        buildPassed: (build: string, at: string) => `Build ${build}, probation passed ${at}`,
        utcClock: (clock: string) => `${clock} UTC`,
    },
    artifacts: {
        title: 'FXServer builds',
        gloss: 'What Observer installs and runs.',
        zone: (times: string) => `${times} · dates in UTC`,
        utcTimes: 'Times in UTC',
        loading: 'Reading the builds',
        unknown: 'The builds are not known while the live link is down.',
        outOfDate: 'The live link is down: what follows may be out of date.',
        notices: {
            rolledBack: (to: string, from: string, reason: NoticeReason) =>
                `FXServer went back to build ${to}: ${from} ${reason === 'hung' ? 'stopped answering' : 'crashed'} during its probation.`,
            probationFailed: (build: string, why: NoticeReason, other: string) =>
                why === 'replaced'
                    ? `Build ${build} failed its probation. Build ${other}, chosen since, starts in its place.`
                    : `Build ${build} failed its probation and FXServer kept it: ${
                          {
                              disabled: 'automatic return is off.',
                              noHealthyBuild: 'no healthy build to go back to.',
                              broken: 'the last healthy build is broken.',
                              kvp: 'going back would cross build 6449.',
                              crashed: 'it crashed.',
                              hung: 'it stopped answering.',
                              notInstalled: 'the last healthy build is gone.',
                          }[why]
                      }`,
            pendingDropped: (build: string, reason: NoticeReason) =>
                `Build ${build} was not applied at the scheduled restart: ${reason === 'notInstalled' ? 'it was deleted.' : 'it is broken.'}`,
            legacy: 'FXServer ran from a folder of yours until this version. Observer now runs builds from its data folder: import it to keep using it.',
            importLegacy: 'Import…',
            stale: (reason: string, since: string) =>
                `The catalog is not complete: ${reason}. It shows what that source listed at ${since}.`,
            missing: (reason: string) => `The catalog is not complete: ${reason}.`,
            failure: {
                unreachable: (source: string) => `${source} could not be reached`,
                status: (source: string, code: string) => `${source} answered HTTP ${code}`,
                unreadable: (source: string) =>
                    `Cfx.re changed the shape of ${source}, and this version of Observer cannot read it`,
            },
            commitMismatch: (build: string) =>
                `The docs page and the changelogs name different commits for build ${build}.`,
            txApi: "Cfx.re's versions document",
            docsPage: 'the docs page',
            changelog: 'the changelogs',
            branch: (name: string) => `branch ${name}`,
            answered: (sources: string[]) =>
                `The builds listed come from ${new Intl.ListFormat('en', { type: 'conjunction' }).format(sources)}.`,
            noneAnswered: 'No source of builds answered.',
            longPath: (length: string) =>
                `The data folder is ${length} characters long: FXServer fails on paths past 260.`,
            lowDisk: (free: string) => `Only ${free} are free on the disk of the data folder.`,
            hide: 'Hide',
            hideLabel: 'Hide this notice',
        },
        build: {
            title: 'FXServer build',
            running: 'Running',
            stopped: 'Stopped',
            nextStart: 'Next start',
            none: 'No build is selected yet.',
            pending: 'Pending',
            atRestart: (when: string) => `at the next scheduled restart (${when})`,
            atRestartUnknown: 'at the next scheduled restart',
            lastHealthy: 'Last healthy',
            since: (when: string) => `since ${when}`,
            probation: 'Probation',
            passesAt: (when: string) => `passes at ${when}`,
            waiting: 'waiting for FXServer to be ready',
            restartNeeded: (running: string, next: string) =>
                `Restart needed: FXServer runs ${running}, ${next} starts next.`,
            cancelPending: 'Cancel',
            pendingCancelled: 'The pending build is cancelled.',
        },
        job: {
            title: 'Job',
            install: (build: string) => `Install of build ${build}`,
            import: (build: string) => `Import of build ${build}`,
            fromArchive: (build: string) => `Install of build ${build} from the archive`,
            steps: {
                preCheck: 'Checking',
                download: 'Downloading',
                verify: 'Verifying',
                extract: 'Extracting',
                copy: 'Copying',
                validate: 'Validating',
                commit: 'Installing',
            } satisfies Record<JobStep, string>,
            during: {
                preCheck: 'checking',
                download: 'downloading',
                verify: 'verifying',
                extract: 'extracting',
                copy: 'copying',
                validate: 'validating',
                commit: 'installing',
            } satisfies Record<JobStep, string>,
            progress: 'Progress',
            files: (done: number, total: number | null) =>
                total === null
                    ? count(done, { one: 'file', other: 'files' })
                    : `${formatNumber('en', done)} of ${count(total, { one: 'file', other: 'files' })}`,
            cancel: 'Cancel',
            cancelling: 'Cancelling',
            committing: 'The build is being installed: it can no longer be cancelled.',
            installed: 'Installed.',
            use: 'Use this build…',
            failed: (step: string, reason: string) => `Failed while ${step}: ${reason}`,
            retry: 'Try again',
            cancelled: 'Cancelled. The partial files were removed.',
            longPath: 'The data folder is long: FXServer may fail on the deepest paths of this build.',
            freeSpaceUnknown: 'The free space of the disk could not be read.',
            failures: {
                unreachable: 'Cfx.re could not be reached.',
                httpStatus: 'Cfx.re answered with an error.',
                archiveTooLarge: 'the archive is larger than Observer accepts.',
                badLength: 'the archive did not have the length Cfx.re announced.',
                truncated: 'the download was cut short.',
                archiveChanged:
                    'the archive differs from the one first installed for this build, so it is not trusted.',
                checksumMismatch: 'the archive is not the one whose checksum Cfx.re publishes.',
                diskSpace: 'the disk is too full.',
                unsafeEntry: 'the archive holds an entry Observer refuses.',
                damaged: 'the archive is damaged.',
                layout: 'the build is incomplete.',
                signature: "the server's executable is not signed by Rockstar Games.",
                unmeasured:
                    'Observer does not install cfx-server builds on Linux yet: what their archive holds was never checked.',
                alreadyInstalled: 'the build is installed already.',
                cancelled: 'it was cancelled.',
                interrupted: 'Observer stopped.',
                io: "a file could not be read or written. Observer's log says which.",
                notAFolder: 'the folder does not exist, or is not a folder.',
                link: 'the folder is, or holds, a link Observer does not copy.',
                insideArtifacts: "the folder is inside Observer's artifacts folder.",
                tooManyFiles: 'the folder holds more than 20,000 entries.',
                tooLarge: 'the folder is larger than 2 GB.',
                notAnArchive:
                    "the file is not a build's archive: a .zip or a .7z on Windows, a .tar.xz on Linux.",
                alreadyKept: 'the build archive keeps this build already.',
                keptChanged:
                    'the archive in the build archive changed since it was kept, so it is not trusted.',
            } satisfies Record<InstallFailure['code'], string>,
            httpStatus: (status: number) => `Cfx.re answered HTTP ${status}.`,
            layout: {
                missing: (path: string) => `${path} is missing.`,
                notPlain: (path: string) => `${path} is a link, or not the kind of entry it should be.`,
                notExecutable: (path: string) => `${path} is not executable.`,
            },
            unsafeEntry: (entry: string) => `the archive holds an entry that ${entry}`,
            refusals: {
                empty: 'has an empty name.',
                tooLong: 'has a name too long.',
                control: 'has a control character in its name.',
                backslash: 'has a backslash in its name.',
                colon: 'has a colon in its name.',
                trailingDot: 'ends with a dot or a space, which Windows drops.',
                device: 'names a Windows device.',
                absolute: 'is an absolute path.',
                parent: 'climbs out of its folder with ...',
                duplicate: 'appears twice.',
                insideFile: 'lies inside a path another entry writes as a file.',
                insideLink: 'lies inside a symbolic link.',
                zipLink: 'is a symbolic link, which a Windows build never holds.',
                encrypted: 'is encrypted.',
                method: 'is compressed in a way Observer does not read.',
                entryType: 'is a device, a pipe or a socket.',
                linkOutsideAlpine: 'links to an absolute path outside alpine.',
                linkEscapes: 'links outside the build.',
                linkLoop: 'is part of a loop of symbolic links.',
                tooManyEntries: 'is past the 20,000 entries a build may have.',
                tooLarge: 'takes the build past 2 GB unpacked.',
            },
            diskSpace: (needed: string, available: string) =>
                `the disk has ${available} free, ${needed} are needed.`,
        },
        installed: {
            title: 'Installed builds',
            empty: 'No build is installed yet. Install one below, or import a folder of yours.',
            build: 'Build',
            state: 'State',
            installedAt: 'Installed',
            by: 'By',
            size: 'Size',
            actions: 'Actions',
            imported: 'Imported',
            commandLine: 'command line',
            copyCommit: (commit: string) => `Copy commit ${commit}`,
            copyBlocked: (commit: string) => `Copying is blocked here. The commit is ${commit}.`,
            chips: {
                running: 'Running',
                nextStart: 'Next start',
                pending: 'Pending',
                lastHealthy: 'Last healthy',
                probation: 'On probation',
                recommended: 'Recommended',
                latest: 'Latest',
                broken: 'Broken',
                endOfSupport: (day: string) => `End of support ${day}`,
                endOfLife: 'End of life',
            },
            use: 'Use…',
            delete: 'Delete…',
            protectedBy: {
                selected: 'It is the build FXServer starts next.',
                pending: 'It waits for the next scheduled restart.',
                running: 'It is the build FXServer runs.',
                lastHealthy: 'It is the last healthy build, which a failed switch goes back to.',
                probation: 'It is on probation.',
                otherServer: 'Another server of this Observer uses it, waits for it or falls back to it.',
            } satisfies Record<Protection, string>,
            current: 'It is the build FXServer starts next already.',
            brokenReason: 'It is broken: delete it, then install it again.',
            archiveChanged:
                'It came from an archive other than the one first installed for it, so it is not trusted.',
            keep: (builds: number) =>
                `Keep ${count(builds, { one: 'build', other: 'builds' })} besides the ones in use`,
            cleanup: 'Clean up…',
            importBuild: 'Import a build…',
            notPermitted: 'Your account cannot change builds.',
            ownerOnly: 'Only the owner imports a folder of the host.',
            deleted: (build: string) => `Build ${build} is deleted.`,
        },
        available: {
            title: 'Available builds',
            filters: 'Filters',
            recommended: 'Recommended',
            latest: 'Latest',
            supportedOnly: 'Supported only',
            showEndOfLife: 'Show end of life',
            nothingToFilter:
                'Cfx.re lists one cfx-server build per platform, the latest, and publishes no support status for it yet: there is nothing to filter.',
            notListed: 'Not listed any more',
            search: 'Search by number or commit',
            build: 'Build',
            channel: 'Channel',
            published: 'Published',
            support: 'Support',
            size: 'Size',
            action: 'Action',
            install: 'Install…',
            isInstalled: 'Installed',
            noArchive: (platform: string) => `No archive for ${platform}`,
            packed: 'Cfx.re offers it as a 7z only',
            kept: 'Kept here',
            noCommit: 'Its commit is unknown',
            unknownDate: 'unknown',
            never: 'never',
            refresh: 'Refresh',
            loading: 'Reading the catalog',
            failed: 'The catalog could not be read.',
            none: 'No build matches these filters.',
            listed: (time: string) => `Listed at ${time}`,
            supports: {
                supported: 'Supported',
                endOfSupport: 'End of support',
                endOfLife: 'End of life',
                unknown: 'Unknown',
            } satisfies Record<SupportLevel, string>,
            supportEnds: (day: string) => `support ends ${day}`,
            lifeEnds: (day: string) => `life ends ${day}`,
            platforms: { windows: 'Windows', linux: 'Linux' } satisfies Record<BuildPlatform, string>,
            started: (build: string) => `The install of build ${build} started.`,
        },
        settings: {
            readOnly: 'Your account cannot change these settings.',
            branchName: 'Branch name',
            addBranch: 'Add a branch',
            removeBranch: (name: string) => `Remove ${name}`,
            noBranch: 'No test branch.',
            problems: {
                outOfRange: 'Keep 1 to 20 builds.',
                tooMany: '10 branches at most.',
                invalid: 'Use up to 4 parts joined by /, each of lower-case letters, digits, - and _.',
                master: 'master is always listed.',
                duplicate: 'This branch is listed already.',
            } satisfies Record<ArtifactSettingsProblem, string>,
            saved: 'Settings saved.',
            discarded: 'Changes discarded.',
            changedElsewhere:
                'These settings were changed in another session. Discard your changes to see theirs, then make yours again.',
        },
        install: {
            title: (build: string) => `Install build ${build}?`,
            channel: 'Channel',
            published: 'Published',
            support: 'Support',
            size: 'Download',
            free: 'Free on the disk',
            endOfLife:
                'Install it anyway: players cannot join a server running a build past its end of life.',
            confirm: 'Install',
        },
        use: {
            title: (build: string) => `Use build ${build}?`,
            when: 'When',
            now: 'Restart now',
            nowPlayers: (players: number) =>
                players === 0
                    ? 'Nobody is connected.'
                    : `${count(players, { one: 'player is', other: 'players are' })} connected. They will be disconnected.`,
            nextStart: 'At the next start',
            nextStartRunning: (running: string) =>
                `FXServer keeps running ${running} until it starts again, a restart after a crash included.`,
            nextStartStopped: 'FXServer starts this build the next time it starts.',
            scheduled: 'At the next scheduled restart',
            noRestart: 'No scheduled restart is ahead.',
            notRunning: 'FXServer is not running.',
            stopping: 'FXServer is stopping.',
            notPermitted: 'Your account cannot restart FXServer.',
            replaces: (build: string) => `Replaces the pending build ${build}.`,
            kvp: "FXServer may delete the server's KVP data going back this far. Type 6449 to confirm.",
            kvpLabel: 'Type 6449',
            endOfLife: 'Use it anyway: players cannot join a server running a build past its end of life.',
            confirm: 'Use build',
            kept: (build: string) => `FXServer runs build ${build} already: it starts next again.`,
            done: {
                now: (build: string) => `FXServer is restarting on build ${build}.`,
                nextStart: (build: string) => `Build ${build} runs from the next start of FXServer.`,
                scheduledRestart: (build: string) =>
                    `Build ${build} is applied at the next scheduled restart.`,
            } satisfies Record<ApplyMode, (build: string) => string>,
        },
        delete: {
            title: (build: string) => `Delete build ${build}?`,
            frees: (size: string) => `It frees ${size}.`,
            gone: 'Cfx.re no longer lists it: it cannot be installed again.',
            confirm: 'Delete',
        },
        cleanup: {
            title: 'Clean up',
            loading: 'Working out what goes',
            none: 'Nothing to remove: every build is in use or among the ones kept.',
            gone: 'cannot be installed again',
            freed: (size: string) => `${size} freed`,
            confirm: (builds: number) => `Delete ${count(builds, { one: 'build', other: 'builds' })}`,
            done: (builds: number, size: string) =>
                `${count(builds, { one: 'build', other: 'builds' })} deleted, ${size} freed.`,
            skipped: (builds: string) => `Kept because they are in use: ${builds}.`,
        },
        import: {
            title: 'Import a build',
            folder: 'Build folder',
            folderHint: 'The folder of FXServer.exe on Windows, or the one holding alpine on Linux.',
            build: 'Build number',
            buildHint: 'The build this folder holds, 4 to 7 digits: a folder does not say it reliably.',
            about: "Observer copies the folder into its data folder and never changes the original. Crash dumps and Observer's bridge are left out.",
            invalidBuild: 'Use 4 to 7 digits.',
            cfxServerFolderHint: 'The folder of cfx-server.exe, with its system_resources beside it.',
            cfxServerBuildHint:
                'The build this folder holds: cfx-server writes its number in none of its files. Its console says it, as current: b180, when Cfx.re lists a newer one.',
            cfxServerInvalidBuild: 'Use 1 to 7 digits.',
            confirm: 'Import',
            started: (build: string) => `The import of build ${build} started.`,
        },
        failed: (action: string, reason: string) => `${action} failed: ${reason}`,
        cancel: 'Cancel',
    },
    buildArchive: {
        title: 'Build archive',
        loading: 'Reading the build archive',
        intro: "Cfx.re only offers the builds under its support policy. Observer keeps each build's archive as Cfx.re served it, as soon as Cfx.re offers it, so that the build stays installable once Cfx.re stops offering it.",
        used: (bytes: string) => `${bytes} kept`,
        usedOf: (bytes: string, budget: string) => `${bytes} kept of ${budget}`,
        import: 'Import…',
        look: 'Look now',
        off: 'The archive downloads nothing: its mode is off in Settings, FXServer builds.',
        checkFailed:
            "Cfx.re's catalog could not be read at the last look: what it offers is as the look before found it.",
        overBudget: (builds: string) =>
            `${builds} builds the archive should keep do not fit its disk budget. Raise the budget in Settings, FXServer builds.`,
        jobs: {
            download: (build: string) => `Downloading build ${build} from Cfx.re`,
            import: (build: string) => `Importing build ${build}`,
            copy: (build: string) => `Copying build ${build}, installed here`,
        } satisfies Record<ArchiveJobKind, (build: string) => string>,
        queued: (builds: string) => `${builds} more to come`,
        lastFailed: (build: string, reason: string) => `Build ${build} was not kept: ${reason}`,
        empty: 'The archive keeps no build of this edition yet.',
        kept: 'Kept as',
        cfx: 'Cfx.re',
        kinds: {
            zip: 'server.zip',
            sevenZip: 'server.7z',
            tarXz: 'fx.tar.xz',
            folder: 'Folder copy',
        } satisfies Record<KeptKind, string>,
        sources: {
            cfx: 'from Cfx.re',
            import: 'imported',
            installed: 'from this host',
        } satisfies Record<KeptSource, string>,
        offered: 'Offered',
        noLongerOffered: 'No longer offered',
        supportEnds: (date: string) => `support ends ${date}`,
        pinned: 'Pinned',
        install: 'Install',
        pin: 'Pin',
        unpin: 'Unpin',
        pinBuild: (build: string) => `Pin build ${build}`,
        unpinBuild: (build: string) => `Unpin build ${build}`,
        remove: 'Remove',
        removeBuild: (build: string) => `Remove build ${build} from the archive`,
        importDialog: {
            title: 'Import into the build archive',
            about: 'An archive Cfx.re served, server.zip or server.7z on Windows, fx.tar.xz on Linux, or a build folder you already have. Observer checks it as an install would, its signature included, then keeps a copy: the original is only read.',
            path: 'Archive or folder',
            pathHint: 'A full path on this host.',
            confirm: 'Import',
            started: (build: string) => `The import of build ${build} into the archive started.`,
        },
        removeDialog: {
            title: (build: string) => `Remove build ${build} from the archive?`,
            frees: (bytes: string) => `This frees ${bytes}.`,
            lastCopy:
                'Cfx.re no longer offers this build: this copy is the last one, and nothing can download it again. Remove it anyway.',
            downloadedAgain: 'Cfx.re still offers it: the archive downloads it again if its mode wants it.',
            confirm: 'Remove',
            removed: (build: string) => `Build ${build} was removed from the archive.`,
        },
        ownerOnly: 'Only the owner changes the build archive.',
        changedElsewhere:
            'Someone changed these settings meanwhile. Save to replace their change, or discard yours to see it.',
        saved: 'The build archive settings are saved.',
        discarded: 'Your changes were discarded.',
        modes: {
            off: 'Off',
            current: 'Current and installed',
            every: 'Every build',
        } satisfies Record<KeepMode, string>,
        gib: 'GB',
        mibPerSecond: 'MB/s',
        defaultFolder: 'build-archive, in the data folder',
        folderInUse: (folder: string) => `Builds are kept in ${folder}.`,
        folderPending: (folder: string) =>
            `Builds are kept in ${folder} until Observer starts again, when it takes the new folder. Move the kept builds there to keep them.`,
        problems: {
            tooLong: 'This path is too long.',
            outOfRange: 'Out of range.',
            notAbsolute: 'Give a full path, from a drive letter or from /.',
            ownFolder:
                "This folder is Observer's own, its artifacts folder or a server's folder, or holds one of them.",
            invalid: 'This is not a path Observer can use.',
        } satisfies Record<ArchiveSettingsProblem, string>,
    },
    tiles: {
        unknown: 'n/a',
        players: {
            label: 'Players',
            ping: 'Ping',
            of: (slots: string) => `/ ${slots}`,
            pings: (average: string, p95: string) => `${average} · p95 ${p95}`,
            lastHour: 'Last hour',
            joinedLeft: (joined: string, left: string) => `${joined} joined · ${left} left`,
            trend: 'Players over the last hour',
        },
        tick: {
            label: 'svMain tick',
            unit: 'ms avg',
            overBudget: 'Over the 50 ms budget',
            others: 'svNetwork · svSync',
            lastHitch: 'Last hitch',
            hitchAt: (ms: string, time: string) => `${ms} at ${time}`,
            noHitch: 'None in the last hour',
            trend: 'svMain tick time over the last hour',
        },
        cpu: {
            label: 'FXServer CPU',
            unit: 'of one core',
            machine: 'Of the machine',
            main: 'svMain',
            networkSync: 'svNetwork · svSync',
            runtimes: 'JS · Mono · other',
            user: 'user',
            kernel: 'kernel',
            threadsHandles: 'Threads · handles',
            children: 'Child processes',
            childrenValue: (processes: number, cpu: string) =>
                `${count(processes, { one: 'process', other: 'processes' })} · ${cpu}`,
            trend: 'FXServer CPU over the last hour',
        },
        memory: {
            label: 'FXServer memory',
            unit: (unit: string) => `${unit} private`,
            possibleLeak: 'Possible leak',
            sinceStart: 'Since start',
            perHour: (growth: string) => `${growth}/h`,
            workingSet: 'Working set',
            withPeak: (now: string, peak: string) => `${now} · peak ${peak}`,
            heap: 'JS heap',
            io: 'I/O read · write',
            handles: 'Handles',
            handlesSinceStart: (growth: string) => `${growth}/h since start`,
            perSecond: (bytes: string) => `${bytes}/s`,
            trend: 'FXServer private memory over the last hour',
        },
        host: {
            label: 'Host',
            unit: 'CPU',
            memory: 'RAM',
            disk: 'Disk free · latency',
            idle: 'idle',
            network: 'Network in · out',
            clock: 'CPU clock',
            // Windows gives the rated speed, which a boosting processor goes past.
            clockValue: (now: string, rated: string) => `${now} GHz · ${rated} GHz rated`,
            limited: (share: string) => ` · limited to ${share}`,
            steal: 'Steal',
            pressure: 'Pressure',
            pressureValue: (cpu: string, memory: string, io: string) =>
                `cpu ${cpu} · memory ${memory} · io ${io}`,
            trend: 'Host CPU over the last hour',
        },
        observer: {
            label: 'Observer',
            running: 'Running',
            unreachable: 'Cannot be reached',
            unit: (unit: string) => `${unit} RAM`,
            cpu: 'CPU',
            clients: 'Dashboard clients',
            databases: 'Databases',
            databasesValue: (state: string, metrics: string) => `${state} · ${metrics}`,
            version: 'Version',
            versionValue: (version: string, uptime: string) => `${version} · up ${uptime}`,
            trend: 'Observer memory over the last hour',
        },
        ratio: (part: string, whole: string) => `${part} / ${whole}`,
        pair: (first: string, second: string) => `${first} · ${second}`,
        triple: (first: string, second: string, third: string) => `${first} · ${second} · ${third}`,
    },
    distribution: {
        key: (part: string, share: string) => `${part} ${share}`,
    },
    tree: {
        title: 'FXServer tree',
        now: 'Now',
        children: 'Child processes',
        startedLastHour: 'Started in the last hour',
        wholeTree: 'Whole tree CPU',
        ofOneCore: (share: string) => `${share} of one core`,
        endedIncluded: 'ended processes included',
        memoryPeak: 'Tree memory peak',
        faults: 'Page faults',
        faultsValue: (perSecond: string, hard: string | null) =>
            hard === null ? `${perSecond}/s` : `${perSecond}/s · ${hard} hard/s`,
        threadsHandles: (threads: string, handles: string, growth: string | null) =>
            growth === null ? `${threads} · ${handles}` : `${threads} · ${handles} · ${growth}/h`,
    },
    threads: {
        title: 'Threads by CPU',
        meta: 'Last hour · % of one core',
        caption: "FXServer's threads by CPU over the last hour, in percent of one core",
        thread: 'Thread',
        share: 'Share of FXServer CPU',
        cpu: 'CPU',
        others: 'Others',
        unnamed: 'Unnamed',
        empty: 'No thread was measured in the last hour.',
        failed: 'The threads could not be read. They are read again in a moment.',
        loading: 'Loading the threads',
    },
    charts: {
        ranges,
        event: 'Event',
        down: 'Down',
        downFor: (duration: string, range: string) => `Down for ${duration} over ${range}.`,
        players: {
            title: 'Online players',
            range: 'Online players range',
            every: (step: string) => `Every ${step}`,
            players: 'Players',
            maxSlots: 'Max slots',
            minMax: 'Min–max',
            maxSlotsAt: (slots: string) => `Max slots ${slots}`,
            tooltip: (players: number) => count(players, { one: 'player', other: 'players' }),
            summary: (average: string, range: string, peak: string, at: string) =>
                `${average} on average over ${range}. Peak ${peak} at ${at}.`,
            summaryNow: (now: string, average: string, range: string, peak: string, at: string) =>
                `${now} online now, ${average} on average over ${range}. Peak ${peak} at ${at}.`,
            empty: 'Nothing was measured over this range.',
            failed: 'The players chart could not be read. It is read again in a moment.',
            unavailable: 'The players chart could not be shown. Reload the page to see it.',
            loading: 'Loading the players chart',
        },
        tick: {
            title: 'Tick time',
            range: 'Tick time range',
            meta: 'Milliseconds, log scale',
            main: 'svMain',
            network: 'svNetwork',
            sync: 'svSync',
            budget: (ms: string) => `${ms} ms budget`,
            tooltip: (main: string, network: string, sync: string) =>
                `svMain ${main} · svNetwork ${network} · svSync ${sync}`,
            average: 'svMain average',
            ms: 'ms',
            mainOver: (ms: string) => `svMain over ${ms} ms`,
            ofTicks: 'of ticks',
            othersOver: (network: string, sync: string) => `svNetwork · svSync over ${network} · ${sync} ms`,
            longest: 'Longest hitch',
            msAt: (time: string) => `ms at ${time}`,
            none: 'None',
            empty: 'Nothing was measured over this range.',
            failed: 'The tick time chart could not be read. It is read again in a moment.',
            unavailable: 'The tick time chart could not be shown. Reload the page to see it.',
            loading: 'Loading the tick time chart',
        },
        markers: {
            start: 'Start',
            restart: 'Restart',
            crash: 'Crash',
            build: (build: number | null) => (build === null ? 'Build changed' : `Build ${build}`),
            backOnline: (time: string) => ` · back online ${time}`,
            inWords: (marker: string, time: string, backOnline: string | null) =>
                backOnline === null ? `${marker} ${time}` : `${marker} ${time}, back online ${backOnline}`,
            listed: (markers: readonly string[], more: number) =>
                more > 0 ? `${markers.join(' · ')} and ${more} more` : markers.join(' · '),
        },
        attribution: 'Charts by',
        library: 'TradingView Lightweight Charts™',
    },
    findings: {
        title: 'Console findings',
        lead: 'What the console showed since FXServer last started that points at a fault: script errors, resources that did not start, settings FXServer refused. Read from every line, counted until the next start.',
        since: (when: string) => `since the start of ${when}`,
        noStart: 'FXServer has not started since Observer did. Its findings come with its console.',
        none: 'Nothing in the console points at a fault since FXServer last started.',
        truncated: (kept: number) =>
            `Only the first ${formatNumber('en', kept)} findings of this start are kept: more came after them.`,
        tiles: {
            errors: 'Errors',
            warnings: 'Warnings',
            notices: 'Notices',
            resources: 'Resources',
            findings: (findings: number) => (findings === 1 ? 'finding' : 'findings'),
            seen: (lines: number) => (lines === 1 ? 'seen once' : `seen ${formatNumber('en', lines)} times`),
            resourcesUnit: (resources: number) => (resources === 1 ? 'resource' : 'resources'),
            resourcesAbout: 'with at least one finding',
        },
        show: 'Show',
        shows: { all: 'All', error: 'Errors', warning: 'Warnings', notice: 'Notices' },
        find: 'Resource, file or command',
        byResource: 'By resource',
        list: 'Findings',
        noMatch: 'No finding matches.',
        engine: 'The server itself',
        showLine: 'Show the line',
        openChannel: 'Open the channel in Logs',
        times: (lines: number) => (lines === 1 ? 'once' : `${formatNumber('en', lines)} times`),
        last: (time: string) => `last ${time}`,
        severities: { error: 'Error', warning: 'Warning', notice: 'Notice' } satisfies Record<
            FindingSeverity,
            string
        >,
        counts: {
            error: (findings: number) => count(findings, { one: 'error', other: 'errors' }),
            warning: (findings: number) => count(findings, { one: 'warning', other: 'warnings' }),
            notice: (findings: number) => count(findings, { one: 'notice', other: 'notices' }),
        } satisfies Record<FindingSeverity, (findings: number) => string>,
        rules: {
            scriptError: {
                name: 'Script error',
                about: 'A Lua error at this line stopped what the thread was doing.',
            },
            scriptLoad: {
                name: 'Script not loaded',
                about: 'A script the manifest lists that FXServer could not read or load.',
            },
            resourceStartFailed: { name: 'Did not start', about: 'FXServer could not start this resource.' },
            logAlert: {
                name: 'Log alert',
                about: 'An alert rule of the log channels matched lines this resource wrote, in the channel named. The lines are on the Logs page.',
            },
            resourceNotFound: {
                name: 'Not found',
                about: 'A resource asked for by name that FXServer does not have.',
            },
            commandTaken: {
                name: 'Command taken',
                about: 'A command registered under a name already taken.',
            },
            noRuntime: {
                name: 'No runtime',
                about: 'A file listed as a script that no runtime reads, such as a JSON file among server scripts.',
            },
            stateBagTooLarge: {
                name: 'State bag too large',
                about: 'A replicated state bag key or value longer than FXServer advises.',
            },
            deprecatedNative: {
                name: 'Deprecated native',
                about: 'A native that FXServer says has no effect any more.',
            },
            nativeArgument: {
                name: 'Wrong argument',
                about: 'A native called with an argument of a type it does not take.',
            },
            streamFolder: {
                name: "Old 'stream/' folder",
                about: "FiveM Enhanced asks for 'stream_enhanced/' in its place.",
            },
            dataFileMissing: {
                name: 'Data file missing',
                about: 'A data file the manifest lists that is not in the resource.',
            },
            poolSize: {
                name: 'Pool size refused',
                about: 'A request to grow this pool, which FXServer does not allow.',
            },
            configCommand: {
                name: 'Config line refused',
                about: 'A line of the cfg FXServer could not run.',
            },
            listingUnreachable: {
                name: 'Not on the server list',
                about: "Cfx.re's server list could not reach the server, so players may not find it there.",
            },
            licenseMissing: {
                name: 'No licence key',
                about: 'FXServer refuses to run without a valid sv_licenseKey.',
            },
        } satisfies Record<ConsoleRule, { name: string; about: string }>,
        footnote:
            'Observer reads the lines FXServer prints, for FiveM Legacy and RedM as for FiveM Enhanced. A line no rule knows is left alone: the console holds every one.',
    },
    starts: {
        title: 'Starts',
        lead: 'How long FXServer took to start, start by start, and what each resource took of it. The latest sixty starts are kept, each set beside the one before.',
        none: 'No start is recorded yet. Observer keeps the times of each start of FXServer from the next one.',
        tiles: {
            last: 'Last start',
            lastNone: 'not ready yet',
            lastAbout: (change: string) => `${change} on the one before`,
            lastFirst: 'the first one kept',
            median: 'Median start',
            medianAbout: (starts: number) => `over the last ${formatNumber('en', starts)}`,
            slowest: 'Slowest resource',
            slowestAbout: (resource: string) => `${resource}, in the last start`,
            slowestNone: 'none timed',
            failed: 'Did not start',
            failedUnit: (resources: number) => (resources === 1 ? 'resource' : 'resources'),
            failedAbout: 'in the last start',
        },
        seconds: 's',
        chart: 'Each start, oldest to newest',
        chartRestarted: 'Started or restarted',
        chartRecovery: 'After a crash',
        chartShown: 'Shown below',
        chartLabel: (starts: number, last: string) =>
            `${count(starts, { one: 'start', other: 'starts' })}, the last one ${last}`,
        kinds: { requested: 'Started', restart: 'Restart', recovery: 'After a crash' } satisfies Record<
            StartKind,
            string
        >,
        list: 'Starts',
        kept: (starts: number) => `${formatNumber('en', starts)} kept`,
        showAll: (starts: number) => `Show all ${formatNumber('en', starts)}`,
        show: (when: string) => `Show the start of ${when}`,
        columns: {
            when: 'When',
            kind: 'How',
            build: 'Build',
            took: 'Took',
            resources: 'Resources',
            slowest: 'Slowest',
        },
        failedChip: (resources: number) => `${formatNumber('en', resources)} failed`,
        didNotStartChip: (resources: number) => `${formatNumber('en', resources)} did not start`,
        resources: (resources: number) => count(resources, { one: 'resource', other: 'resources' }),
        heading: (when: string) => `Start of ${when}`,
        meta: {
            build: (build: number) => `build ${build}`,
            started: (resources: number, failed: number) =>
                failed === 0
                    ? count(resources, { one: 'resource', other: 'resources' })
                    : `${count(resources, { one: 'resource', other: 'resources' })}, ${formatNumber('en', failed)} did not start`,
            cut: 'more resources started than are kept',
        },
        compare: 'Compared with',
        before: (when: string) => `${when} (before it)`,
        nothingBefore: 'No start before it is kept.',
        sort: 'Sort',
        sorts: { change: 'By change', time: 'By time', order: 'In start order' },
        cols: { resource: 'Resource', time: 'Time', before: 'Before', change: 'Change' },
        didNotStart: 'Did not start',
        new: 'New',
        failedBefore: 'Failed before',
        same: '±0',
        slower: (change: string) => `${change} slower`,
        faster: (change: string) => `${change} faster`,
        beforeAt: (time: string) => `before ${time}`,
        gone: 'Gone since that start:',
        footnote:
            "A resource's time is what FXServer's console showed: from what it said before to the line that says the resource started. Resources start one after the other; one with no server script starts almost at once.",
    },
    statistics: {
        title: 'Statistics',
        tabs: {
            label: 'Statistics views',
            timeline: 'Timeline',
            measures: 'Measures',
            insights: 'Insights',
            players: 'Players',
            stability: 'Stability',
        },
        measures: {
            about: 'Every measure of FXServer, the host and Observer, as the latest samples read them.',
        },
        needsDrops: 'How long players stay and stability need the permission to view drops.',
        timeline: {
            range: 'Timeline range',
            compare: 'Compare with last week',
            resetZoom: 'Reset zoom',
            zoomed: (from: string, to: string) => `${from} to ${to}`,
            every: 'Read every 30 s',
            title: 'Timeline',
            meta: 'One time axis for every lane',
            lanes: {
                players: 'Players',
                frames: 'Frame time · ms',
                cpu: 'CPU · % of one core',
                memory: 'Memory',
                ping: 'Ping · ms',
                network: 'Host network',
                heap: 'JS heap',
                disk: 'Host disk · ms',
            },
            extra: { ping: 'Ping', network: 'Network', heap: 'JS heap', disk: 'Host disk' },
            addLanes: 'Lanes',
            keys: {
                online: 'Online',
                usual: 'Usual range, 4 weeks',
                median: 'Median',
                mean: 'Mean',
                tail: 'p95 to p99',
                budget: (ms: string) => `Budget ${ms}`,
                hitch: 'Hitch',
                main: 'svMain',
                server: 'Network + sync',
                other: 'Other threads',
                total: 'Total',
                inUse: 'Private',
                trend: (rate: string) => `Trend ${rate}/h`,
                forecast: 'Forecast',
                lastWeek: 'Last week',
                average: 'Average',
                p95: 'p95',
                received: 'In',
                sent: 'Out',
                used: 'Used',
                heapTotal: 'Total',
                latency: 'Per transfer',
            },
            forecast: 'Forecast',
            now: 'Now',
            hint: 'Drag across the chart to zoom · every lane follows',
            keyboard: 'Arrow keys move the cursor, + and − zoom around it, Escape goes back to the range.',
            percentilesSince: (date: string) => `Percentiles since ${date}; the mean before them.`,
            noPercentiles:
                'Percentiles start with this version of Observer: until then the line is the mean.',
            loading: 'Loading the timeline',
            failed: 'The timeline could not be read. It is read again in a moment.',
            empty: 'Nothing was measured over this window.',
            showTable: 'Show as table',
            hideTable: 'Hide the table',
            table: {
                caption: (from: string, to: string) => `The timeline from ${from} to ${to}, in 48 steps`,
                time: 'From',
                players: 'Players',
                median: 'Frame median',
                p99: 'Frame p99',
                cpu: 'CPU',
                memory: 'Memory',
            },
            summary: {
                players: (average: string, peak: string, at: string) =>
                    `Players: ${average} on average, ${peak} at the peak, at ${at}.`,
                frames: (median: string, p99: string) => `Frame time: median ${median}, p99 up to ${p99}.`,
                mean: (mean: string) => `Frame time: ${mean} on average.`,
                hitches: (hitches: number) => count(hitches, { one: 'hitch', other: 'hitches' }) + '.',
                cpu: (average: string, peak: string) =>
                    `CPU: ${average} of one core on average, ${peak} at most.`,
                memory: (now: string) => `Memory: ${now} at the end of the window.`,
                trend: (rate: string) => ` Since the start of the run: ${rate} an hour.`,
            },
        },
        instant: {
            label: (time: string) => `At ${time}`,
            under: 'Under the cursor',
            latest: 'Latest',
            players: 'Players',
            frames: 'Frame time',
            cpu: 'CPU',
            memory: 'Memory',
            ping: 'Ping',
            network: 'Host network',
            heap: 'JS heap',
            disk: 'Host disk',
            change: (delta: string) => `${delta} in 5 min`,
            median: 'median',
            p95: 'p95',
            p99: 'p99',
            mean: 'mean',
            below: (ms: string) => `< ${ms} ms`,
            atLeast: (ms: string) => `≥ ${ms} ms`,
            main: (share: string) => `svMain ${share}`,
            machine: (share: string) => `${share} of the machine`,
            inOut: (received: string, sent: string) => `${received} in · ${sent} out`,
            ofTotal: (used: string, total: string) => `${used} of ${total}`,
            around: 'Around this moment',
            nothing: 'Nothing recorded around this moment.',
            unknown: 'n/a',
        },
        events: {
            title: 'In this window',
            none: 'Nothing was recorded in this window.',
            more: (more: number) => `and ${count(more, { one: 'more event', other: 'more events' })}`,
            omitted: {
                changes:
                    'File changes are left out: your account may not view them, or they are turned off on this Observer.',
                drops: 'Crash waves and bursts of drops are left out: your account may not view drops, or player drops are turned off on this Observer.',
            },
            start: 'Start',
            restart: 'Restart',
            stop: 'Stop',
            crash: 'Crash',
            hang: 'Hang',
            backOnline: (time: string) => `back online ${time}`,
            build: (build: number) => `build ${build}`,
            changes: (names: string[], more: number) =>
                names.length === 0
                    ? 'Changes at the start'
                    : `${list(more > 0 ? [...names, count(more, { one: 'other', other: 'others' })] : names)} changed`,
            buildChange: (build: number | null) => (build === null ? 'Build changed' : `Build ${build}`),
            resource: {
                started: (name: string) => `${name} started`,
                stopped: (name: string) => `${name} stopped`,
                restarted: (name: string) => `${name} restarted`,
            } satisfies Record<LiveChangeKind, (name: string) => string>,
            files: (files: number, resources: string[]) =>
                resources.length === 0
                    ? `${count(files, { one: 'file', other: 'files' })} changed`
                    : `${resources[0]}: ${count(files, { one: 'file', other: 'files' })} changed`,
            by: (names: string[]) => `by ${list(names)}`,
            wave: (crashes: number, players: number, during: string) =>
                `${count(crashes, { one: 'crash', other: 'crashes' })} from ${count(players, { one: 'player', other: 'players' })} in ${during}, one signature`,
            waveShort: (crashes: number) => count(crashes, { one: 'crash', other: 'crashes' }),
            incident: (drops: number) =>
                `${count(drops, { one: 'player', other: 'players' })} dropped at once`,
            duringHitch: (ms: string) => ` during a ${ms} hitch`,
            backup: 'Backup',
            backupFailed: 'Backup failed',
            diff: 'Diff',
            drops: 'Drops',
        },
        link: {
            title: 'Likely link',
            sentence: (after: string, change: string) =>
                `The crashes start ${after} after ${change}, and none happened with this signature in the 4 weeks before.`,
            names: (resource: string) => `They name ${resource}.`,
            openDiff: 'Open the diff',
            notRelated: 'Not related',
            dismissed: 'Marked not related to this change.',
            undo: 'Undo',
            failed: 'This could not be saved.',
        },
        insights: {
            range: 'Insights range',
        },
        frames: {
            title: 'Frame time distribution',
            meta: (range: string) => `Share of svMain's frames by duration, ${range}`,
            better: (change: string) => `p99 ${change} vs before`,
            worse: (change: string) => `p99 ${change} vs before`,
            same: 'p99 about the same',
            now: 'This period',
            before: 'The period before',
            overBudget: 'Over budget',
            figures: (p50: string, p95: string, p99: string) => `p50 ${p50} · p95 ${p95} · p99 ${p99}`,
            underBudget: (share: string, ms: string) =>
                `${share} of frames finish under the ${ms} ms budget.`,
            interval: (from: string, to: string) => `${from}–${to}`,
            under: (ms: string) => `< ${ms}`,
            beyond: (ms: string) => `> ${ms}`,
            bar: (interval: string, share: string, before: string | null) =>
                before === null
                    ? `${interval} ms: ${share} of frames`
                    : `${interval} ms: ${share} of frames, ${before} the period before`,
            noBefore: 'The period before has no histogram on the same bounds to compare with.',
            empty: 'No frame was measured over this range: the histograms start with this version of Observer.',
            since: (date: string) => `Histograms kept since ${date}.`,
            failed: 'The frame time distribution could not be read.',
        },
        hours: {
            title: 'Best time to restart',
            meta: 'Average players by day and hour, last 4 weeks',
            zone: (zone: string) => `Days and hours in ${zone}`,
            quietest: 'quietest',
            restartNow: 'restart now',
            cell: (day: string, hour: string, players: string) =>
                `${day} ${hour}, ${players} players on average`,
            unmeasured: (day: string, hour: string) => `${day} ${hour}, not measured`,
            advice: (time: string, now: string, quiet: string, then: string) =>
                `Your daily restart at ${time} cuts off ${now} players on average. At ${quiet} it would cut off ${then}.`,
            already: (time: string) => `Your restart at ${time} is already in the quietest hour.`,
            close: (time: string, now: string) =>
                `Your restart at ${time} cuts off ${now} players on average, close to the quietest hour.`,
            quiet: (quiet: string, players: string) =>
                `The quietest hour is ${quiet}, with ${players} players on average.`,
            interval: (quiet: string, players: string) =>
                `Restarts run on an interval. The quietest hour is ${quiet}, with ${players} players on average.`,
            move: (time: string) => `Move the restart to ${time}`,
            fewer: 'Fewer',
            more: 'More players',
            empty: 'Not enough hours were measured over the last 4 weeks to tell.',
            failed: 'The players by hour could not be read.',
        },
        memory: {
            title: 'Memory, run after run',
            meta: (range: string) =>
                `FXServer's private memory over ${range}, and where it heads without a restart`,
            leak: 'Possible leak',
            rate: (rate: string) => `${rate}/h`,
            accelerating: (perRun: string) =>
                `Each run grows faster than the one before: ${perRun}/h more each time.`,
            steady: 'Runs do not grow faster one after the other.',
            fewRuns: 'An acceleration needs 3 runs long enough to fit.',
            forecast: (value: string, after: string) =>
                `Without a restart it would reach ${value} in ${after}.`,
            fittedFrom: (date: string) => `Runs before ${date} have no minutes left to fit.`,
            restart: 'Start of a run',
            empty: 'FXServer did not run over this range.',
            failed: 'Memory run after run could not be read.',
            summary: (runs: number) => `${count(runs, { one: 'run', other: 'runs' })} over the range.`,
            runRate: (start: string, rate: string) => `Run of ${start}: ${rate} an hour.`,
        },
        sessions: {
            title: 'How long players stay',
            meta: 'Share of sessions still connected after a given time',
            now: 'Started in the range',
            before: '4 weeks before',
            first: 'First 10 min',
            usual: (time: string) => `usual ${time}`,
            longer: 'over 4h',
            summary: (median: string, before: string) =>
                `Half of the sessions end within ${median}, against ${before} for those of the 4 weeks before.`,
            early: (now: string, before: string) => `${now} end in the first 10 minutes (${before} before).`,
            earlyCrashes: (share: string) => `${share} of the crashes hit players in their first 10 minutes.`,
            kept: (date: string) => `Sessions are kept since ${date}: the weeks before are cut there.`,
            empty: 'No session started over this range.',
            failed: 'How long players stay could not be read.',
        },
        stability: {
            title: 'Stability, 90 days',
            meta: 'Unexpected drops per 100 hours of play, one square a day',
            day: (date: string, rate: string) => `${date}, ${rate} unexpected drops per 100 hours of play`,
            noPlay: (date: string) => `${date}, nobody played`,
            build: (build: string) => `Build ${build}`,
            fewer: 'Fewer',
            more: 'More drops',
            summary: (worst: string, at: string, average: string) =>
                `${average} unexpected drops per 100 hours of play on average; the worst day ${at}, ${worst}.`,
            empty: 'Nobody played over the last 90 days.',
            failed: 'Stability could not be read.',
        },
        effects: {
            title: 'What moved stability',
            note: 'Each line compares the unexpected drop rate in the 7 days before and after a change Observer recorded: a build, the cfg, the launch settings or resources. A side stops at the next change.',
            build: (build: number | null) =>
                build === null ? 'FXServer build changed' : `FXServer build ${build}`,
            gameBuild: 'Game build changed',
            cfg: 'cfg changed',
            launch: 'Launch settings changed',
            resources: (names: string[], more: number) =>
                `${list(more > 0 ? [...names, count(more, { one: 'other', other: 'others' })] : names)} changed`,
            rates: (before: string, after: string) => `${before} → ${after}`,
            verdicts: {
                rising: (change: string) => change,
                falling: (change: string) => change,
                noClearChange: (change: string) => `${change}, within noise`,
                notEnoughDrops: () => 'Not enough drops',
            } satisfies Record<TrendVerdict, (change: string) => string>,
            soFar: 'so far',
            buildsOnly:
                'Changes of resources, the cfg and the launch settings need the permission to view changes: builds only.',
            empty: 'No change was recorded in the last 90 days.',
            failed: 'What moved stability could not be read.',
        },
    },
    schedule: {
        title: 'Restarts',
        gloss: 'When FXServer restarts by itself.',
        zone: (zone: string, offset: string) => `Times in ${zone} (${offset})`,
        zoneUnknown: (zone: string) => `Times in UTC: this browser does not know ${zone}`,
        loading: 'Reading the schedule',
        unknown: 'The schedule is not known while the live link is down.',
        outOfDate: 'The live link is down: the schedule shown may be out of date. Nothing typed is lost.',
        nextTitle: 'Next restart',
        when: (day: string, left: string) => `${day} · in ${left}`,
        dayTime: (day: string, time: string) => `${day} ${time}`,
        issueOf: (subject: string, problem: string) => `${subject}: ${problem}`,
        fromSchedule: 'From the schedule.',
        oneOff: (by: string) => `One-off, planned by ${by}.`,
        oneOffMemory: (used: string, limit: string) =>
            `Planned by Observer: FXServer used ${used}, past its ${limit} limit.`,
        skipsWhenEmpty: 'Skipped if no one is online at its time.',
        delayedFrom: (time: string, by: string) => `Delayed from ${time} by ${by}.`,
        stopped: 'FXServer is stopped: the schedule only restarts a running server.',
        countsFromStart: 'Counts from the next start of FXServer.',
        emptyTitle: 'No scheduled restart',
        emptyBody:
            'Choose fixed times or an interval in the restart settings. Your resources hear of each restart before it comes.',
        setUp: 'Set up restarts',
        actions: 'Restart actions',
        skip: 'Skip',
        restore: 'Restore',
        delay: 'Delay',
        delayBy: (amount: string) => `Delay by ${amount}`,
        restartOnce: 'Restart once…',
        cancelOneOff: 'Cancel the one-off',
        notPermittedPlan: 'Your account cannot change the schedule.',
        notPermittedOnce: 'Your account cannot restart FXServer.',
        notRunning: 'FXServer is not running.',
        stoppingOnce: 'FXServer is stopping: plan the restart once it runs again.',
        hungOnce: 'FXServer is not responding and is being stopped: plan the restart once it runs again.',
        oneSkip: (time: string) => `Restore ${time} first: one restart can be skipped at a time.`,
        unavailable: (action: string, reason: string) => `${action} does nothing now. ${reason}`,
        failed: (action: string, error: string) => `${action} did not go through. ${error}`,
        dismiss: 'Dismiss',
        skipped: (time: string) => `The restart at ${time} is skipped.`,
        restored: (time: string) => `The restart at ${time} is back.`,
        delayed: (time: string) => `The restart moved to ${time}.`,
        planned: (when: string) => `Planned for ${when}.`,
        cancelled: 'The single restart is cancelled.',
        onceTitle: 'Restart FXServer once',
        onceWhen: 'When',
        onceIn: 'In',
        onceAt: 'At',
        onceMinutes: 'Minutes from now',
        onceTime: 'Time',
        onceMinutesShort: (minutes: number) => `${formatNumber('en', minutes)} min`,
        onceHint:
            'It replaces any single restart planned before. Resources hear of it at once when it is inside the warnings, then at each one.',
        onceSubmit: 'Plan the restart',
        onceRange: `A whole number of minutes, from 1 to ${formatNumber('en', 1440)}.`,
        onceTimeRequired: 'Pick a time, hours and minutes.',
        upcomingTitle: 'Upcoming',
        upcomingEmpty: 'No restart ahead.',
        skippedBy: (by: string) => `Skipped by ${by}`,
        skippedStart: (time: string) => `Skipped: FXServer started at ${time}`,
        delayedTo: (time: string) => `Delayed to ${time}`,
        moved: 'Moved by the clock change',
        readOnly: 'Your account can see these settings, not change them.',
        modes: {
            fixedTimes: 'Fixed times',
            interval: 'Interval',
        } satisfies Record<ScheduleMode, string>,
        times: 'Times',
        noTimes: 'No time yet.',
        removeTime: (time: string) => `Remove ${time}`,
        addTime: 'Add a time',
        timeIncomplete: 'Type a full time: hours and minutes.',
        listedAlready: 'Already in the list.',
        add: 'Add',
        every: 'Every',
        everyHours: 'Hours between two restarts',
        hoursFrom: 'hours from',
        from: 'Starting at',
        fill: 'Fill',
        fillLegend: 'Fill the list with times a few hours apart',
        fillHint: 'Fills the list with times that many hours apart. Only the list is kept.',
        intervalHours: 'Hours',
        intervalMinutes: 'Minutes',
        intervalHint: 'Counts from each start of FXServer, a restart after a crash included.',
        hostZone: (zone: string | null) => (zone === null ? "Host's zone" : `Host's zone (${zone})`),
        timeZoneHint:
            'Observer has the last word: a zone its own time zone database does not know is refused.',
        warnings: 'Warnings',
        warningMinutes: (minutes: number) => `${formatNumber('en', minutes)} min`,
        removeWarning: (minutes: number) =>
            `Remove the warning ${count(minutes, { one: 'minute', other: 'minutes' })} before`,
        addWarning: 'Add a warning, in minutes before',
        resetWarnings: 'Reset to the defaults',
        saved: 'The schedule is saved. It applies at once.',
        discarded: 'Changes discarded.',
        changedElsewhere:
            'Someone saved the schedule since you opened it. Discard your changes to see theirs, then make yours again.',
        problems: {
            required: 'Add at least one time, or turn the schedule off.',
            tooMany: 'Too many: remove some.',
            invalidTime: 'Use a time between 00:00 and 23:59.',
            duplicate: 'This one is listed twice.',
            tooClose: 'Keep times at least 30 minutes apart, across midnight too.',
            outOfRange: 'This number is out of range.',
            unknownTimeZone: 'Observer does not know this time zone.',
        } satisfies Record<ScheduleProblem, string>,
        ranges: {
            intervalMinutes: 'Whole minutes, from 30 minutes to 7 days.',
            warning: 'A whole number of minutes, from 1 to 240.',
            skipAfterStart: 'A whole number of minutes, from 0 to 720.',
            memoryLimitMb: `From 0.5 GB to ${formatNumber('en', 1024)} GB.`,
            times: 'At most 48 times.',
            warnings: 'At most 16 warnings.',
        },
    },
    notify: {
        titles: {
            crash: 'FXServer crashed',
            hang: 'FXServer stopped responding',
            restartFailed: 'FXServer did not start again',
            unreachable: 'FXServer is not answering',
            probationFailed: 'A new build failed its trial',
        } satisfies Record<NotifyKind, string>,
        bodies: {
            crash: (event) => `${event.server ?? 'The server'} stopped by itself. Observer starts it again.`,
            hang: (event) =>
                `${event.server ?? 'The server'} stopped responding. Observer stops it and starts it again.`,
            restartFailed: (event) =>
                event.failures === null
                    ? `${event.server ?? 'The server'} could not start.`
                    : `${event.server ?? 'The server'} crashed ${count(event.failures, { one: 'time', other: 'times' })} in a row: Observer stopped starting it.`,
            unreachable: (event) => `${event.server ?? 'The server'} does not answer Observer's checks.`,
            probationFailed: (event) =>
                event.other === null
                    ? `Build ${event.build ?? ''} crashed or hung before it stayed up 10 minutes.`
                    : `Build ${event.build ?? ''} crashed or hung before it stayed up 10 minutes: FXServer went back to build ${event.other}.`,
        } satisfies Record<NotifyKind, (event: NotifyEvent) => string>,
    },
    alerts: {
        title: 'Alerts',
        meta: 'Last 24 hours',
        caption: 'Alerts of the last 24 hours, newest first',
        securityAlert: 'Security alert',
        crash: 'Crash',
        hang: 'Hang',
        shellStarted: "FXServer's tree started",
        crashedIn: 'in',
        crashed: 'FXServer crashed',
        exitedWith: (exit: string) => `FXServer exited with ${exit}`,
        stuckIn: (thread: string) => `${thread} was stuck in`,
        stuck: (thread: string) => `${thread} stopped responding`,
        busy: (thread: string) => `${thread} was busy on the CPU`,
        waitingIn: (thread: string) => `${thread} was waiting in`,
        times: (value: number) => `${formatNumber('en', value)} times`,
        parent: (name: string) => `parent ${name}`,
        leftRunning: 'left running, audited',
        inDays: (value: number) => `${ordinal(value)} time in 7 days`,
        exitCode: (code: string) => `exit code ${code}`,
        signal: (value: number) => `signal ${value}`,
        signals: {
            1: 'SIGHUP',
            2: 'SIGINT',
            4: 'SIGILL',
            6: 'SIGABRT',
            7: 'SIGBUS',
            8: 'SIGFPE',
            9: 'SIGKILL',
            11: 'SIGSEGV',
            13: 'SIGPIPE',
            15: 'SIGTERM',
        } as Record<number, string>,
        thread: (name: string) => `thread ${name}`,
        snapshot: 'dump taken before the kill',
        notListed: 'Not listed',
        unreachable:
            "Cfx.re's server list cannot reach the server: players may not find it there, nor connect to it.",
        open: 'Open Diagnostics',
        needsPermission: 'Needs the View diagnostics permission',
        listing: {
            show: 'What to check',
            firewall: (port: string | null) =>
                port === null
                    ? "Let the game port in, TCP and UDP, through this machine's firewall."
                    : `Let port ${port} in, TCP and UDP, through this machine's firewall.`,
            router: (port: string | null) =>
                port === null
                    ? 'Forward the game port, TCP and UDP, from the router or the host to this machine.'
                    : `Forward port ${port}, TCP and UDP, from the router or the host to this machine.`,
            override:
                'If players reach the server at another address than the one it answers from, set sv_listingIpOverride to that address in the cfg.',
            windows:
                'On Windows, these rules let the port in. Run them in PowerShell opened as administrator:',
            rule: 'Firewall rules',
        },
    },
    diagnostics: {
        title: 'Diagnostics',
        gloss: 'What FXServer starts, where it connects, and why it stopped.',
        forbidden: 'Your account cannot see the diagnostics.',
        loading: 'Reading the diagnostics',
        unavailable: 'The diagnostics are not known while the live link is down.',
        crashes: {
            title: 'Crashes and hangs',
            meta: (files: string, maxFiles: string, bytes: string, maxBytes: string) =>
                `Dumps ${files} of ${maxFiles} · ${bytes} of ${maxBytes}`,
            free: (bytes: string) => `${bytes} free`,
            caption: 'Crashes, hangs and dumps found, newest first',
            when: 'When',
            what: 'What',
            group: 'Group',
            files: 'Files',
            actions: 'Actions',
            kinds: { crash: 'Crash', hang: 'Hang', found: 'Found' },
            found: 'Dumps no crash or hang explains',
            hung: 'FXServer stopped responding',
            exited: (exit: string) => `FXServer exited with ${exit}`,
            reading: 'Reading the dump…',
            unreadable: 'The dump could not be read',
            noDump: 'No dump to read',
            thread: (name: string) => `thread ${name}`,
            build: (build: number) => `build ${build}`,
            inDays: (value: number) => `${formatNumber('en', value)} in 7 days`,
            fileKinds: {
                minidump: 'minidump',
                fullDump: 'full dump',
                liveDump: 'live dump',
                hangDump: 'hang dump',
                hangReport: 'thread report',
                other: 'file',
            },
            staysOnHost: 'stays on the host',
            removed: 'removed',
            details: 'Details',
            hideDetails: 'Hide details',
            frames: 'Stack scan, approximate without symbols',
            noFrames: 'No frame was read.',
            watchdog: 'Watchdog stack',
            threads: 'Threads',
            threadsCaption: 'svMain first, then the busiest threads',
            threadName: 'Thread',
            threadState: 'State',
            threadCpu: 'CPU',
            threadCall: 'System call',
            syscallsHidden: 'This host hides the system calls threads wait in (kernel.yama.ptrace_scope).',
            download: (name: string) => `Download ${name}`,
            deleteFiles: 'Delete files…',
            whatChanged: 'What changed before this run',
            deleteTitle: 'Delete these files?',
            deleteBody:
                "Its dumps hold FXServer's memory. They are deleted from the host; the analysis stays.",
            deleteConfirm: 'Delete files',
            deleted: 'Files deleted from the host',
            emptyTitle: 'No crash or hang recorded',
            emptyBody: 'When FXServer crashes or stops responding, what Observer reads of it shows here.',
        },
        processes: {
            title: 'Processes FXServer started',
            meta: 'Watched as they start',
            caption: 'Processes FXServer started, latest first',
            started: 'Started',
            process: 'Process',
            kind: 'Kind',
            parent: 'Parent',
            run: 'Run',
            count: 'Count',
            state: 'State',
            kinds: {
                shell: 'Security alert',
                other: 'Unexpected',
                dumpServer: 'Crash dump server',
                consoleHost: 'Console host',
                node: 'Node.js of a resource',
            },
            unread: 'ended before it was read',
            cut: 'cut at 4 KB',
            more: 'Show the whole command line',
            less: 'Show less',
            generation: (value: number) => `#${value}`,
            times: (value: number) => `×${formatNumber('en', value)}`,
            running: 'Running',
            ended: (time: string) => `Ended ${time}`,
            limits: "A program started through a service, the task scheduler or WMI is not FXServer's child, and shows as the tool that launched it. On Linux a program that ends within a quarter of a second can be missed.",
            emptyTitle: 'Nothing started yet',
            emptyBody: "FXServer's crash dump server and console host show here once it runs.",
        },
        connections: {
            title: 'Connections',
            meta: 'Every 2 s · last 24 hours',
            destinations: 'Destinations',
            destinationsCaption: 'Where the processes of FXServer connected in the last 24 hours',
            listening: 'Listening',
            listeningCaption: 'Where the processes of FXServer listen',
            destination: 'Destination',
            scope: 'Scope',
            protocol: 'Protocol',
            process: 'Process',
            openNow: 'Open now',
            peak: 'Peak',
            lastSeen: 'Last seen',
            endpoint: 'Endpoint',
            role: 'Role',
            inbound: 'Inbound now',
            new: 'New',
            game: 'Game endpoint',
            scopes: { loopback: 'Loopback', private: 'Private network', public: 'Public' },
            services: {
                mysql: 'MySQL',
                postgresql: 'PostgreSQL',
                redis: 'Redis',
                mongodb: 'MongoDB',
                https: 'HTTPS',
                http: 'HTTP',
                dns: 'DNS',
            },
            protocols: { tcp: 'TCP', udp: 'UDP' },
            none: 'No connection in the last 24 hours.',
            noListener: 'Nothing listens while FXServer is stopped.',
            noListenerSeen: "No socket of FXServer's tree listens right now.",
            footer: 'Connections shorter than 2 s may not show. Windows lists UDP sockets without their remote end.',
        },
        exceptions: {
            '0xC0000005': 'Access violation',
            '0xC000001D': 'Illegal instruction',
            '0xC0000017': 'Out of memory',
            '0xC0000094': 'Integer division by zero',
            '0xC00000FD': 'Stack overflow',
            '0xC0000374': 'Heap corruption',
            '0xC0000409': 'Stack buffer overrun',
            '0x80000003': 'Breakpoint',
        } as Record<string, string>,
        threadStates: {
            running: 'running',
            sleeping: 'sleeping',
            diskWait: 'waiting on a disk',
            stopped: 'stopped',
            zombie: 'ended',
            other: 'other',
        },
        syscallGroups: {
            lock: 'waiting for a lock',
            io: 'waiting on input or output',
            wait: 'waiting for events',
            sleep: 'sleeping',
        },
    },
    players: {
        title: 'Players',
        gloss: 'Who plays, for how long, and how often.',
        zone: (zone: string, offset: string) => `Days and times in ${zone} (${offset})`,
        zoneUnknown: (zone: string) => `Days in ${zone}, times in UTC: this browser does not know ${zone}`,
        timeConnected: 'Play time is time connected: loading screens and idle players count.',
        forgotten:
            'The player was forgotten: their profile, play time, names and the identifiers only they held are deleted.',
        online: 'Online',
        offline: 'Offline',
        copyLicence: (license: string) => `Copy the licence ${license}`,
        // A name the player chose that nothing was left of once cleaned of control characters.
        noName: 'No name',
        // What the server's own resources call a player, a character for instance: their word,
        // which the panel shows as given and never takes for who the player is.
        label: {
            given: (resource: string | null) =>
                resource === null
                    ? "Given by the server's resources. Observer shows it as given: who the player is stays their licence."
                    : `Given by ${resource}, one of the server's resources. Observer shows it as given: who the player is stays their licence.`,
            mark: "Label from the server's resources",
            fivem: (name: string) => `FiveM: ${name}`,
        },
        now: {
            title: 'Online now',
            meta: (players: number) => `${count(players, { one: 'player', other: 'players' })} · every 10 s`,
            caption: 'Players connected now, by server ID',
            player: 'Player',
            licence: 'Licence',
            session: 'This session',
            total: 'Total play time',
            serverId: (id: number) => `ID ${id}`,
            actions: 'Actions',
            confirming: 'Confirming',
            confirmingHint: 'FXServer has not listed this player yet.',
            unconfirmed: 'Unconfirmed',
            unconfirmedHint: "FXServer's player list did not match: nothing is kept of who they are.",
            empty: 'Nobody is connected.',
            loading: 'Reading who is connected',
            failed: 'Who is connected could not be read. It is read again in 10 s.',
        },
        community: {
            title: 'Community',
            players: 'Unique players',
            newPlayers: 'New players',
            playTime: 'Play time',
            lastWeek: 'Last 7 days, today so far',
            before: 'The 7 days before',
            difference: 'Difference',
            period: 'Chart period',
            perDay: 'Per day',
            perWeek: 'Per week',
            tooltipPlayers: (players: number | null) =>
                players === null
                    ? 'Unique players not known'
                    : count(players, { one: 'unique player', other: 'unique players' }),
            tooltipOthers: (newPlayers: number, playTime: string) =>
                `${formatNumber('en', newPlayers)} new · ${playTime} played`,
            todaySoFar: 'today, so far',
            weekSoFar: 'this week, so far',
            weekOf: (first: string, last: string) => `${first} to ${last}`,
            summaryDays: (peak: number, day: string, players: number, newPlayers: number, playTime: string) =>
                `At most ${count(peak, { one: 'player', other: 'players' })} in a day, on ${day}. Today, so far: ${count(players, { one: 'player', other: 'players' })}, ${formatNumber('en', newPlayers)} new, ${playTime} played.`,
            summaryWeeks: (players: number, newPlayers: number, playTime: string) =>
                `This week, so far: ${count(players, { one: 'player', other: 'players' })}, ${formatNumber('en', newPlayers)} new, ${playTime} played. Unique players per week are known for the last two weeks only.`,
            empty: 'Nobody played in the last 30 days.',
            loading: 'Loading the community figures',
            failed: 'The community figures could not be read.',
        },
        list: {
            title: 'All players',
            search: 'Search players',
            searchHint: "The start of a name or of a label's name, a label's whole ID, or a licence.",
            searchHintIdentifiers:
                "The start of a name or of a label's name, a label's whole ID, a licence, or any identifier with its prefix, such as discord:. Never an address.",
            submit: 'Search',
            clear: 'Clear',
            sort: 'Sort by',
            sorts: {
                playTime: 'Total play time',
                recent: 'Last 30 days',
                lastSeen: 'Last visit',
                firstSeen: 'First visit',
                sessions: 'Sessions',
            } satisfies Record<PlayerSort, string>,
            caption: (sort: string) => `Players, sorted by ${sort}, largest or latest first`,
            name: 'Name',
            licence: 'Licence',
            state: 'State',
            imported: (time: string) => `${time} before Observer`,
            empty: 'No player yet. A player shows here once FXServer has confirmed who they are.',
            noMatch: 'No player matches this search.',
            loadMore: 'Load more',
            shown: (players: number) => `${count(players, { one: 'player', other: 'players' })} shown`,
            allShown: (players: number) => `All ${count(players, { one: 'player', other: 'players' })} shown`,
            loading: 'Reading the players',
            failed: 'The players could not be read.',
        },
        profile: {
            back: 'All players',
            loading: 'Reading the player',
            failed: 'The player could not be read.',
            facts: 'About this player',
            label: 'Label',
            licence: 'Licence',
            firstSeen: 'First visit',
            lastSeen: 'Last visit',
            imported: 'Imported from txAdmin',
            total: 'Total play time',
            seenByObserver: 'Seen by Observer',
            beforeObserver: 'Before Observer',
            inProgress: 'Session in progress',
            last7: 'Last 7 days',
            last30: 'Last 30 days',
            todaySoFar: 'Today, so far',
            sessions: 'Sessions',
            average: 'Average',
            longest: 'Longest',
            noSession: 'None seen by Observer yet',
            firstInProgress: 'The first one is under way',
            crashRate: 'Crashes',
            perHundredHours: 'per 100 h',
            serverRate: "The server's",
            rate: (rate: string) => `${rate} per 100 h`,
            crashesSeen: 'Crashes seen',
            unknown: 'n/a',
            activity: {
                title: 'Activity',
                meta: 'Play time per day, last 90 days',
                summary: (days: number, total: string) =>
                    days === 0
                        ? 'No play time in the last 90 days.'
                        : `Played on ${count(days, { one: 'day', other: 'days' })} of the last 90, ${total} in all.`,
                today: (time: string) => `Today, so far: ${time}.`,
                tooltip: (time: string) => `${time} played`,
                todaySoFar: 'today, so far',
            },
            names: {
                title: 'Names',
                caption: 'Names this player used, with when they were first and last seen',
                name: 'Name',
                firstSeen: 'First seen',
                lastSeen: 'Last seen',
            },
            labels: {
                title: 'Labels',
                meta: "From the server's resources",
                caption:
                    "Labels the server's resources gave this player, with when they were first and last given",
                label: 'Label',
                by: (resource: string) => `Given by ${resource}`,
                firstSeen: 'First given',
                lastSeen: 'Last given',
            },
            drops: {
                title: 'Disconnections',
                crashes: 'Crashes',
                timeouts: 'Timeouts',
                kicks: 'Kicks',
                lifetime: 'Over every session Observer saw',
                caption: 'Their last disconnections, latest first',
                when: 'When',
                what: 'What',
                length: 'Session',
                by: 'by',
                empty: 'No disconnection is kept for this player.',
                categories: {
                    quit: 'Quit',
                    kick: 'Kicked',
                    timeout: 'Timed out',
                    crash: 'Crashed',
                    security: 'Security',
                    serverStop: 'Server stopped',
                    serverCrash: 'Server crashed',
                    unknown: 'Unknown',
                } satisfies Record<DropCategory, string>,
                kinds: {
                    exit: 'left the game',
                    disconnect: 'disconnected',
                    otherServer: 'joined another server',
                    reconnect: 'reconnected',
                    editor: 'opened the Rockstar Editor',
                    reload: 'reloaded the game',
                    quitMessage: 'quit with a message',
                    resource: 'by a resource',
                    connection: 'connection lost',
                    pendingCommands: 'too many commands waiting',
                    missedFrames: 'missed frames',
                    replaced: 'replaced by a new connection',
                    stateBagRate: 'too many state bag changes',
                    netEventRate: 'too many net events',
                    latentNetEventRate: 'too many latent net events',
                    commandRate: 'too many commands',
                    netGameEventRate: 'too many game events',
                    serverInitiated: 'refused by the server',
                    stop: 'stopped',
                    restart: 'restarted',
                    scheduled: 'scheduled restart',
                    shutdown: 'Observer stopped',
                    crashLoop: 'crash loop',
                    console: 'quit in the console',
                    crash: 'crash',
                    hang: 'stopped responding',
                    lost: 'lost when Observer stopped',
                    missed: 'missed',
                    other: 'other',
                } satisfies Record<DropKind, string>,
            },
            identifiers: {
                title: 'Identifiers',
                caption: 'Identifiers this player showed besides the licence',
                kind: 'Kind',
                value: 'Value',
                firstSeen: 'First seen',
                lastSeen: 'Last seen',
                seen: 'Seen',
                times: (times: number) => count(times, { one: 'time', other: 'times' }),
                kinds: {
                    license2: 'Licence 2',
                    steam: 'Steam',
                    discord: 'Discord',
                    fivem: 'Cfx.re',
                    xbl: 'Xbox Live',
                    live: 'Microsoft',
                    token: 'Hardware token',
                    ip: 'Address',
                } satisfies Record<IdentifierKind, string>,
                copy: (kind: string, value: string) => `Copy the ${kind} identifier ${value}`,
                sameAddress: (others: number) =>
                    others === 0
                        ? 'An address no other licence used'
                        : `Same address as ${count(others, { one: 'other licence', other: 'other licences' })}`,
                sharedWith: (others: number) =>
                    `Shared with ${count(others, { one: 'other licence', other: 'other licences' })}`,
                imported: 'Imported',
                importedHint: 'From txAdmin, not seen by Observer since.',
                empty: 'No identifier besides the licence.',
            },
            linked: {
                title: 'Linked licences',
                caption: 'Other licences that share an identifier with this one, directly or through another',
                player: 'Player',
                through: 'Linked through',
                link: 'Link',
                strong: 'Strong',
                weak: 'Weak',
                strength: (strength: string) => `· ${strength}`,
                direct: 'Shares an identifier',
                indirect: 'Through another licence',
                empty: 'No other licence shares an identifier with this one.',
                note: 'A strong link goes through an identifier Observer saw itself, shown by 3 licences at most. A weak one goes through an address, an identifier many licences show, or one only imported from txAdmin.',
            },
            forget: {
                button: 'Forget this player…',
                title: (name: string) =>
                    name === '' ? 'Forget this player, who has no name?' : `Forget ${name}?`,
                lead: 'For an erasure request. Observer deletes, now and for good:',
                goes: [
                    'their profile and play time, day by day',
                    'the names they used',
                    'the identifiers no other licence holds; those another licence shares stay with it',
                    'the texts of their sessions: crash and kick reasons',
                ],
                stays: 'The statistics keep their sessions as counts, with nothing that names them.',
                backups:
                    'A licence forgotten stays forgotten: restoring a daily, pre-migration or manual backup made before now does not bring it back, and neither does an import from txAdmin. If they join again, they start a new profile.',
                confirm: (code: string) => `Type ${code} to confirm`,
                submit: 'Forget the player',
            },
        },
        data: {
            profileDays: 'Profiles',
            ranges: {
                linkDays: "Days after each was last seen, from 30 up to the profiles' retention.",
                addressDays: "Days, from 7 up to the identifiers' retention.",
                dayDays: "Days, from 30 up to the profiles' retention.",
                profileDays:
                    'Days after the last visit, 365 or more. Everything that hangs on a profile goes with it.',
            },
            outOfRange: (range: string) => `Out of range. ${range}`,
            keepForGood: 'Keep profiles for good',
            keepForGoodHint: 'A profile and its play time stay until the player is forgotten on request.',
            discarded: 'Changes discarded.',
            saved: 'Retention saved. What it no longer keeps goes at the next daily upkeep.',
            loading: 'Reading the retention',
            failed: 'The retention could not be read.',
            path: 'Players database',
            pathHint: 'The full path on this host of <txData>/<profile>/data/playersDB.json.',
            start: 'Import',
            started: 'The file was read and checked whole. Its players are being written.',
            running: 'An import is running already: wait for it to end.',
            progress: 'Import progress',
            writing: (written: number, read: number) =>
                `Writing ${formatNumber('en', written)} of ${count(read, { one: 'player', other: 'players' })}`,
            finished: (at: string, imported: number, updated: number, forgotten: number, invalid: number) =>
                `Imported ${at}: ${count(imported, { one: 'new profile', other: 'new profiles' })}, ${formatNumber('en', updated)} updated, ${formatNumber('en', forgotten)} skipped as forgotten, ${formatNumber('en', invalid)} without a valid licence.`,
            stopped: (at: string, written: number, read: number) =>
                `The import of ${at} stopped after ${formatNumber('en', written)} of ${count(read, { one: 'player', other: 'players' })}. Import the file again to finish: what was written stays.`,
            bans: "Import txAdmin's bans too",
            bansHint:
                "After the players. Ended and lifted bans come in as well, for each player's history, and each keeps the ID txAdmin gave it, which banned players quote. A ban imported already is left as it is.",
            bansScope: 'Where they hold',
            bansEvery: 'The bans hold on every server.',
            bansThis: (server: string) => `The bans hold on ${server} alone.`,
            writingBans: (written: number, read: number) =>
                `Writing ${formatNumber('en', written)} of ${count(read, { one: 'ban', other: 'bans' })}`,
            stoppedBans: (at: string, written: number, read: number) =>
                `The import of ${at} wrote its players, then stopped after ${formatNumber('en', written)} of ${count(read, { one: 'ban', other: 'bans' })}. Import the file again to finish: what was written stays, and a ban imported already is left as it is.`,
            bansFinished: (imported: number, known: number, invalid: number) =>
                `Bans: ${count(imported, { one: 'new ban', other: 'new bans' })}, ${formatNumber('en', known)} imported already, ${formatNumber('en', invalid)} unreadable.`,
        },
    },
    map: {
        title: 'Live map',
        gloss: 'Where the connected players are, as the server sees them.',
        players: (value: number) => count(value, { one: 'player', other: 'players' }),
        placed: (placed: number, waiting: number) =>
            waiting === 0
                ? `${formatNumber('en', placed)} placed`
                : `${formatNumber('en', placed)} placed · ${formatNumber('en', waiting)} waiting for their first position`,
        legend: 'Colours by play time',
        tiers: {
            new: 'New',
            regular: 'Regular',
            veteran: 'Veteran',
            unconfirmed: 'Not confirmed yet',
        },
        tierRange: {
            new: (hours: number) => `under ${formatNumber('en', hours)} h`,
            regular: (from: number, to: number) => `${formatNumber('en', from)}–${formatNumber('en', to)} h`,
            veteran: (hours: number) => `${formatNumber('en', hours)} h and more`,
        },
        find: 'Find a player on the map',
        findHint: 'Name or ID',
        noMatch: 'No player on the map matches.',
        names: 'Names',
        trails: 'Trails, 5 min',
        style: 'Map style',
        styles: { atlas: 'Atlas', satellite: 'Satellite', roads: 'Roads' },
        list: 'On the map',
        nobody: 'Nobody is on the map.',
        listHint:
            'A click centres the map on a player; Follow keeps it there. Trails are the places this page saw since it opened: Observer stores no position.',
        area: 'Live map',
        keys: 'With the map focused, the arrow keys move it, by a larger step with Shift; + and − zoom in and out; 0 or Home shows the whole map.',
        cutting: 'Cutting the map image into tiles…',
        follow: 'Follow',
        following: 'Following',
        zoom: 'Zoom',
        zoomIn: 'Zoom in',
        zoomOut: 'Zoom out',
        fit: 'Show every player',
        selected: 'Selected player',
        close: 'Close',
        playTime: 'Play time',
        session: 'This session',
        ping: 'Ping',
        position: 'Position',
        profile: 'Profile',
        ban: 'Ban…',
        dot: (name: string, tier: string, playTime: string | null) =>
            playTime === null ? `${name}, ${tier}` : `${name}, ${tier}, ${playTime}`,
        unnamed: (netId: number) => `Player #${netId}`,
        every: (seconds: number) =>
            `Positions every ${count(seconds, { one: 'second', other: 'seconds' })}, sent only while someone has this page open.`,
        updated: (ago: string) => `Updated ${ago} ago`,
        waitingFirst: 'Waiting for the first positions…',
        tilesUnsent: "Rockstar's servers did not send the map: the grid shows game coordinates.",
        retry: 'Try again',
        credit: 'Map © Rockstar Games, loaded from its servers',
        noImage: 'No map image yet: the grid shows game coordinates.',
        notCalibrated: 'The map image is not placed in the game yet: the grid shows game coordinates.',
        addImage: 'Add one in Settings',
        placeImage: 'Place it in Settings',
        noOneSync:
            'Positions need OneSync, which this server does not run. Turn it on in the launch settings.',
        stopped: 'The server is not running: no one is on the map.',
        scale: (metres: string) => `${metres} m`,
        unknownPing: 'unknown',
        entities: {
            layer: 'Entities',
            shown: 'Entities shown',
            list: 'List',
            every: (seconds: number) =>
                `Entities every ${count(seconds, { one: 'second', other: 'seconds' })}`,
            waiting: 'Waiting for the server to list its entities…',
            cells: 'Too many entities here to draw each one: the map counts them by square. Zoom in to see them.',
            noOneSync: 'Entities need OneSync, which this server does not run.',
            otherGame: 'Only GTA V servers list their entities.',
            failed: 'The entities could not be read.',
            selected: 'Selected entity',
            script: 'Script',
            bucket: (value: number) => `Bucket ${formatNumber('en', value)}`,
            inList: 'In the list',
            copyPosition: 'Copy the position',
            gone: 'This entity is no longer on the server.',
            delete: 'Delete',
        },
    },
    entities: {
        title: 'Entities',
        gloss: 'The vehicles, peds and objects the server holds.',
        list: 'Entities',
        count: (value: number) => count(value, { one: 'entity', other: 'entities' }),
        playerPeds: (value: number) =>
            `and ${count(value, { one: "player's own ped", other: "players' own peds" })}, never listed`,
        filter: 'Type',
        filters: { all: 'All', vehicle: 'Vehicles', ped: 'Peds', object: 'Objects' } satisfies Record<
            EntityKind | 'all',
            string
        >,
        search: 'Search',
        searchHint: 'Net id, model, resource or owner',
        searchHintNoOwner: 'Net id, model or resource',
        submit: 'Search',
        class: 'Class',
        createdBy: 'Created by',
        owner: 'Owner',
        bucket: 'Bucket',
        any: 'Any',
        anyResource: 'Any resource',
        noResource: 'No resource',
        anyone: 'Anyone',
        noOwner: 'No owner',
        someOwner: 'A player',
        player: (netId: number, name: string | null) => (name === null ? `#${netId}` : `#${netId} ${name}`),
        mostCommon: 'Most common',
        modelCount: (model: string, value: number) => `${model} ×${formatNumber('en', value)}`,
        showModel: (model: string) => `Show the entities of model ${model}`,
        clear: 'Clear the filters',
        caption: 'The entities the filters keep',
        columns: {
            kind: 'Type',
            model: 'Model',
            resource: 'Created by',
            owner: 'Owner',
            position: 'Position',
        },
        actions: 'Actions',
        // A vehicle reads as its class, as `GetVehicleType` tells them apart.
        classes: {
            car: 'Car',
            bike: 'Bike',
            boat: 'Boat',
            helicopter: 'Helicopter',
            plane: 'Plane',
            submarine: 'Submarine',
            trailer: 'Trailer',
            train: 'Train',
            other: 'Vehicle',
        } satisfies Record<VehicleClass, string>,
        kindNames: { vehicle: 'Vehicle', ped: 'Ped', object: 'Object' } satisfies Record<EntityKind, string>,
        netId: (value: number) => `#${value}`,
        lookingUp: 'Looking it up',
        playerInside: 'Player inside',
        bucketOf: (value: number) => `bucket ${formatNumber('en', value)}`,
        /** An entity said whole, for what acts on it: `Car 0x3C4E2113, #1042`. */
        named: (kind: string, model: string, netId: number) => `${kind} ${model}, #${netId}`,
        select: (entity: string) => `Select ${entity}`,
        selectPage: 'Select the entities of this page',
        never: {
            occupied: 'A player sits inside: it is never deleted',
            train: 'A train is never deleted',
        },
        showOnMap: (entity: string) => `Show ${entity} on the map`,
        deleteOne: (entity: string) => `Delete ${entity}`,
        selected: (value: number) => `${formatNumber('en', value)} selected`,
        atMost: (value: number) => `${formatNumber('en', value)} at most`,
        clearSelection: 'Clear',
        deleteSelected: (value: number) => `Delete ${formatNumber('en', value)}`,
        listed: (ago: string, seconds: number) =>
            `Listed ${ago} ago, every ${count(seconds, { one: 'second', other: 'seconds' })} while this page is open`,
        waiting: 'Waiting for the server to list its entities…',
        cost: 'What the last sweep cost',
        costOf: (work: string, frames: number) =>
            `The last sweep took ${work} of the server's main thread, over ${count(frames, { one: 'frame', other: 'frames' })}.`,
        range: (from: number, to: number, of: number) =>
            `${formatNumber('en', from)}–${formatNumber('en', to)} of ${formatNumber('en', of)}`,
        previous: 'Previous',
        next: 'Next',
        loading: 'Loading the entities…',
        failed: 'The entities could not be read.',
        noMatch: 'No entity matches these filters.',
        none: 'The server holds no entity right now.',
        stale: (age: string) =>
            `This list is ${age} old: the server stopped answering. Nothing can be deleted from it until a new one comes.`,
        spaced: (seconds: number) =>
            `Listing its entities costs this server more than it should: it now lists them every ${count(seconds, { one: 'second', other: 'seconds' })}.`,
        truncated: (value: number) =>
            `The last sweep stopped after ${count(value, { one: 'entity', other: 'entities' })} to spare the server. The list is partial; the counts are whole.`,
        unavailable: {
            onesync: {
                title: 'Entities need OneSync',
                body: "Without OneSync the server does not know its entities, so there is nothing to list. It is one of the server's",
                link: 'launch settings',
            },
            game: {
                title: 'Only GTA V servers are read',
                body: 'This server runs another game, whose entities Observer does not list.',
            },
        },
        stopped: {
            title: 'The server is not running',
            body: 'Its entities are listed while FXServer runs and this page is open.',
        },
        deleted: (deleted: number, asked: number) =>
            deleted === asked
                ? `Deleted ${count(asked, { one: 'entity', other: 'entities' })}.`
                : `Deleted ${formatNumber('en', deleted)} of ${count(asked, { one: 'entity', other: 'entities' })}.`,
        dialog: {
            title: (value: number) => `Delete ${count(value, { one: 'entity', other: 'entities' })}?`,
            titleOne: (kind: string) => `Delete this ${kind.toLowerCase()}?`,
            body: 'This cannot be undone. Players near them see them vanish, and a script that still uses one may fail.',
            bodyOne:
                'This cannot be undone. Players near it see it vanish, and a script that still uses it may fail.',
            times: (value: number) => `×${formatNumber('en', value)}`,
            more: (value: number) =>
                `and ${count(value, { one: 'other', other: 'others' })}, in smaller groups`,
            scripted: (value: number) =>
                `${formatNumber('en', value)} ${plural('en', value, { one: 'was', other: 'were' })} created by a script.`,
            scriptedWhy: 'A garage, a job or a persistence resource may still expect them.',
            owned: (value: number) =>
                `${formatNumber('en', value)} ${plural('en', value, { one: 'is', other: 'are' })} simulated by a connected player's game.`,
            createdBy: (resource: string) => `It was created by ${resource}`,
            createdByWhy: ', which may still expect it.',
            ownedOne: "A connected player's game simulates it.",
            word: 'DELETE',
            type: (word: string, value: number) =>
                `Type ${word} to delete ${count(value, { one: 'entity', other: 'entities' })}`,
            confirm: (value: number) => `Delete ${formatNumber('en', value)}`,
            confirmOne: 'Delete',
        },
        kinds: { vehicle: 'vehicle', ped: 'ped', object: 'object' } satisfies Record<EntityKind, string>,
        /** A group of entities of one model: `8 × 0xB779A091 vehicle (qb-garages)`. */
        group: (value: number, model: string, kind: string, resource: string | null) =>
            `${formatNumber('en', value)} × ${model} ${kind}${resource === null ? '' : ` (${resource})`}`,
        // What became of the entities a deletion did not delete, each said of how many.
        notDeleted: {
            unconfirmed: (value: number) =>
                `${formatNumber('en', value)} ${plural('en', value, { one: 'is still there', other: 'are still there' })}`,
            unanswered: (value: number) => `the server did not answer for ${formatNumber('en', value)}`,
            gone: (value: number) =>
                `${formatNumber('en', value)} ${plural('en', value, { one: 'was already gone', other: 'were already gone' })}`,
            changed: (value: number) =>
                `${formatNumber('en', value)} ${plural('en', value, { one: 'was no longer the entity listed', other: 'were no longer the entities listed' })}`,
            player: (value: number) =>
                `${formatNumber('en', value)} ${plural('en', value, { one: "is a player's own ped", other: "are players' own peds" })}`,
            occupied: (value: number) => `${formatNumber('en', value)} had a player inside`,
            train: (value: number) =>
                `${formatNumber('en', value)} ${plural('en', value, { one: 'is a train', other: 'are trains' })}`,
            late: (value: number) => `the server read the request too late for ${formatNumber('en', value)}`,
            error: (value: number) => `${formatNumber('en', value)} failed`,
        } satisfies Record<Exclude<EntityOutcome, 'deleted'>, (value: number) => string>,
    },
    allowlist: {
        title: 'Allowlist',
        gloss: 'Who gets in.',
        on: 'On · approved players only',
        off: 'Off · everyone gets in',
        offNotice:
            'The allowlist is off: every player gets in, bans aside. Approve players here first, then turn it on in its settings.',
        openSettings: 'Open the settings',
        approveLicence: 'Approve a licence',
        search: 'Search',
        searchHint: 'A request ID, a name, a note or a licence: both lists follow.',
        submit: 'Search',
        clear: 'Clear',
        today: 'today',
        ago: (span: string) => `${span} ago`,
        requests: {
            title: 'Requests',
            waiting: (value: number) => `${formatNumber('en', value)} waiting`,
            caption: 'Requests waiting for an answer, latest try first',
            player: 'Player',
            code: 'Request ID',
            firstAsked: 'First asked',
            lastTry: 'Last try',
            answer: 'Answer',
            tries: (value: number) => count(value, { one: 'try', other: 'tries' }),
            noName: 'No name',
            copyCode: 'Copy request ID',
            approve: 'Approve',
            deny: 'Deny',
            approveOf: (who: string) => `Approve ${who}`,
            denyOf: (who: string) => `Deny ${who}`,
            denyAll: 'Deny all',
            emptyOff:
                'No request. With the allowlist on, a player who is not approved is refused, and what they asked shows here.',
            emptyOn:
                'No request waits. A player who is not approved is refused, and what they asked shows here.',
            noMatch: 'No request matches this search.',
            loading: 'Loading the requests',
            failed: 'The requests could not be read.',
            kept: 'A request waits until someone answers it. A denied player can ask again, and gets a new ID.',
            shown: (value: number) => `${formatNumber('en', value)} shown`,
            allShown: (value: number) => `All ${formatNumber('en', value)} shown`,
            loadMore: 'Load more',
        },
        approved: {
            title: 'Approved',
            players: (value: number) => count(value, { one: 'player', other: 'players' }),
            caption: 'Approved players, latest first',
            player: 'Player',
            by: 'Approved by',
            when: 'When',
            fromRequest: (code: string) => `request ${code}`,
            ahead: 'ahead of a first visit',
            noName: 'No name yet',
            remove: 'Remove',
            removeOf: (who: string) => `Remove ${who}`,
            empty: 'No one is approved. Approve a request, or a licence with the button above.',
            noMatch: 'No approved player matches this search.',
            loading: 'Loading the approved players',
            failed: 'The approved players could not be read.',
            kept: 'An approved player gets in until they are removed. Bans come first.',
            shownOf: (value: number, total: number) =>
                `${formatNumber('en', value)} of ${formatNumber('en', total)} shown`,
            allShown: (value: number) => `All ${formatNumber('en', value)} shown`,
            loadMore: 'Load more',
        },
        approvedNotice: (who: string) => `${who} is approved: they get in from their next connection.`,
        deniedNotice: (who: string) => `The request of ${who} is denied. They can ask again, under a new ID.`,
        deniedAllNotice: (value: number) => `${count(value, { one: 'request', other: 'requests' })} denied.`,
        licenceNotice: 'Licence approved: its player gets in from their next connection.',
        removedNotice: (who: string) =>
            `${who} is removed: the server refuses them from their next connection.`,
        dialog: {
            title: 'Approve a licence',
            lead: 'The player gets in from their next connection, without asking first.',
            licence: 'Licence',
            licenceHint:
                "license: and 40 hex digits, as a player's profile shows it. The 40 digits alone work too.",
            licenceWrong: 'Give license: and its 40 hex digits, or the 40 digits alone.',
            note: 'Name or note',
            noteHint: 'Who it is, for the staff. Their FiveM name shows with it once they have joined.',
            noteTooLong: (max: number) => `${formatNumber('en', max)} characters at most.`,
            submit: 'Approve',
        },
        denyAllDialog: {
            title: (value: number) => `Deny ${count(value, { one: 'request', other: 'requests' })}?`,
            lead: 'Each of these players can ask again, and gets a new ID. A request made since this list was read stays.',
            submit: 'Deny all',
        },
        removeDialog: {
            title: (who: string) => `Remove ${who} from the allowlist?`,
            lead: 'The server refuses them from their next connection. If they are connected, they stay until they leave.',
            submit: 'Remove',
        },
    },
    maintenance: {
        button: 'Maintenance',
        on: 'Maintenance mode is on',
        since: (when: string, by: string) => `since ${when}, by ${by}.`,
        refused: (passes: number) =>
            passes === 0
                ? 'Players are refused, and no one is on the list of those who still get in.'
                : `Players are refused; ${count(passes, { one: 'person still gets', other: 'people still get' })} in.`,
        end: 'End maintenance',
        endFailed: 'Maintenance could not be ended.',
        dialog: {
            title: 'Turn maintenance on?',
            lead: (passes: number) =>
                passes === 0
                    ? 'The server refuses every player who connects: no one is on the maintenance list. It stays so through restarts of FXServer and of Observer, until someone ends it.'
                    : `The server refuses every player who connects, but the ${count(passes, { one: 'person', other: 'people' })} on the maintenance list. It stays so through restarts of FXServer and of Observer, until someone ends it.`,
            preview: 'What a refused player reads',
            previewFailed: 'The maintenance message could not be read.',
            listed: (name: string) => `In FiveM's server list, the server takes the name “${name}”.`,
            connected: 'The players connected now stay until they leave.',
            change: 'Change the message or the list',
            submit: 'Turn maintenance on',
        },
    },
    bans: {
        title: 'Bans',
        gloss: 'Who the server refuses, and why.',
        banIdentifiers: 'Ban identifiers',
        list: 'Bans',
        filter: 'Show',
        filters: {
            active: 'Active',
            ended: 'Ended',
            lifted: 'Lifted',
            all: 'All',
        } satisfies Record<BanFilter, string>,
        states: {
            active: 'Active',
            ended: 'Ended',
            lifted: 'Lifted',
        } satisfies Record<BanState, string>,
        search: 'Search',
        searchHint: 'A name, a licence, words of a reason, or a ban ID.',
        searchHintIdentifiers: 'A name, a licence or another identifier, words of a reason, or a ban ID.',
        submit: 'Search',
        clear: 'Clear',
        caption: (filter: string) => `Bans: ${filter.toLowerCase()}, latest first`,
        player: 'Player',
        reason: 'Reason',
        ends: 'Ends',
        lifted: 'Lifted',
        by: 'By',
        code: 'Ban ID',
        noProfile: 'No profile',
        fromHub: 'From the hub, which alone lifts or changes it',
        fromTxadmin: (by: string) => `${by} (txAdmin)`,
        scopeEvery: 'On every server',
        scopeOnly: (server: string) => `On ${server} only`,
        held: (identifiers: number, tokens: number) =>
            `${count(identifiers, { one: 'identifier', other: 'identifiers' })} and the licence, ${count(tokens, { one: 'token', other: 'tokens' })}`,
        heldTyped: (identifiers: number, tokens: number) =>
            `${count(identifiers, { one: 'identifier', other: 'identifiers' })}, ${count(tokens, { one: 'token', other: 'tokens' })}`,
        permanent: 'Permanent',
        endsIn: (left: string) => `in ${left}`,
        endedAt: 'Ended',
        liftedBy: (by: string) => `by ${by}`,
        refused: (times: number) =>
            times === 0 ? 'Never refused anyone' : `Refused ${count(times, { one: 'time', other: 'times' })}`,
        empty: {
            active: 'No one is banned. Ban a player from their profile, or ban identifiers with the button above.',
            ended: 'No ban has run out yet.',
            lifted: 'No ban was lifted.',
            all: 'No ban yet. Ban a player from their profile, or ban identifiers with the button above.',
        } satisfies Record<BanFilter, string>,
        noMatch: 'No ban matches this search.',
        loading: 'Loading the bans',
        failed: 'The bans could not be read.',
        shown: (value: number) => `${formatNumber('en', value)} shown`,
        allShown: (value: number) => count(value, { one: 'ban', other: 'bans' }),
        loadMore: 'Show more',
        kept: 'Ended and lifted bans stay in the list, with who lifted them and why.',
        actions: (code: string) => `Actions for ban ${code}`,
        openProfile: 'Open profile',
        copyCode: 'Copy ban ID',
        actionsHead: 'Actions',
        edit: 'Edit ban…',
        lift: 'Lift ban…',
        edits: {
            summary: (times: number, by: string) =>
                times === 1
                    ? `Edited by ${by}`
                    : `Edited ${count(times, { one: 'time', other: 'times' })}, last by ${by}`,
            by: (by: string, when: string) => `${by} · ${when}`,
            reason: (before: string) => `Reason before: ${before}`,
            ends: (before: string, after: string) => `End: ${before} → ${after}`,
            forGood: 'never',
        },
        dialog: {
            titlePlayer: (name: string) => `Ban ${name}`,
            titleIdentifiers: 'Ban identifiers',
            licence: (licence: string, online: boolean) => (online ? `${licence} · connected now` : licence),
            template: 'Template',
            noTemplate: 'None',
            templateOption: (reason: string, length: string) => `${reason} · ${length}`,
            templateHint: 'Fills in the length and the reason, which you can still change.',
            length: 'How long',
            lengths: {
                hour: '1 hour',
                day: '1 day',
                threeDays: '3 days',
                week: '1 week',
                month: '1 month',
                permanent: 'Permanent',
                other: 'Other',
            },
            amount: 'Length',
            units: { minutes: 'Minutes', hours: 'Hours', days: 'Days' },
            unit: 'Unit',
            ends: (when: string, zone: string) => `Ends ${when}, ${zone}.`,
            never: 'Never ends: lift it by hand to let them back in.',
            outOfRange: 'A ban lasts from one minute to ten years, or for good.',
            reason: 'Reason',
            reasonHint: 'The player reads it when the server refuses them.',
            reasonMissing: 'Say why: the player reads it.',
            counter: (used: number, max: number) =>
                `${formatNumber('en', used)} / ${formatNumber('en', max)}`,
            holds: 'What the ban holds',
            holdsProfile:
                "The licence, and every other identifier and hardware token this player's profile links to. A second account that shares the tokens is refused too.",
            identifiers: 'Identifiers',
            identifiersHint:
                'One a line: license:…, license2:…, discord:…, steam:…, fivem:…, xbl:…, live:…, or a hardware token. Addresses are never banned.',
            identifiersMissing: 'Give at least one identifier.',
            online: (name: string) =>
                `${name} is connected: the server drops them at once, with the refusal message.`,
            scope: 'Where it holds',
            scopes: { everyServer: 'Every server', thisServer: 'This server' },
            scopeEvery: 'Refused on every server Observer runs, servers added later included.',
            scopeThis: (server: string) => `Refused on ${server} only: the other servers let them in.`,
            submit: (length: string) => `Ban for ${length}`,
            submitPermanent: 'Ban for good',
            submitNoLength: 'Ban',
        },
        banned: (code: string) => `Banned. The ban ID is ${code}.`,
        editedNotice: (code: string) => `Ban ${code} edited.`,
        liftedNotice: (code: string) => `Ban ${code} lifted.`,
        editDialog: {
            title: (name: string) => `Edit ${name}'s ban`,
            titleCode: (code: string) => `Edit ban ${code}`,
            ends: 'Ends',
            keep: 'As it is',
            stillEnds: (when: string, zone: string) => `Still ends ${when}, ${zone}.`,
            stillNever: 'Still never ends.',
            endsNow: (when: string, zone: string, before: string | null) =>
                before === null
                    ? `Counted from now: ends ${when}, ${zone}. It never ended before.`
                    : `Counted from now: ends ${when}, ${zone}, instead of ${before}.`,
            neverNow: (before: string) =>
                `Never ends, instead of ${before}: lift it by hand to let them back in.`,
            unchanged: 'Nothing to save: change the reason or the end.',
            everyServer: 'This ban holds on every server: the change applies on all of them.',
            submit: 'Save changes',
        },
        liftDialog: {
            title: (name: string) => `Lift ${name}'s ban?`,
            titleCode: (code: string) => `Lift ban ${code}?`,
            lead: 'They can connect again at once. The ban stays in the list as lifted, with your name.',
            why: 'Why',
            whyHint: 'Kept with the ban and in the audit log.',
            everyServer: 'This ban holds on every server: lifting it lets them in on all of them.',
            submit: 'Lift ban',
        },
        profile: {
            ban: 'Ban…',
            banned: 'Banned',
            title: 'Bans',
            meta: (all: number, active: number) =>
                `${formatNumber('en', all)}, ${active === 0 ? 'none active' : `${formatNumber('en', active)} active`}`,
            until: (when: string, left: string) => `Refused at every connection until ${when}, in ${left}.`,
            forGood: 'Refused at every connection, for good.',
            madeBy: (by: string, when: string, code: string) => `Banned by ${by} on ${when} · ban ${code}`,
            length: 'Length',
            state: 'State',
        },
        /** A ban's length in its largest whole unit: `7 days`, `90 minutes`. */
        lengthOf: (minutes: number | null) => {
            if (minutes === null) {
                return 'Permanent';
            }
            if (minutes % (24 * 60) === 0) {
                return count(minutes / (24 * 60), { one: 'day', other: 'days' });
            }
            if (minutes % 60 === 0) {
                return count(minutes / 60, { one: 'hour', other: 'hours' });
            }
            return count(minutes, { one: 'minute', other: 'minutes' });
        },
    },
    views: {
        watch: 'Watch',
        watchName: (name: string) => `Watch what ${name} sees`,
        title: (name: string) => `${name}'s view`,
        close: 'Close',
        fullscreen: 'Full screen',
        picture: (name: string) => `What ${name} sees, live`,
        states: {
            connecting: 'Connecting',
            asking: "Waiting for the player's game",
            live: 'Live',
            stalled: 'Paused',
            ended: 'Ended',
        },
        askingHint: 'Their game starts sending its view within a few seconds.',
        stalledHint:
            "Nothing came from the player's game for a few seconds: a loading screen, the pause menu, or a game that stopped answering.",
        facts: {
            picture: 'Picture',
            frameRate: 'Frame rate',
            dataRate: 'Data rate',
            watching: 'Watching',
            endsAt: 'Ends at the latest',
        },
        size: (width: number, height: number) =>
            `${formatNumber('en', width)} × ${formatNumber('en', height)}`,
        frameRate: (fps: number) => `${formatNumber('en', fps)} fps`,
        watching: (viewers: number) =>
            count(viewers, { one: 'member of the staff', other: 'members of the staff' }),
        unknown: '—',
        privacy: (name: string) =>
            `${name} is not told and sees nothing on screen. Their game encodes this view, which can cost them a few frames per second. No sound is sent.`,
        ended: {
            left: (name: string) => `${name} left the server.`,
            serverStopped: () => 'FXServer stopped or restarted.',
            timeUp: () => 'A view lasts 30 minutes at most. Watch again to start a new one.',
            unsupported: (name: string) =>
                `${name}'s game cannot encode video: its browser lacks the encoder, or WebGL, or the game's picture.`,
            captureFailed: (name: string) => `${name}'s game reported an error while it captured.`,
            noAnswer: (name: string) =>
                `${name}'s game sent nothing. The view's resource may not have reached it: it starts with the server.`,
            off: () => 'The owner turned the player views off.',
            forbidden: () => 'Your account may no longer watch players.',
        } satisfies Record<PlayerViewEnd, (name: string) => string>,
        lost: 'The connection to Observer was lost.',
        browser:
            'This browser cannot show the view: it lacks WebCodecs. A recent Chrome, Edge, Firefox or Safari has them.',
        watchedBy: (names: string[]) => `Watched now by ${list(names)}.`,
    },
    moderation: {
        actions: (name: string) => `Actions for ${name}`,
        openProfile: 'Open profile',
        kick: 'Kick…',
        message: 'Message…',
        more: 'More server actions',
        counter: (used: number, max: number) => `${formatNumber('en', used)} / ${formatNumber('en', max)}`,
        player: (id: number, licence: string | null) =>
            licence === null ? `Server ID ${id}` : `Server ID ${id} · ${licence}`,
        raised: (event: string) =>
            `Observer shows players nothing of it: it raises ${event}, and your server's resources show it. Without one that handles it, nobody reads it.`,
        kickDialog: {
            title: (name: string) => `Kick ${name}`,
            reason: 'Reason',
            reasonHint: 'The player reads it in the kick message, and can connect again at once.',
            reasonMissing: 'Say why: the player reads it.',
            submit: 'Kick',
            done: (name: string) => `The server was told to kick ${name}.`,
        },
        kickAll: {
            menu: 'Kick everyone…',
            title: 'Kick everyone?',
            lead: (players: number) =>
                players === 0
                    ? 'No player is connected.'
                    : `${count(players, { one: 'player is', other: 'players are' })} connected. Each one is dropped with the kick message, and can connect again at once.`,
            reason: 'Reason',
            reasonHint: 'Every player reads it in the kick message.',
            reasonMissing: 'Say why: every player reads it.',
            submit: 'Kick everyone',
            done: (players: number) =>
                players === 0
                    ? 'Nobody was connected.'
                    : `The server was told to kick the ${count(players, { one: 'player', other: 'players' })} connected.`,
        },
        announce: {
            menu: 'Send an announcement…',
            title: 'Send an announcement',
            text: 'Announcement',
            missing: 'Write the announcement.',
            submit: 'Send',
            done: 'The announcement was sent to the server.',
        },
        messageDialog: {
            title: (name: string) => `Message ${name}`,
            text: 'Message',
            missing: 'Write the message.',
            submit: 'Send',
            done: (name: string) => `The message for ${name} was sent to the server.`,
        },
    },
    crashKnowledge: {
        title: 'Crash knowledge',
        gloss: 'What the staff found out about each crash.',
        open: 'Crash knowledge',
        loading: 'Reading the crash knowledge',
        failed: 'The crash knowledge could not be read.',
        off: 'Crash knowledge is off. The owner turns it on under Settings, Features.',
        offOwner: 'Crash knowledge is off.',
        turnOn: 'Turn it on',
        search: 'Search the explanations',
        searchHint: 'A title, a cause, a fix, a module, a code name or a resource.',
        noMatch: 'No explanation matches this search.',
        empty: 'No explanation yet. Write one from a crash signature in Statistics › Stability, or import a file another server shared.',
        emptyReader:
            'No explanation yet. The staff writes them from the crash signatures in Statistics › Stability.',
        count: (notes: number) => count(notes, { one: 'explanation', other: 'explanations' }),
        coverageTitle: 'Crashes explained',
        coverageCounts: (explained: number, crashes: number, range: string) =>
            `Over ${range}, ${explained} of ${count(crashes, { one: 'crash', other: 'crashes' })} have an explanation.`,
        coverageNone: 'No crash over this range.',
        coverageOff: 'Player drops are off: which crashes the base explains is not known.',
        explainedMeta: (share: string) => `${share} explained`,
        write: 'New explanation',
        explain: 'Explain this crash',
        explained: 'Explained',
        read: (title: string) => `Read the explanation: ${title}`,
        readShort: 'Read',
        more: (others: number) => `and ${count(others, { one: 'other', other: 'others' })}`,
        import: 'Import a file',
        export: 'Export',
        exportHint:
            'Downloads this server’s explanations as a file, without what the staff found on players’ crashes.',
        exportFailed: 'The file could not be downloaded.',
        edit: 'Edit',
        delete: 'Delete',
        origins: {
            shipped: 'Shipped with Observer',
            server: 'Written here',
            imported: 'Imported',
        } satisfies Record<CrashNoteOrigin, string>,
        confidences: { suspected: 'Suspected', likely: 'Likely', confirmed: 'Confirmed' } satisfies Record<
            CrashConfidence,
            string
        >,
        confidenceHint: {
            suspected: 'A guess worth checking.',
            likely: 'Seen to hold more than once.',
            confirmed: 'What it says fixed the crash.',
        } satisfies Record<CrashConfidence, string>,
        written: (author: string, when: string) => `By ${author}, ${when}`,
        edited: (author: string, when: string) => `edited by ${author}, ${when}`,
        cause: 'Likely cause',
        playerFix: 'What the player can do',
        serverFix: 'What the server can do',
        blames: 'Resource named',
        links: 'Read more',
        matches: 'Matches',
        untrusted:
            'Written by a person: read it as you would any advice, and check a link before you open it.',
        match: {
            signature: 'This signature',
            form: (form: string) => `form ${form}`,
            label: (label: string) => `code name ${label}`,
            module: (module: string) => `module ${module}`,
            build: (build: number) => `game build ${build}`,
            offsets: (from: string, to: string) => `offset ${from} to ${to}`,
            resource: (resource: string) => `asset of ${resource}`,
            code: (code: string) => `code ${code}`,
        },
        findings: {
            title: 'What the staff found',
            empty: 'Nothing noted yet.',
            count: (findings: number) => count(findings, { one: 'finding', other: 'findings' }),
            loading: 'Reading the findings',
            failed: 'The findings could not be read.',
            add: 'Note what you found',
            text: 'What you found',
            textHint: 'What the player had, what you tried and what fixed it. 2,000 characters at most.',
            about: (name: string) => `About ${name}’s crash`,
            aboutHint:
                'The finding names this player for who sees players. Forgetting the player deletes it.',
            unnamed: 'A player',
            hiddenPlayer: 'a player',
            by: (by: string, when: string) => `${by}, ${when}`,
            save: 'Note it',
            delete: 'Delete this finding',
            missing: 'Write what you found.',
        },
        editor: {
            create: 'New explanation',
            edit: 'Edit the explanation',
            matchKind: 'Which crashes it explains',
            kinds: { signature: 'One signature', pattern: 'A pattern' },
            signature: 'Signature',
            signatureHint: 'As the Crash signatures card writes it: hash:GTA5_b3095.exe+1A2B3C.',
            patternHint: 'Every part you fill must match; one at least. An empty part matches anything.',
            form: 'Form',
            anyForm: 'Any form',
            label: 'Code name',
            module: 'Module',
            moduleHint: 'Without the game build: GTA5.exe, gta-streaming-five.dll.',
            build: 'Game build',
            offsetFrom: 'Offset from',
            offsetTo: 'Offset to',
            offsetHint: 'Hex, both ends included. A module’s offsets move from one game build to the next.',
            resource: 'Asset of resource',
            code: 'Code',
            codeHint: 'An error code, ERR_GFX_D3D_INIT, or a load’s exception code, c0000005.',
            title: 'Title',
            titleHint: 'One line: what the crash is, in the words the staff would search for.',
            cause: 'Likely cause',
            playerFix: 'What the player can do',
            serverFix: 'What the server can do',
            textHint: 'Plain text, 4,000 characters at most. Fill at least one of the three.',
            blames: 'Resource named',
            blamesHint: 'The resource at fault, if one is.',
            links: 'Links',
            linksHint:
                'One per line, http or https: a FiveM source file, a Cfx.re page or forum thread. 8 at most.',
            confidence: 'Confidence',
            save: 'Save',
            submitNew: 'Write it',
            cancel: 'Cancel',
        },
        remove: {
            title: (title: string) => `Delete “${title}”?`,
            body: (findings: number) =>
                findings === 0
                    ? 'The explanation is deleted. The audit log keeps that it was.'
                    : `The explanation is deleted with ${count(findings, { one: 'finding', other: 'findings' })}. The audit log keeps that it was.`,
            confirm: 'Delete',
        },
        importing: {
            title: 'Import a crash knowledge file',
            file: 'File',
            fileHint: 'A .json file another Observer exported: 1 MB and 1,000 entries at most.',
            unreadable: 'This file could not be read.',
            read: 'Read the file',
            new: (entries: number) =>
                `${count(entries, { one: 'new explanation', other: 'new explanations' })} to add.`,
            same: (entries: number) =>
                `${count(entries, { one: 'explanation is', other: 'explanations are' })} already here.`,
            skipped: (entries: number) =>
                `${count(entries, { one: 'entry is', other: 'entries are' })} left out: not shaped as Observer writes them, or given twice.`,
            conflicts: (entries: number) =>
                `${count(entries, { one: 'explanation differs', other: 'explanations differ' })} from one here. Yours stays unless you take theirs.`,
            mine: 'Here',
            theirs: 'In the file',
            take: 'Take the file’s',
            nothing: 'Nothing to import: every entry is already here.',
            submit: 'Import',
            done: (added: number, replaced: number) =>
                `${count(added, { one: 'explanation', other: 'explanations' })} added, ${replaced} replaced.`,
        },
    },
    drops: {
        range: 'Player drops range',
        ranges: { '24h': '24h', '7d': '7d', '30d': '30d', '90d': '90d' } satisfies Record<DropsRange, string>,
        over: {
            '24h': 'the last 24 hours',
            '7d': 'the last 7 days',
            '30d': 'the last 30 days',
            '90d': 'the last 90 days',
        } satisfies Record<DropsRange, string>,
        unit: 'per 100 h',
        rate: (rate: string) => `${rate} per 100 h`,
        unknown: 'n/a',
        playersCounted: 'Players counted',
        since: (day: string) => `since ${day}`,
        playersSince: (day: string) => `players counted since ${day}`,
        rates: 'Rates are drops per 100 player-hours, an hour of one player connected: a busier day does not raise them.',
        exportRates: 'Export rates',
        exportFailed: 'The export could not be made.',
        loading: 'Reading the player drops',
        failed: 'The player drops could not be read. They are read again in 30 s.',
        stillListed: (drops: number, withLog: boolean) =>
            `FXServer's next player list still showed ${count(drops, { one: 'player', other: 'players' })} after their reported drop, under the same server id and licence: ${drops === 1 ? 'that drop' : 'those drops'} may not have happened. ${drops === 1 ? 'It counts' : 'They count'} in the rates as reported${withLog ? `; the log marks ${drops === 1 ? 'it' : 'them'} Still listed` : ''}.`,
        coverage: (closed: number, sessions: number, share: string, missed: number, lost: number) =>
            `Observer closed ${formatNumber('en', closed)} of ${count(sessions, { one: 'session', other: 'sessions' })} itself (${share}): ${formatNumber('en', missed)} left FXServer's player list without a drop, ${formatNumber('en', lost)} were still open when Observer stopped. How they ended is not known, so they stay out of the rates and the breakdown.`,
        categories: {
            quit: 'Quits',
            kick: 'Kicks',
            timeout: 'Timeouts',
            crash: 'Crashes',
            security: 'Security',
            serverStop: 'Server stops',
            serverCrash: 'Server crashes',
            unknown: 'Unknown',
        } satisfies Record<DropCategory, string>,
        categoriesInline: {
            quit: 'quits',
            kick: 'kicks',
            timeout: 'timeouts',
            crash: 'crashes',
            security: 'security drops',
            serverStop: 'server stops',
            serverCrash: 'server crashes',
            unknown: 'unknown drops',
        } satisfies Record<DropCategory, string>,
        kinds: {
            exit: 'Left the game',
            disconnect: 'Disconnected',
            otherServer: 'Joined another server',
            reconnect: 'Reconnected',
            editor: 'Opened the Rockstar Editor',
            reload: 'Reloaded the game',
            quitMessage: 'Quit with a message',
            resource: 'By a resource',
            connection: 'Connection lost',
            pendingCommands: 'Too many commands waiting',
            missedFrames: 'Missed frames',
            replaced: 'Replaced by a new connection',
            stateBagRate: 'Too many state bag changes',
            netEventRate: 'Too many net events',
            latentNetEventRate: 'Too many latent net events',
            commandRate: 'Too many commands',
            netGameEventRate: 'Too many game events',
            serverInitiated: 'Refused by the server',
            stop: 'Stopped',
            restart: 'Restarted',
            scheduled: 'Scheduled restart',
            shutdown: 'Observer stopped',
            crashLoop: 'Crash loop',
            console: 'Quit in the console',
            crash: 'Server crash',
            hang: 'Server stopped responding',
            lost: 'Lost when Observer stopped',
            missed: 'Missed',
            other: 'Other',
        } satisfies Record<DropKind, string>,
        verdicts: {
            rising: 'Rising',
            falling: 'Falling',
            noClearChange: 'No clear change',
            notEnoughDrops: 'Not enough drops',
        } satisfies Record<TrendVerdict, string>,
        verdict: {
            interval: (change: string, low: string, high: string) => `${change} (between ${low} and ${high})`,
            rates: (now: string, before: string) =>
                `Every drop: ${now} now, ${before} before, per 100 player-hours`,
            events: (now: number, before: number) =>
                `The test counts a burst of drops once: ${count(now, { one: 'event', other: 'events' })} now, ${formatNumber('en', before)} before`,
            notEnough: 'At least 20 events are needed to tell a change from chance.',
            noClearChange: "Within what this server's days vary by.",
        },
        windows: {
            today: (since: string, from: string, to: string) =>
                `Today since ${since} against yesterday from ${from} to ${to}.`,
            day: "Today since midnight against yesterday's same hours.",
            '7d': 'The last 7 days against the 7 days before.',
            '30d': 'The last 30 days against the 30 days before.',
            '90d': 'The last 90 days against the 90 days before.',
            change: 'The 72 hours before the change against the 72 hours after, cut at the next change.',
        },
        tiles: {
            labels: {
                crashes: 'Crashes',
                timeouts: 'Timeouts',
                kicks: 'Kicks',
                unexpected: 'Sessions ending unexpectedly',
            } satisfies Record<TileKind, string>,
            what: {
                crashes: 'crashes',
                timeouts: 'timeouts',
                kicks: 'kicks',
                unexpected: 'unexpected drops',
            } satisfies Record<TileKind, string>,
            ended: 'Ended this way',
            oneIn: (sessions: number) => `1 session in ${formatNumber('en', sessions)}`,
            drops: 'Drops',
            onePlayer: 'One player',
            onePlayerShare: (share: string, what: string) => `${share} of ${what}`,
            trend: (what: string, range: string) => `${what} per 100 player-hours over ${range}`,
        },
        chart: {
            title: 'Drop rate',
            category: 'Drops the chart shows',
            categories: {
                unexpected: 'Unexpected',
                crash: 'Crashes',
                timeout: 'Timeouts',
                kick: 'Kicks',
                security: 'Security',
            } satisfies Record<ChartCategory, string>,
            what: {
                unexpected: 'unexpected drops',
                crash: 'crashes',
                timeout: 'timeouts',
                kick: 'kicks',
                security: 'security drops',
            } satisfies Record<ChartCategory, string>,
            every: (step: string) => `Every ${step} · per 100 player-hours`,
            rate: 'Rate',
            baseline: '4-week baseline',
            drops: 'Drops',
            tooltipRate: (rate: string) => `${rate} per 100 h`,
            tooltipNobody: 'Nobody played',
            tooltipDrops: (drops: number) => count(drops, { one: 'drop', other: 'drops' }),
            tooltipBaseline: (rate: string) => `baseline ${rate}`,
            summary: (drops: number, what: string, range: string, rate: string | null) =>
                rate === null
                    ? `${formatNumber('en', drops)} ${what} over ${range}.`
                    : `${formatNumber('en', drops)} ${what} over ${range}, ${rate} per 100 player-hours.`,
            peak: (rate: string, at: string) => `Highest ${rate} per 100 h, at ${at}.`,
            baselineSpan: (low: string, high: string) =>
                low === high
                    ? `The 4-week baseline is ${low} per 100 h.`
                    : `The 4-week baseline runs from ${low} to ${high} per 100 h.`,
            noBaseline: 'No 4-week baseline yet: the weeks before are not known.',
            unplayed: (buckets: number, total: number) =>
                `Nobody played in ${formatNumber('en', buckets)} of its ${formatNumber('en', total)} buckets: the line breaks there.`,
            empty: 'Nobody played over this range.',
            loading: 'Loading the drop rate chart',
            failed: 'The drop rate chart could not be read. It is read again in 30 s.',
        },
        breakdown: {
            title: 'Breakdown',
            meta: (sessions: number, played: string) =>
                `${count(sessions, { one: 'session', other: 'sessions' })} ended · ${played} played`,
            caption: 'Drops by category over the range, unexpected ones first, most drops first',
            category: 'Category',
            drops: 'Drops',
            share: 'Share of all drops',
            rate: 'Per 100 h',
            verdict: 'Trend',
            loading: 'Reading the breakdown',
            loadingShare: (share: string) => `${share} while loading`,
            unexpected: 'Unexpected',
            expected: 'Expected',
            notPlayers: 'Not a player rate',
            filterHint:
                'Pick a category to narrow the log to it. Crashes, timeouts, kicks and security narrow the chart too; unknown drops show it as unexpected ones.',
            filterHintChart:
                'Pick crashes, timeouts, kicks or security to narrow the chart to them; unknown drops show it as unexpected ones.',
            empty: 'No drop over this range.',
            failed: 'The breakdown could not be read.',
        },
        signatures: {
            title: 'Crash signatures',
            meta: (crashes: number) => count(crashes, { one: 'crash', other: 'crashes' }),
            groupBy: 'Group crashes by',
            tabs: { signatures: 'Signatures', modules: 'Modules', builds: 'Game builds' },
            caption: 'Crash signatures over the range, most crashes first',
            modulesCaption: 'Crashes by the module they happened in, most crashes first',
            buildsCaption: 'Crashes by game build, most crashes first',
            signature: 'Signature',
            module: 'Module',
            build: 'Game build',
            crashes: 'Crashes',
            share: 'Share of crashes',
            players: 'Players',
            firstSeen: 'First seen',
            verdict: 'Trend',
            signaturesCount: 'Signatures',
            new: 'New',
            newHint: 'First seen in this range, after 28 days without it.',
            hidden: 'Hidden until a second player crashes with it.',
            hiddenHint:
                'A client can write anything after its crash: a text one player alone wrote is not shown.',
            gameBuild: (build: number) => `game build ${build}`,
            playersCount: (players: number) => count(players, { one: 'player', other: 'players' }),
            forms: {
                hash: 'Code name',
                symbol: 'Symbol',
                error: 'Error code',
                load: 'Asset load',
                exception: 'Exception',
                text: 'Text',
            } satisfies Record<CrashForm, string>,
            asset: (resource: string) => `while loading an asset of ${resource}`,
            examples: 'Examples',
            hideExamples: 'Hide the examples',
            examplesTitle: 'Latest crash texts, identifiers taken out',
            noExamples: 'No crash text is kept for it.',
            noSharedExample: 'No example shared by two players yet.',
            loadingShare: (share: string) => `${share} of these crashes happened while loading.`,
            noModule: 'No module named',
            noBuild: 'No game build named',
            showInLog: 'Show in the log',
            empty: 'No crash over this range.',
            loading: 'Reading the crash signatures',
            failed: 'The crash signatures could not be read.',
            repeat: (players: number) =>
                `${count(players, { one: 'player', other: 'players' })} crashed 3 times or more in the last 7 days.`,
            repeatNamed: (names: ReactNode, others: number): ReactNode => [
                'Crashed 3 times or more in the last 7 days: ',
                names,
                others > 0 ? `, and ${count(others, { one: 'other player', other: 'other players' })}.` : '.',
            ],
            repeatCrashes: (crashes: number) => count(crashes, { one: 'crash', other: 'crashes' }),
        },
        resources: {
            title: 'Kicking resources',
            meta: (kicks: number) => count(kicks, { one: 'kick', other: 'kicks' }),
            caption: 'Resources that kicked players over the range, most kicks first',
            resource: 'Resource',
            kicks: 'Kicks',
            share: 'Share of kicks',
            players: 'Players',
            verdict: 'Trend',
            noResource: 'No resource named',
            reasons: 'Reasons',
            hideReasons: 'Hide the reasons',
            reasonsCaption: (resource: string) => `What ${resource} gave as its reasons, most kicks first`,
            reasonsNote: 'Numbers, names and quoted words are taken out, so alike reasons group.',
            reasonKicks: (kicks: number) => count(kicks, { one: 'kick', other: 'kicks' }),
            playersCount: (players: number) => count(players, { one: 'player', other: 'players' }),
            noReason: 'No reason is kept for these kicks.',
            showInLog: 'Show in the log',
            empty: 'No resource kicked a player over this range.',
            loading: 'Reading the kicking resources',
            failed: 'The kicking resources could not be read.',
        },
        changes: {
            title: 'Changes and incidents',
            caption: 'Restarts, build changes, server crashes and incidents over the range, newest first',
            chips: {
                restart: 'Restart',
                build: 'Build',
                serverCrash: 'Crash',
                hang: 'Hang',
                incident: 'Incident',
            },
            restart: 'FXServer started.',
            build: (from: number | null, to: number | null) =>
                from === null || to === null
                    ? `FXServer started on build ${to ?? from ?? '?'}.`
                    : `FXServer went from build ${from} to ${to}.`,
            crash: (players: number | null) =>
                players === null
                    ? 'FXServer crashed.'
                    : `FXServer crashed, dropping ${count(players, { one: 'player', other: 'players' })}.`,
            hang: (players: number | null) =>
                players === null
                    ? 'FXServer stopped responding.'
                    : `FXServer stopped responding, dropping ${count(players, { one: 'player', other: 'players' })}.`,
            incident: (drops: number | null, hitch: string | null) => {
                const what =
                    drops === null ? 'Players dropped' : count(drops, { one: 'drop', other: 'drops' });
                return hitch === null ? `${what} within 10 s.` : `${what} during a ${hitch} hitch.`;
            },
            incidentCategory: (drops: number, category: string) => `${formatNumber('en', drops)} ${category}`,
            online: (players: number) => `${count(players, { one: 'player', other: 'players' })} online`,
            after: (category: string, before: string, after: string) =>
                `After it: ${category} ${before} to ${after} per 100 h`,
            newSignatures: (signatures: number, named: ReactNode): ReactNode => [
                `${count(signatures, { one: 'new signature', other: 'new signatures' })} after it: `,
                named,
            ],
            seconds: (seconds: string) => `${seconds} s`,
            run: (run: number) => `run ${run}`,
            showInLog: 'Show their drops',
            snapshots:
                'Resource, cfg and file changes join this timeline once file changes is installed. Until then it holds restarts, FXServer builds, server crashes and incidents.',
            empty: 'No restart, build change, server crash or incident over this range.',
            loading: 'Reading the changes',
            failed: 'The changes could not be read.',
        },
        uptime: {
            title: 'Uptime',
            meta: 'Unexpected drops per 100 h, by time since the start',
            bin: (from: number, to: number | null) => (to === null ? `${from}h+` : `${from}-${to}h`),
            higher: 'Higher',
            higherBins: (bins: string[]) => `${list(bins)}, against the other hours since a start.`,
            notEnough: 'Not enough drops',
            summary: (bins: readonly string[]) =>
                `Unexpected drops per 100 player-hours, a burst counting once, by hours since FXServer started: ${bins.join(', ')}.`,
            summaryBin: (bin: string, rate: string, verdict: string | null) =>
                verdict === null ? `${bin} ${rate}` : `${bin} ${rate} (${verdict})`,
            note: 'A burst of drops counts once. A rate that climbs with the hours since the start points to a leak or a resource that degrades.',
            since: (day: string) => `Sessions counted since ${day}: older ones are no longer kept.`,
            empty: 'Nobody played over this range.',
            loading: 'Reading the uptime figures',
            failed: 'The uptime figures could not be read.',
        },
        log: {
            title: 'Drop log',
            meta: (range: string) => `Over ${range}, newest first`,
            filters: 'Filter the log',
            category: 'Category',
            anyCategory: 'Any category',
            kind: 'Kind',
            anyKind: 'Any kind',
            resource: 'Resource',
            signature: 'Crash signature',
            anySignature: 'Any signature',
            signatureId: (id: number) => `Signature ${id}`,
            player: 'Player',
            playerHint: "Player: the start of a name or of a label's name, a label's whole ID, or a licence.",
            playerHintIdentifiers:
                "Player: the start of a name or of a label's name, a label's whole ID, a licence, or any identifier with its prefix, such as discord:. Never an address. A player typed takes the place of a profile kept.",
            run: 'Run',
            runInvalid: 'A run is a number, as the log shows it.',
            apply: 'Apply',
            clear: 'Clear',
            export: 'Export CSV',
            profile: (id: number) => `Player ${id}`,
            group: (id: number) => `Player ${id} and their linked licences`,
            removeFilter: (filter: string) => `Remove the filter: ${filter}`,
            caption: 'Drops over the range under the filters, newest first',
            time: 'Time',
            playerColumn: 'Player',
            categoryColumn: 'Category',
            detail: 'Detail',
            session: 'Session',
            phase: 'Phase',
            runColumn: 'Run',
            unconfirmed: 'Unconfirmed',
            unconfirmedHint: 'Who this was was never confirmed, or the player was forgotten.',
            noPlayer: 'Not known',
            loadingPhase: 'Loading',
            inGame: 'In game',
            byResource: (resource: ReactNode): ReactNode => ['by ', resource],
            closedByObserver: 'Closed by Observer',
            stillListed: 'Still listed',
            duringIncident: 'During an incident',
            runValue: (run: number) => `Run ${run}`,
            filterRun: (run: number) => `Show run ${run} only`,
            filterSignature: (signature: string) => `Show the signature ${signature} only`,
            empty: 'No drop over this range.',
            noMatch: 'No drop matches these filters over this range.',
            loadMore: 'Load more',
            shown: (drops: number) => `${count(drops, { one: 'drop', other: 'drops' })} shown`,
            allShown: (drops: number) => `All ${count(drops, { one: 'drop', other: 'drops' })} shown`,
            reading: 'Reading the drop log',
            failed: 'The drop log could not be read.',
        },
        settings: {
            outOfRange: 'Out of range. Days, from 14 to 365.',
            discarded: 'Changes discarded.',
            saved: 'Retention saved. Older sessions go within the hour.',
            loading: 'Reading the retention',
            failed: 'The retention could not be read.',
        },
        overview: {
            label: 'Player drops · 24h',
            failed: 'The player drops could not be read. They are read again in 30 s.',
            ended: 'Ended unexpectedly',
            drops: 'Unexpected drops',
            trend: 'Unexpected drops per 100 player-hours over the last 24 hours',
            open: 'Open Stability',
        },
        crash: {
            dropped: (players: number) => `${count(players, { one: 'player', other: 'players' })} dropped`,
            showInLog: 'Show their drops',
        },
        profileLog: 'Open in the drop log',
    },
    changes: {
        title: 'File changes',
        gloss: 'What each start of the server ran from.',
        timeNote: 'Times in your time zone',
        loading: 'Reading the changes',
        empty: {
            title: 'No start recorded yet',
            body: 'Snapshots start with the next start of the server: each one records the build, the cfg and every resource it runs from.',
            baselineTitle: 'Baseline taken',
            baselineBody:
                'The first start is the baseline: it records every resource as found. What changes shows from the next start.',
            latest: 'Compare the latest starts',
        },
        bar: {
            title: 'Compared',
            from: 'From',
            to: 'To',
            disk: 'On disk now',
            diskAt: (time: string) => `On disk now · checked ${time}`,
            diskChecking: 'On disk now · checking',
            check: 'Check the disk',
            checking: 'Checking the disk',
            checkHint: 'Lists and hashes the server folder now: what the next start would apply.',
            option: (time: string, start: string, changes: string) => `${time} · ${start} · ${changes}`,
        },
        causes: {
            requested: 'Started',
            restart: 'Restarted',
            scheduled: 'Scheduled restart',
            recovery: 'Recovered',
        } satisfies Record<StartCause, string>,
        startBy: (cause: string, by: string) => `${cause} by ${by}`,
        start: 'Start',
        check: 'Disk check',
        states: {
            listing: 'Listing files',
            hashing: 'Hashing files',
            complete: 'Complete',
            partial: 'Partial',
            failed: 'Failed',
        } satisfies Record<SnapshotState, string>,
        partialReasons: {
            limit: 'it reached the limits of a snapshot',
            cancelled: 'the next start cut it short',
            diskFloor: 'the disk was almost full, so no contents were kept',
            unreadable: 'some files could not be read',
        } satisfies Record<PartialReason, string>,
        partial: (reason: string) =>
            `This snapshot is partial: ${reason}. What it could not read shows as Unknown.`,
        failed: 'This snapshot failed: the server folder could not be listed.',
        busy: {
            listing: 'The files are still being listed: the counts change as they are read.',
            hashing: 'The files are still being hashed: resources marked Checking settle as they are read.',
        },
        counted: {
            added: (value: number) => `${formatNumber('en', value)} added`,
            removed: (value: number) => `${formatNumber('en', value)} removed`,
            updated: (value: number) => `${formatNumber('en', value)} updated`,
            sameVersion: (value: number) => `${formatNumber('en', value)} same version`,
            renamed: (value: number) => `${formatNumber('en', value)} renamed`,
            moved: (value: number) => `${formatNumber('en', value)} moved`,
            didNotStart: (value: number) => `${formatNumber('en', value)} did not start`,
            checking: (value: number) => `${formatNumber('en', value)} checking`,
        },
        resourcesChanged: (value: number) =>
            count(value, { one: 'resource changed', other: 'resources changed' }),
        // Resources neither changed nor unchanged yet, or left so by a partial snapshot.
        beingChecked: (value: number) =>
            `${count(value, { one: 'resource', other: 'resources' })} being checked`,
        leftUnknown: (value: number) => `${count(value, { one: 'resource', other: 'resources' })} unknown`,
        noChange: 'No change',
        baseline: 'Baseline',
        beingListed: 'Being listed',
        snapshotFailed: 'Snapshot failed',
        notCompared: 'No earlier start to compare with',
        build: (build: number) => `build ${build}`,
        lines: (added: string, removed: string) => `+${added} −${removed}`,
        files: (added: string, modified: string, removed: string) => `+${added} ~${modified} −${removed}`,
        fromTo: (from: string, to: string) => `${from} → ${to}`,
        summary: {
            label: 'What changed',
            resources: 'Resources',
            files: 'Files',
            build: 'Build',
            gameBuild: 'Game build',
            cfg: 'cfg',
            launch: 'Launch settings',
            same: 'Same',
            unchanged: (value: number) =>
                `${count(value, { one: 'resource', other: 'resources' })} unchanged`,
            baselineSub: 'first snapshot, every resource as found',
            filesSub: 'added, removed or modified',
            whileStarting: (value: number) =>
                `${count(value, { one: 'file', other: 'files' })} changed while the server was starting`,
            from: (value: string) => `from ${value}`,
            cfgFiles: (value: number) => count(value, { one: 'file', other: 'files' }),
            settings: (value: number) => count(value, { one: 'change', other: 'changes' }),
        },
        environment: {
            title: 'Environment',
            meta: 'What the server ran with besides its resources',
            same: 'Same build, game build, launch settings and cfg.',
            build: 'Build',
            gameBuild: 'Game build',
            game: 'Game',
            settings: 'Launch settings',
            arguments: 'Extra arguments',
            cfg: 'cfg',
            cfgStarted: 'Started by the cfg now',
            cfgStopped: 'No longer started by the cfg',
            cfgCount: (value: number) => `${count(value, { one: 'file', other: 'files' })} changed`,
            settingNames: {
                onesync: 'OneSync',
                autoStart: 'Start with Observer',
                txadminEvents: 'txAdmin events',
                cfgFile: 'Config file',
                dataPath: 'Server data folder',
            } as Record<string, string>,
            argumentChanges: {
                set: 'set',
                removed: 'removed',
                changed: 'value changed',
            } satisfies Record<ArgumentChangeKind, string>,
            attribution: (action: string, by: string, at: string) => `${action} by ${by} · ${at}`,
            observer: 'Observer',
            showDiff: 'Show the diff',
            hideDiff: 'Hide the diff',
            notSet: 'not set',
            yes: 'on',
            no: 'off',
        },
        resources: {
            title: 'Resources',
            meta: (value: number) => count(value, { one: 'resource changed', other: 'resources changed' }),
            filters: 'Changes shown',
            search: 'Search by name or path',
            caption: 'Resources that changed, those changed under the same version first',
            resource: 'Resource',
            change: 'Change',
            version: 'Version',
            files: 'Files',
            lines: 'Lines',
            by: 'By',
            kinds: {
                added: 'Added',
                removed: 'Removed',
                renamed: 'Renamed',
                moved: 'Moved',
                updated: 'Updated',
                sameVersion: 'Same version',
                checking: 'Checking',
                unknown: 'Unknown',
                didNotStart: 'Did not start',
                unchanged: 'Unchanged',
            } satisfies Record<ResourceChangeKind, string>,
            escrowed: 'Escrowed',
            duplicate: 'Duplicate',
            fromPath: (path: string) => `from ${path}`,
            filesToo: 'files changed too',
            none: 'No resource changed between these two snapshots.',
            noMatch: 'No resource matches the search and the changes shown.',
            baseline:
                'This start is a baseline: it lists every resource as found, so none of them counts as added.',
        },
        live: {
            title: 'While the server ran',
            caption: 'Resources started, stopped or restarted while the later start ran',
            kinds: {
                started: 'Started',
                stopped: 'Stopped',
                restarted: 'Restarted',
            } satisfies Record<LiveChangeKind, string>,
            by: (name: string) => `by ${name}`,
            byUnknown: 'by unknown',
            showAll: (value: number) => `Show all ${formatNumber('en', value)}`,
            showFewer: 'Show fewer',
        },
        starts: {
            title: 'Starts',
            meta: 'Pick one to compare it with the start before',
            caption: 'Starts, newest first',
            compare: (time: string) => `Compare the start of ${time} with the one before`,
            compared: 'Compared',
            crashed: 'Crashed',
            loadMore: 'Load older starts',
        },
        facts: {
            build: 'build',
            gameBuild: 'game build',
            launch: 'launch settings',
            cfg: 'cfg',
        } satisfies Record<EnvironmentFact, string>,
        resource: {
            back: 'All changes',
            loading: 'Reading the resource',
            version: 'Version',
            noVersion: 'no version',
            path: 'Folder',
            git: 'Git',
            detached: 'detached',
            packages: 'npm packages',
            packageAdded: (version: string) => `added ${version}`,
            packageRemoved: (version: string) => `removed, was ${version}`,
            duplicate: (paths: string[]) =>
                `FXServer loads only one folder of this name and warns about the others. Also found: ${list(paths)}.`,
            files: 'Files',
            showUnchanged: 'Show unchanged files',
            root: 'At the root',
            noFile: 'No file changed in this resource.',
            pickFile: 'Pick a file to see what changed in it.',
            pickFileNoContent:
                'Pick a file to see its sizes, hashes and who wrote it. Its lines take the permission to read changed files.',
            noContent:
                'Your account sees which files changed, not their contents: reading them takes the permission to read changed files.',
            sizes: (from: string, to: string) => `${from} → ${to}`,
            writtenBy: (by: string, at: string) => `written over SFTP by ${by} at ${at}`,
            purge: (name: string) => `Purge the kept contents of ${name}`,
            purgeTitle: 'Purge the kept contents?',
            purgeBody:
                "Every kept version of this file leaves Observer's history, in every start and check. Its changes stay listed, without their lines. Add a never-show pattern so that it is not kept again.",
            purgeConfirm: 'Purge contents',
            purged: (path: string, versions: number, bytes: string) =>
                `${path}: ${count(versions, { one: 'version', other: 'versions' })} cleared, ${bytes}.`,
            history: 'History',
            historyMeta: 'Each version kept over the starts',
            historyCaption: 'Versions of the resource, newest first',
            since: (time: string) => `since ${time}`,
            historyEmpty: 'No version of this resource is kept.',
        },
        diff: {
            label: (path: string) => `Changes in ${path}`,
            lines: (path: string) => `Lines of ${path}`,
            layout: 'Layout',
            unified: 'Unified',
            split: 'Split',
            ignoreWhitespace: 'Ignore whitespace',
            wrap: 'Wrap lines',
            previous: 'Previous file',
            next: 'Next file',
            viewFile: 'View file',
            viewDiff: 'View changes',
            side: 'Version shown',
            before: 'Before',
            after: 'After',
            added: 'added',
            removed: 'removed',
            hiddenSecret: 'Hidden secret',
            redaction: '[REDACTED]',
            secretChanged: 'secret changed',
            invisible: {
                bidi: (code: string) => `bidirectional control ${code}`,
                zeroWidth: (code: string) => `zero-width character ${code}`,
            } satisfies Record<InvisibleKind, (code: string) => string>,
            invisibleWarning:
                'This file holds characters that reorder or hide code, as a Trojan Source attack uses them. Each one shows as ⟨U+…⟩ in its place.',
            moreLines: 'Show 20 more lines',
            page: (page: number, pages: number) =>
                `Page ${formatNumber('en', page)} of ${formatNumber('en', pages)}`,
            previousPage: 'Previous page',
            nextPage: 'Next page',
            loading: 'Reading the lines',
            noLine: 'No line changed.',
            lineEndings: 'Line endings changed, nothing else.',
            unchanged: 'This file did not change.',
            binary: 'Binary',
            sameSize: 'same size, contents changed',
            encrypted: 'Encrypted by the Cfx.re escrow',
            encryptedChanged: 'Encrypted by the Cfx.re escrow · changed',
            hidden: 'Contents never shown: matches',
            generated: 'Generated or minified: compared by size and hash.',
            notKept: 'Contents no longer kept: the change stays listed, without its lines.',
            beingRead: 'Still being read: its lines show once the files of this snapshot are hashed.',
            renamed: (from: string) => `Renamed from ${from}; contents identical.`,
            archive: 'Archive: compared by size and time, never read.',
            offline: 'Cloud placeholder: listed by size and time, never read.',
            link: 'Link: compared by where it points.',
            unreadable: 'This file could not be read.',
            flags: {
                afterStart:
                    'Changed while the server was starting: the running server may hold the earlier version.',
                unsettled: 'Changed while it was being read: no contents kept for this version.',
                reloadedLive: 'Reloaded live after it changed: the running server holds this version.',
            } satisfies Record<FileFlag, string>,
            flagNames: {
                afterStart: 'changed while starting',
                unsettled: 'changed while read',
                reloadedLive: 'reloaded live',
            } satisfies Record<FileFlag, string>,
            shaBefore: 'SHA-256 before',
            shaAfter: 'SHA-256 after',
            fileKinds: {
                text: 'Text',
                generated: 'Generated',
                encrypted: 'Encrypted',
                binary: 'Binary',
                hidden: 'Hidden',
                archive: 'Archive',
                offline: 'Placeholder',
                link: 'Link',
                unreadable: 'Unreadable',
            } satisfies Record<FileKind, string>,
            fileChanges: {
                added: 'Added',
                removed: 'Removed',
                renamed: 'Renamed',
                modified: 'Modified',
                unchanged: 'Unchanged',
            } satisfies Record<FileChangeKind, string>,
        },
        settings: {
            loadFailed: 'The settings could not be loaded.',
            extensionsInvalid:
                'Each extension is 1 to 16 letters, digits, dashes or underscores, 200 at most.',
            matches: (value: number) => `matches ${count(value, { one: 'file', other: 'files' })}`,
            matchesNone: 'matches no file',
            stored: (used: string) => `${used} kept now`,
            outOfRange: 'Out of range.',
            saved: 'Settings saved.',
            verify: 'Verify all files',
            verifyStarted: 'Verification started: every file is hashed again in the background.',
        },
        overview: {
            since: (parts: string) => `Changes since the previous start: ${parts}`,
            resources: (value: number) => count(value, { one: 'resource', other: 'resources' }),
            none: 'No change since the previous start',
            baseline: 'Baseline being taken',
            baselineTaken: 'Baseline taken: changes show from the next start',
            listing: 'Changes since the previous start: being listed',
            failed: 'The snapshot of the latest start failed',
            notCompared: 'No earlier start to compare the latest with',
        },
    },
    backups: {
        title: 'Backups',
        gloss: '· game database',
        loadFailed: 'The backups could not be loaded.',
        backUpNow: 'Back up now',
        noDestination: 'Add a destination first: a backup needs somewhere to go.',
        cancel: 'Cancel the backup',
        summary: {
            none: 'No backup yet.',
            last: (time: string, size: string, stored: number, total: number) =>
                `Last backup ${time}, ${size}, copied to ${formatNumber('en', stored)} of ${count(total, { one: 'destination', other: 'destinations' })}.`,
            lastFailed: (time: string) => `The last backup, ${time}, failed.`,
            nextRestart: (time: string) => `Next one before the ${time} restart.`,
            nextTime: (time: string) => `Next one at ${time}.`,
            nothingPlanned: 'Nothing is planned: set restarts or times under When.',
        },
        progress: (phase: string, dumped: string, destination: string | null, copied: string) =>
            destination === null
                ? `Backing up. ${phase}: ${dumped} dumped.`
                : `Backing up. ${phase} to ${destination}: ${copied} sent.`,
        phases: {
            preparing: 'Preparing',
            dumping: 'Dumping',
            verifying: 'Checking the file',
            copying: 'Copying',
            pruning: 'Letting old copies go',
        } satisfies Record<BackupPhase, string>,
        when: {
            title: 'When',
            edit: 'Edit',
            off: 'Not before restarts',
            scheduled: 'Before each scheduled restart',
            all: 'Before every restart',
            waits: (duration: string) =>
                `The restart waits for the dump, ${duration} at most, then goes ahead.`,
            noWait: 'The restart does not wait: the dump goes on while FXServer starts.',
            every: 'Every day at',
            noTimes: 'No fixed time',
            notManual: 'Not before a restart asked for by hand',
            dialog: {
                title: 'When backups run',
                beforeRestarts: 'Before restarts',
                choices: {
                    off: 'Never',
                    scheduled: 'Scheduled',
                    allRestarts: 'Every restart',
                } satisfies Record<BeforeRestarts, string>,
                choiceHints: {
                    off: 'Restarts never wait for a backup.',
                    scheduled:
                        "The schedule's restarts and the single restarts someone planned. The dump runs once FXServer has stopped, when resources have saved what they held.",
                    allRestarts: 'Those, and the restarts asked for in the panel or on the host.',
                } satisfies Record<BeforeRestarts, string>,
                wait: 'Longest wait, in seconds',
                waitHint:
                    'Past it, FXServer starts and the dump goes on: tables with transactions stay as they were.',
                waitRange: 'Enter a whole number of seconds from 0 to 600.',
                times: 'Every day at',
                noTimes: 'No fixed time.',
                removeTime: (time: string) => `Remove ${time}`,
                zone: (zone: string) => `In the restart schedule's zone, ${zone}.`,
                addTime: 'Add a time',
                add: 'Add',
                timeIncomplete: 'Enter a time as hours and minutes.',
                listedAlready: 'This time is in the list already.',
                save: 'Save',
            },
        },
        what: {
            title: 'What',
            edit: 'Edit',
            database: 'Database',
            server: 'Server',
            engine: 'Engine',
            connection: 'Connection',
            file: 'File',
            engines: { mariaDb: 'MariaDB', mySql: 'MySQL' } satisfies Record<DatabaseEngine, string>,
            tool: (name: string, version: string) => `with ${name} ${version}`,
            fromCfg: 'From the cfg',
            typedIn: 'Typed in',
            fileValue: 'Compressed with gzip, not encrypted: each destination keeps it as it keeps any file.',
            dialog: {
                title: 'What is backed up',
                engine: 'Engine',
                source: 'Connection',
                sources: { cfg: 'From the cfg', manual: 'Typed in' } satisfies Record<SourceKind, string>,
                cfgHint:
                    "Read again at each backup from the cfg's mysql_connection_string, as oxmysql reads it.",
                manualHint:
                    'An account that only reads is enough: SELECT, SHOW VIEW, TRIGGER, EVENT and LOCK TABLES, and the routines.',
                host: 'Host',
                port: 'Port',
                user: 'User',
                database: 'Database',
                password: 'Password',
                passwordStored: 'Stored. Leave empty to keep it.',
                clientFolder: 'Folder of the client tools',
                clientFolderHint: 'Leave empty to look on the PATH and in the usual install folders.',
                test: 'Test the connection',
                testAgain: 'Test again',
                tested: (version: string, tables: number, size: string) =>
                    `Connected to ${version}: ${count(tables, { one: 'table', other: 'tables' })}, about ${size}.`,
                loose: (tables: number) =>
                    `${count(tables, { one: 'table has', other: 'tables have' })} no transactions (MyISAM, Aria…): the dump copies them as it reaches them.`,
                save: 'Save',
            },
        },
        problems: backupProblems,
        short: {
            launchNotConfigured: 'no server',
            sourceMissing: 'no connection',
            sourceUnreadable: 'bad connection',
            clientMissing: 'no dump tool',
            dumpFailed: 'dump failed',
            dumpIncomplete: 'dump cut short',
            verifyFailed: 'file differs',
            diskFull: 'disk full',
            io: 'file error',
            unreachable: 'no answer',
            authentication: 'login refused',
            hostKeyUnknown: 'key not trusted',
            hostKeyMismatch: 'key changed',
            hostKeyAlgorithm: 'RSA host key',
            permissionDenied: 'permission denied',
            remote: 'refused',
            tooLarge: 'too large',
            timedOut: 'timed out',
            insideServerFolder: 'inside server folder',
            cancelled: 'cancelled',
            interrupted: 'interrupted',
            safetyBackupFailed: 'no backup first',
            restoreFailed: 'restore refused',
        } satisfies Record<BackupError, string>,
        fieldProblems: {
            required: 'Required.',
            tooMany: 'Too many.',
            tooLong: 'Too long.',
            invalidTime: 'Not a time on a 24-hour clock.',
            duplicate: 'In the list twice.',
            tooClose: 'Less than 30 minutes from the time before it.',
            outOfRange: 'Out of range.',
            notAbsolute: 'Give the full path, from a drive or the root.',
            invalid: 'This cannot be used here.',
            notEncrypted: 'Use https: only this host may be reached over http.',
            notAccepted: 'Not taken here.',
            insideServerFolder: "Inside the server's folder, which its resources read.",
        } satisfies Record<FieldProblem, string>,
        destinations: {
            title: 'Destinations',
            add: 'Add a destination',
            none: 'No destination yet: add one, a backup needs somewhere to go.',
            kinds: {
                local: 'This machine',
                share: 'Network share',
                s3: 'S3 storage',
                sftp: 'SFTP server',
            } satisfies Record<DestinationKind, string>,
            chips: { s3: 'S3', sftp: 'SFTP' },
            keepsLast: (copies: number) => `Keeps the last ${formatNumber('en', copies)}`,
            keepsDays: (days: number) => `Keeps ${count(days, { one: 'day', other: 'days' })}`,
            keepsBoth: (copies: number, days: number) =>
                `Keeps the last ${formatNumber('en', copies)} and ${count(days, { one: 'day', other: 'days' })}`,
            ok: 'OK',
            failed: 'Failed',
            copying: 'Copying',
            noCopy: 'No copy yet',
            off: 'Off',
            notTrusted: 'Host key not trusted yet',
            fix: 'Fix',
            options: (name: string) => `Options for ${name}`,
            edit: 'Edit',
            delete: 'Delete',
            deleteTitle: (name: string) => `Delete ${name}?`,
            deleteBody: (stored: number) =>
                stored === 0
                    ? 'Observer forgets this destination.'
                    : `Observer forgets this destination and its ${count(stored, { one: 'copy', other: 'copies' })}: the files stay where they are.`,
            deleteConfirm: 'Delete destination',
        },
        dialog: {
            addTitle: 'Add a destination',
            editTitle: (name: string) => `Edit ${name}`,
            reauth: 'Your password is asked when you save.',
            add: 'Add destination',
            save: 'Save',
            added: "Added. Put Observer's key on the server, then test the connection and trust its host key.",
            lastFailed: (problem: string) => `The last copy failed. ${problem}`,
            where: 'Where should copies go?',
            kindHints: {
                local: 'A folder on a local disk',
                share: 'A mounted drive or UNC path',
                s3: 'AWS, Backblaze, Wasabi, MinIO…',
                sftp: 'A storage box or any SSH host',
            } satisfies Record<DestinationKind, string>,
            name: 'Name',
            folder: 'Folder',
            localHint: "A folder of this host, outside the server's folder.",
            shareHint: 'A mounted drive, or a UNC path the account running Observer can write to.',
            endpoint: 'Endpoint',
            endpointHint: 'Leave empty for Amazon S3.',
            bucket: 'Bucket',
            prefix: 'Folder in the bucket',
            region: 'Region',
            regionHint: 'Read from the endpoint when left empty; auto for Cloudflare R2.',
            accessKey: 'Access key ID',
            secretKey: 'Secret key',
            secretKept: 'Stored. Leave empty to keep it.',
            secretHint: 'Kept by Observer, never shown again.',
            host: 'Host',
            port: 'Port',
            user: 'User',
            remoteFolder: 'Folder',
            remoteFolderHint: "Made if it is missing. Empty for the account's home.",
            auth: 'Sign in with',
            auths: { key: "Observer's key", password: 'Password' } satisfies Record<SftpAuth, string>,
            password: 'Password',
            publicKey: "Observer's public key",
            publicKeyHint: "Add this line to the remote account's ~/.ssh/authorized_keys.",
            keyAfterAdd: 'Observer makes a key of its own when you add the destination.',
            keep: 'Keep',
            keepCount: 'How many',
            keepUnit: 'Kept by',
            units: { last: 'backups', days: 'days' },
            keepHint: 'Older copies go once a new one arrived. The newest always stays.',
            enabled: 'Copy backups here',
            enabledHint: 'Off: the destination keeps its copies and gets no new one.',
            trust: (fingerprint: string) => `Trust the host key ${fingerprint}`,
            trustHint: 'Only if it is the one the server should show. Copies go to this key alone.',
            test: 'Test the connection',
            testAgain: 'Test again',
            testAfterAdd: 'Add the destination first: its key is made then.',
            testedOk: (took: string) => `Connected. Wrote and deleted a test file in ${took}.`,
            testedFailed: (problem: string) => `The test failed. ${problem}`,
            shownKey: (fingerprint: string) => `It shows ${fingerprint}.`,
        },
        history: {
            title: 'History',
            meta: (runs: number) => `last 30 days · ${count(runs, { one: 'backup', other: 'backups' })}`,
            caption: 'Backups, newest first',
            when: 'When',
            whyHead: 'Why',
            size: 'Size',
            took: 'Took',
            copiesHead: 'Copies',
            actions: 'Actions',
            why: {
                schedule: 'At a set time',
                restart: 'Before restart',
                restartBy: (by: string) => `Before a restart by ${by}`,
                manual: (by: string) => `By ${by}`,
            },
            running: 'Under way',
            outcomes: { failed: 'Failed', cancelled: 'Cancelled', interrupted: 'Interrupted' },
            copies: (stored: number, total: number) =>
                `${formatNumber('en', stored)} of ${formatNumber('en', total)}`,
            none: 'No backup yet.',
            serverStarted: 'FXServer started before the dump ended',
            loose: (tables: number) =>
                `${count(tables, { one: 'table', other: 'tables' })} without transactions`,
            download: 'Download',
            downloadOf: (when: string) => `Download the backup of ${when}`,
            restore: 'Restore',
            restoreOf: (when: string) => `Restore the backup of ${when}`,
            restoreOff: 'Restores are off. Turn them on in Settings, under Features.',
            openFeatures: 'Open Features',
            more: 'Show older',
        },
        restore: {
            title: (when: string) => `Restore the backup of ${when}?`,
            stopFirst: 'Stop FXServer first: a restore writes over the database it uses.',
            body: (database: string, when: string) =>
                `Observer writes this backup over ${database}. Every table it holds goes back to how it was at ${when}; tables made since stay as they are.`,
            otherDatabase: (made: string, target: string) =>
                `This backup was made of ${made}. It goes into ${target}, the database the backup settings name now.`,
            steps: [
                'First, Observer backs the database up as it is now, to your destinations. Restore that backup to undo this one.',
                'Then it reads the copy and checks it is the file Observer made.',
                'Then it sends the SQL to the database. A start of FXServer waits until it is done.',
            ],
            from: 'Read the copy from',
            confirm: (database: string) => `Type ${database} to confirm`,
            submit: 'Restore',
            reauth: 'Your password is asked when you restore.',
            phases: {
                safetyBackup: 'backing the database up as it is',
                fetching: 'reading the copy',
                restoring: 'writing into the database',
            } satisfies Record<RestorePhase, string>,
            underWay: (when: string, database: string, phase: string) =>
                `Restoring the backup of ${when} into ${database}: ${phase}.`,
            amount: (done: string, total: string | null) => (total === null ? done : `${done} of ${total}`),
            cancel: 'Cancel the restore',
            cancelWrites:
                'Cancelling now leaves the database partly restored: restore the backup made before it to undo.',
            succeeded: (when: string, database: string) =>
                `Restored the backup of ${when} into ${database}. The backup made just before is in the history.`,
            failed: (when: string, problem: string) =>
                `The restore of the backup of ${when} failed. ${problem}`,
            cancelled: (when: string) => `The restore of the backup of ${when} was cancelled.`,
            interrupted: (when: string) => `Observer stopped during the restore of the backup of ${when}.`,
            untouched: 'The database was not changed.',
            partial:
                'The database is partly restored: restore the backup made just before, or this one again, before starting FXServer.',
            dismiss: 'Dismiss',
        },
    },
    tools: {
        title: 'Tools',
        gloss: 'Problems in the server folder that FXServer does not report.',
        loadFailed: 'The tools could not be loaded.',
        stopFirst: 'Stop FXServer to fix or undo: the tools change files only while it is stopped.',
        stateUnknown:
            "Fix and Undo wait for FXServer's state, which is not known while the live link is down.",
        archetypes: {
            title: 'Duplicate archetypes',
            about: 'The FiveM client logs a Duplicate Archetype warning when two files it loads define the same prop, vehicle, weapon or ped model. By default the tool fixes only identical copies within one resource. It keeps the original of every file it changes, so each fix can be undone.',
            scan: 'Scan now',
            fix: 'Fix',
            fixPlan: (groups: number, removals: number, files: number) =>
                `Fix takes ${count(removals, { one: 'copy', other: 'copies' })} out of ${count(files, { one: 'file', other: 'files' })}, for ${count(groups, { one: 'duplicate', other: 'duplicates' })}.`,
            fixWaits: (groups: number) =>
                `${count(groups, { one: 'duplicate is', other: 'duplicates are' })} ready to fix, and FXServer is running: the tools change files only while it is stopped. Stop FXServer, then press Fix.`,
            noReport: 'Scan first: Fix applies the plan of the last report.',
            nothingToFix: 'The last report has nothing to fix.',
            applied: "The last report's fixes are written. Scan now to see what is left.",
            outdated:
                'Files were put back since the last report, which does not know of them. Scan now to see what is fixable again.',
            scanned: (groups: number, fixable: number) =>
                groups === 0
                    ? 'Scan done: no archetype is registered more than once.'
                    : `Scan done: ${count(groups, { one: 'duplicate', other: 'duplicates' })}, ${formatNumber('en', fixable)} of them fixable.`,
            fixed: (groups: number, files: number) =>
                `Fixed ${count(groups, { one: 'duplicate', other: 'duplicates' })} in ${count(files, { one: 'file', other: 'files' })}. FXServer loads them the next time it starts their resources.`,
            ended: (outcome: string, problem: string | null) =>
                problem === null ? `${outcome}.` : `${outcome}: ${problem}`,
            lastRun: 'Last run',
            noRun: 'No run yet. Scan now reads the server folder and writes nothing.',
            when: 'When',
            by: 'Run by',
            mode: 'Run',
            outcome: 'Outcome',
            took: (time: string, took: string) => `${time}, took ${took}`,
            triggers: {
                start: 'Observer, before a start of FXServer',
                panel: 'The Tools page',
                cli: 'The command line',
            } satisfies Record<ToolTrigger, string>,
            byActor: (actor: string) => `${actor}, on the Tools page`,
            modes: { report: 'Report', fix: 'Fix', heal: 'Heal', undo: 'Undo' } satisfies Record<
                ToolRunMode,
                string
            >,
            outcomes: {
                done: 'Done',
                cancelled: 'Cancelled',
                timedOut: 'Timed out',
                failed: 'Failed',
            } satisfies Record<ToolRunOutcome, string>,
            running: 'Running',
            summary: {
                groups: 'Duplicates',
                fixable: 'Fixable',
                fixed: 'Fixed',
                left: 'Left',
                filesChanged: 'Files written',
                removals: 'Copies taken out',
                filesRestored: 'Files put back',
                openChanges: 'Open changes',
            },
            reportFrom: (time: string) =>
                `The groups below are from the report of ${time}: the last run made none.`,
            stage: (groups: number) =>
                `Stage ${count(groups, { one: 'fix', other: 'fixes' })} for the next restart`,
            stageWaits: (groups: number) =>
                `${count(groups, { one: 'duplicate is', other: 'duplicates are' })} ready to fix, and FXServer is running: the tools change files only while it is stopped. Stage the fix and Observer writes it before the next start, or stop FXServer and press Fix.`,
            staged: (groups: number) =>
                `Staged: ${count(groups, { one: 'fix', other: 'fixes' })} will be written before the next start of FXServer, if the scan then plans the same.`,
            stagedBy: (groups: number, by: string) =>
                `${count(groups, { one: 'fix', other: 'fixes' })} staged by ${by}: written before the next start of FXServer, if the scan then plans the same.`,
            unstage: 'Drop it',
            steps: {
                label: 'Steps',
                step: (number: number, title: string) => `${formatNumber('en', number)} · ${title}`,
                scanned: 'Scanned',
                review: 'Review',
                fix: 'Fix',
                notScanned: 'Not yet. Scan now reads the server folder and writes nothing.',
                read: (resources: number, archetypes: number) =>
                    `${count(resources, { one: 'resource', other: 'resources' })}, ${count(archetypes, { one: 'archetype', other: 'archetypes' })} read. Nothing written.`,
                afterScan: 'The scan lists every duplicate, with what a fix would keep and take out.',
                found: (groups: number, fixable: number, left: number) =>
                    groups === 0
                        ? 'No archetype is registered more than once.'
                        : `${count(groups, { one: 'duplicate', other: 'duplicates' })}: ${formatNumber('en', fixable)} ready to fix, ${formatNumber('en', left)} left as found.`,
                written: 'Written. Scan now to see what is left.',
                staged: 'Staged: written before the next start.',
                nothing: 'Nothing to fix.',
                running:
                    'FXServer is running: stage the fix for the next restart, or stop it and fix at once.',
                ready: 'Ready: the original of every file changed is kept.',
            },
            left: {
                title: (left: number) =>
                    `Why ${count(left, { one: 'duplicate is', other: 'duplicates are' })} left, and what changes that`,
                hint: 'A duplicate can have several reasons. Two of them are yours to decide.',
                nothing: 'Nothing to decide',
                below: 'Settled by hand, from the list below',
                escrowed: {
                    title: 'In a resource under the asset escrow',
                    text: 'Its author ships the fix. Changing such a resource is yours to allow: Observer keeps its original, as for any file.',
                    control: 'Change escrowed resources',
                },
                differ: {
                    title: 'The copies differ',
                    text: 'The game uses the last copy registered. A fix keeps that one and takes the others out, which changes nothing only if the prediction of the order is right.',
                    control: 'Fix them too, keeping the latest copy',
                },
                manifest: {
                    title: 'Listed by a map manifest',
                    text: 'A .ymf or a _cache_y.dat names both files, which may load only with the maps that need them. Left on purpose.',
                },
                byHand: {
                    title: 'Several resources, a contested name, an interior or a file that cannot be written',
                    text: 'Stopping one of two resources, renaming a file or fixing a folder is not a change a tool should make by itself.',
                },
            },
        },
        hub: {
            lead: 'Every tool reads first, shows what it would change, and keeps the original of each file it changes.',
            show: 'Show',
            filters: {
                all: (tools: number) => `All ${formatNumber('en', tools)}`,
                attention: (tools: number) => `Needs attention ${formatNumber('en', tools)}`,
                never: (tools: number) => `Never run ${formatNumber('en', tools)}`,
            },
            running:
                'FXServer is running. Tools read at any time and write only while it is stopped: a fix you prepare now is staged, and written before the next start.',
            kinds: { assets: 'assets', server: 'server', resources: 'resources' },
            open: 'Open',
            list: 'See the list',
            noneShown: 'No tool is in that state.',
            neverScanned: 'Not scanned yet',
            noStart: 'No start seen since Observer started',
            noStartLong:
                'Observer has not started FXServer since it started itself. This list fills from what FXServer prints as it starts its resources.',
            fromStart: (when: string) => `from what FXServer said at the start of ${when}`,
            breadcrumb: 'Breadcrumb',
            search: 'Resource or file',
            noMatch: 'Nothing matches.',
            more: (rows: number) => `Show more, ${formatNumber('en', rows)} left`,
            truncated: 'FXServer warned of more than Observer keeps.',
            columns: {
                resource: 'Resource',
                file: 'File',
                size: 'Size',
                memory: 'Memory',
                asked: 'Asked for as',
                named: 'Named in',
            },
            archetypes: {
                about: 'Two files define the same prop, vehicle, weapon or ped. The client warns and keeps one.',
                none: 'No duplicate',
                found: (groups: number, fixable: number) =>
                    `${count(groups, { one: 'duplicate', other: 'duplicates' })} · ${formatNumber('en', fixable)} ready to fix`,
                fixed: (fixed: number, left: number) =>
                    left === 0
                        ? `${count(fixed, { one: 'duplicate', other: 'duplicates' })} fixed`
                        : `${formatNumber('en', fixed)} fixed · ${formatNumber('en', left)} left as found`,
                scanned: (when: string, took: string, resources: number) =>
                    `scanned ${when} · ${took} · ${count(resources, { one: 'resource', other: 'resources' })}`,
                review: 'Review and fix',
                again: 'Scan again',
            },
            heavy: {
                title: 'Heavy assets',
                about: 'Models and textures FXServer finds too heavy to stream well, as it says when their resource starts.',
                long: 'FXServer measures every streamed file as it starts a resource, and warns of those that take much memory: past a size, it says they can keep models from loading. This is that list, heaviest first.',
                none: 'FXServer warned of none',
                found: (files: number, oversized: number) =>
                    oversized === 0
                        ? count(files, { one: 'heavy file', other: 'heavy files' })
                        : `${count(files, { one: 'heavy file', other: 'heavy files' })} · ${formatNumber('en', oversized)} oversized`,
                count: (files: number) => count(files, { one: 'heavy file', other: 'heavy files' }),
                onlyOversized: 'Oversized only',
                oversized: 'Oversized',
                size: (mib: string) => `${mib} MiB`,
                memory: { physical: 'Physical', virtual: 'Virtual' },
                next: 'Observer makes texture dictionaries (.ytd) lighter, on FiveM for GTAV Legacy: tick them above. Models (.ydr, .ydd, .yft) are not rewritten; a model is made lighter in a modelling tool.',
            },
            cfg: {
                title: 'cfg check',
                about: 'Lines of the cfg that start a resource the folder does not hold, set the same thing twice, or work against Observer.',
                none: 'Nothing to fix',
                unread: 'The cfg is not read yet',
                unheld: (lines: number) =>
                    `${count(lines, { one: 'line starts', other: 'lines start' })} a resource that is not there`,
                found: (findings: number) =>
                    `${count(findings, { one: 'check', other: 'checks' })} to look at`,
                source: (file: string) => `${file}, read when this page opened`,
                open: 'Open in the editor',
            },
            missing: {
                title: 'Missing files',
                about: 'Files a manifest names that its resource does not ship: the client asks for them and gets nothing.',
                long: 'As it starts a resource, FXServer says which files its manifest names that are not in its folder. A script that is missing never runs; a data file that is missing is asked for by every client that joins.',
                none: 'FXServer found every file',
                found: (files: number, resources: number) =>
                    `${count(files, { one: 'file', other: 'files' })} missing in ${count(resources, { one: 'resource', other: 'resources' })}`,
                count: (files: number) => count(files, { one: 'missing file', other: 'missing files' }),
                named: (manifest: string, line: string) => `${manifest}:${line}`,
                next: 'Each is fixed in its resource: put the file back, or take its line out of the manifest.',
            },
            readiness: {
                about: 'What in the resources and the cfg will not pass as is on FiveM for GTAV Enhanced, and what to do.',
                none: 'Nothing to change',
                found: (blocking: number, convert: number, check: number) =>
                    `${formatNumber('en', blocking)} blocking · ${formatNumber('en', convert)} to convert · ${formatNumber('en', check)} to check`,
                source: (resources: number, when: string, elapsed: string) =>
                    `in ${count(resources, { one: 'resource', other: 'resources' })} · read ${when}, in ${elapsed}`,
                notRead: 'Not read since Observer started',
                open: 'Open the report',
                readNow: 'Read now',
            },
            staged: {
                title: 'Staged for the next restart',
                none: 'Nothing staged. A fix prepared while FXServer runs waits here, and is written before the next start.',
                fix: (fixes: number, tool: string, by: string, when: string) =>
                    `${count(fixes, { one: 'fix', other: 'fixes' })} of ${tool}, staged by ${by} on ${when}.`,
                written:
                    'Before the next start, the folder is scanned again: the fix is written if the scan plans the same, and dropped if not.',
                drop: 'Drop it',
            },
            beforeStart: {
                title: 'Before each start',
                label: (tool: string) => `${tool} before each start`,
                modes: { off: 'Off', report: 'Report', fix: 'Fix' } satisfies Record<ToolMode, string>,
                hint: 'What each tool does before FXServer starts. Changing it asks for your password; a start never waits for a tool longer than the time it is given.',
            },
            runs: {
                title: 'Latest runs',
                none: 'No run yet.',
                run: (tool: string, mode: string) => `${tool} · ${mode}`,
                audit: 'Every run that wrote, in the audit log',
            },
        },
        readiness: {
            title: 'Enhanced readiness',
            titleEnhanced: 'Left to finish on Enhanced',
            lead: 'What in this server’s resources and cfg will not pass as is on FiveM for GTAV Enhanced, resource by resource, and what to do. Observer only reads: nothing in the server folder changes.',
            leadEnhanced:
                'This server runs FiveM for GTAV Enhanced. What follows still works the Legacy way, or not at all: each finding says what to do, and where it comes from.',
            readAgain: 'Read again',
            reading: 'Reading the server folder…',
            read: (when: string, resources: number, files: number, elapsed: string) =>
                `Read at ${when} · ${count(resources, { one: 'resource', other: 'resources' })}, ${count(files, { one: 'script or page', other: 'scripts and pages' })} in ${elapsed}`,
            severities: {
                blocking: 'Blocking',
                convert: 'To convert',
                check: 'To check',
            } satisfies Record<ReadinessSeverity, string>,
            severityHints: {
                blocking: 'Does not work on Enhanced as it is',
                convert: 'Has to be converted or migrated',
                check: 'May behave differently: look first',
            } satisfies Record<ReadinessSeverity, string>,
            chipCount: (findings: number, severity: string) =>
                `${formatNumber('en', findings)} ${severity.toLowerCase()}`,
            server: 'Server and cfg',
            serverMeta: 'The cfg, the files it runs, the launch settings and the server folder',
            serverNone: 'Nothing in the cfg, the launch settings or the server folder.',
            resources: 'Resources',
            resourcesMeta: (found: number, read: number) =>
                `${formatNumber('en', found)} of ${formatNumber('en', read)} with findings`,
            show: 'Show',
            all: 'All',
            rule: 'Rule',
            allRules: 'All rules',
            startedOnly: 'Started only',
            search: 'Resource or file',
            noMatch: 'Nothing matches.',
            none: 'No resource has anything to change.',
            notStarted: 'not started',
            more: (resources: number) =>
                `Show more, ${count(resources, { one: 'resource', other: 'resources' })} left`,
            morePlaces: (places: number) => `${formatNumber('en', places)} more`,
            fewerPlaces: 'Show fewer',
            launchSettings: 'launch settings',
            resourceFolder: 'resource folder',
            docs: 'Cfx.re docs',
            measured: 'Measured on cfx-server, 4 December 2026',
            notMeasured:
                'Not measured for this type: cfx-server reported AUDIO_GAMEDATA and AUDIO_DYNAMIXDATA files missing.',
            rules: {
                streamFolder: {
                    title: 'Gen8 assets in stream/',
                    todo: 'Convert them with Alchemist into stream_enhanced/. stream/ still loads while stream_enhanced/ is missing, but it is deprecated.',
                },
                escrowed: {
                    title: 'Protected by the asset escrow',
                    todo: 'The asset escrow is not implemented on Enhanced yet. Ask its author for an Enhanced release. Its scripts are encrypted, so nothing else of it is checked here.',
                },
                csharpScript: {
                    title: 'C# script built for Mono',
                    todo: 'Mono is replaced by .NET on Enhanced: rebuild it with the .NET 10 SDK.',
                },
                builder: {
                    title: 'The resource is a builder',
                    todo: 'Resources can no longer be builders. Build ahead of time and ship the output.',
                },
                needsBuilder: {
                    title: 'Built when the server starts',
                    todo: 'cfx-server ships neither yarn nor webpack, and resources can no longer be builders: build it beforehand and drop the dependency.',
                },
                kvpScript: {
                    title: 'Stores key-value data on the server',
                    todo: 'Its values live in the server’s key-value database: migrate it with kvdb-migrator before the first start on Enhanced.',
                },
                mumbleNative: {
                    title: 'Calls Mumble natives',
                    todo: 'Mumble is deprecated in favour of the new voice system.',
                },
                nuiCallbacks: {
                    title: 'Registers NUI callbacks',
                    todo: 'Strict mode is on by default: only this resource’s own UI may call them. Add nui_callback_strict_mode ’false’ to its manifest if another UI must.',
                },
                nuiOtherResource: {
                    title: 'UI calls another resource’s callback',
                    todo: 'Strict mode refuses it on Enhanced. Move the call behind an export of that resource, or opt it out of strict mode.',
                },
                deprecatedNative: {
                    title: 'Native with no effect',
                    todo: 'cfx-server says it is deprecated and has no effect. Use SetEntityDistanceCullingRadius on entities instead.',
                },
                audioDataFile: {
                    title: 'Gen8 audio data',
                    todo: 'cfx-server reported this data file missing, where FXServer loads its .rel file. It needs an Enhanced version.',
                },
                kvpDatabase: {
                    title: 'Key-value database to migrate',
                    todo: 'Run kvdb-migrator on it once, before the first start on Enhanced.',
                },
                onesyncMode: {
                    title: 'OneSync not in big mode',
                    todo: 'Enhanced runs OneSync in big mode only: set OneSync to On in the launch settings. Observer sets it at every launch, over the cfg.',
                },
                endpoints: {
                    title: 'A second endpoint',
                    todo: 'Enhanced takes one endpoint per endpoint_add_tcp and endpoint_add_udp: keep one.',
                },
                removedConvar: {
                    title: 'Removed setting',
                    todo: 'It no longer exists on Enhanced: remove the line.',
                },
                noEffectConvar: {
                    title: 'Setting with no effect',
                    todo: 'Kept for compatibility, it does nothing: remove the line.',
                },
                replacedConvar: {
                    title: 'Setting with a replacement',
                    todo: 'It has no effect on Enhanced: set its replacement instead.',
                },
                devMode: {
                    title: 'Developer mode through moo',
                    todo: 'Removed: set sv_devMode true in the cfg instead.',
                },
                commandNotFound: {
                    title: 'Command cfx-server does not know',
                    todo: 'cfx-server refuses the line with “Command not found”: remove it.',
                },
                poolNotAllowed: {
                    title: 'Pool that cannot grow',
                    todo: 'cfx-server refuses to increase this pool: remove the line.',
                },
                gameBuild: {
                    title: 'Older game build',
                    todo: 'Enhanced supports only the latest game build, loaded by default; sv_enforceGameBuild 1 loads the base game.',
                },
            } satisfies Record<ReadinessRule, { title: string; todo: string }>,
            replaced: (convar: string | null) =>
                convar === 'sv_useAccurateSends'
                    ? 'Deprecated: set sv_syncTickRate instead, from 1 to 120 (60 by default).'
                    : convar === 'sv_protectServerEntities'
                      ? 'Not implemented on Enhanced: use sv_entityLockdown. cfx-server’s own message says orphan mode.'
                      : null,
            webpackConfig:
                'It names a webpack config, which nothing builds on Enhanced: ship the built files with it.',
            notes: {
                cfgUnread:
                    'The cfg could not be read: every resource counts as started, and none of its lines is checked.',
                cfgIncomplete: 'A file the cfg runs was not read: what it sets is not checked.',
                fileTooLarge: 'A script or page over 8 MiB was not read.',
                folderTooLarge: 'A resource folder holds more files than are read.',
                manifestUnreadable: 'A manifest could not be read: its scripts are not checked.',
                manifestNotFollowed:
                    'A manifest names its scripts in a way Observer does not follow: some may be missed.',
            } satisfies Record<ReadinessNoteKind, string>,
            notesTitle: (notes: number) =>
                count(notes, { one: 'limit of this report', other: 'limits of this report' }),
            unchecked: {
                title: 'Not checked here',
                items: [
                    'Player IDs are reused as soon as a player leaves.',
                    'OneSync big mode only sends a player’s connect and drop events in range.',
                    'State bags fire only for entities that exist, and replicate only what is set.',
                    'Remote commands no longer return the log: PrintRemoteCommandLog does.',
                    'Pure mode is always on: no graphic mods.',
                ],
                said: 'These depend on what the scripts do at run time. Cfx.re lists them in',
                page: 'What’s Changed in FiveM for GTAV Enhanced',
            },
        },
        groups: {
            title: 'Groups',
            meta: (total: number) => count(total, { one: 'duplicate', other: 'duplicates' }),
            noReport: 'No report yet: Scan now lists every archetype registered more than once.',
            none: 'No archetype is registered more than once.',
            search: 'Search names, hashes, resources and files',
            actionFilters: 'Filter by action',
            reasonFilters: 'Filter by reason',
            noMatch: 'No group matches the search and filters.',
            caption: 'Archetypes registered more than once, with their copies and what the tool does',
            archetype: 'Archetype',
            copies: 'Copies',
            difference: 'Difference',
            action: 'Action',
            sameFile: 'one file',
            escrowed: 'escrowed',
            kept: 'kept',
            removed: 'taken out',
            entry: (index: number) => `entry #${index}`,
            archetypeTypes: { base: null, time: 'time archetype', mlo: 'interior' } satisfies Record<
                ArchetypeType,
                string | null
            >,
            item: (kind: string, position: number, line: number) =>
                `${kind} item #${position}, line ${formatNumber('en', line)}`,
            modelInfoKinds: { weapon: 'weapon', vehicle: 'vehicle', ped: 'ped' } satisfies Record<
                ModelInfoKind,
                string
            >,
            differences: {
                identical: 'Identical',
                minor: 'Draw distances and bounds',
                major: 'Differs',
            } satisfies Record<Difference['kind'], string>,
            actions: { fixed: 'Fixed', toFix: 'To fix', left: 'Left' },
            keeps: (kept: number, removed: number[]) =>
                `Keeps copy ${kept}, takes out ${removed.length === 1 ? 'copy' : 'copies'} ${list(removed.map(String))}.`,
            reasons: {
                definitionsDiffer: 'Copies differ',
                severalResources: 'Several resources',
                escrowed: 'Escrowed',
                interior: 'Interior',
                mixedSources: '.ytyp and .meta',
                contested: 'Name contested',
                manifestDependent: 'Listed by a manifest',
                notWritable: 'Cannot be changed',
                excluded: 'Excluded',
            } satisfies Record<LeaveReason['kind'], string>,
            reason: (reason: LeaveReason) => leaveReasonText(reason),
            shown: (shown: number, total: number) =>
                shown === total
                    ? `${count(total, { one: 'group', other: 'groups' })} shown`
                    : `${formatNumber('en', shown)} of ${count(total, { one: 'group', other: 'groups' })} shown`,
            showMore: 'Show more',
            truncated: (listed: number, total: number) =>
                `The report lists the first ${formatNumber('en', listed)} of ${count(total, { one: 'group', other: 'groups' })}.`,
        },
        report: {
            label: 'What the scan read',
            resources: (found: number, started: number, client: number, escrowed: number) =>
                `${count(found, { one: 'resource', other: 'resources' })}: ${formatNumber('en', started)} predicted to start, ${formatNumber('en', client)} sent to clients, ${formatNumber('en', escrowed)} of those escrowed`,
            ytyp: (loaded: number, shadowed: number, unreadable: number) =>
                `.ytyp files: ${formatNumber('en', loaded)} loaded, ${formatNumber('en', shadowed)} shadowed, ${formatNumber('en', unreadable)} unreadable`,
            modelInfo: (loaded: number, unreadable: number) =>
                `Model-info .meta files: ${formatNumber('en', loaded)} loaded, ${formatNumber('en', unreadable)} unreadable`,
            registrations: (value: number) =>
                count(value, { one: 'archetype registered', other: 'archetypes registered' }),
            took: (time: string) => `read in ${time}`,
            shadowed: (value: number) => `Shadowed files (${formatNumber('en', value)})`,
            shadowedHint: 'Clients load another file of the same name in their place.',
            shadowedBy: (path: string, resource: string) => `loaded instead: ${path} in ${resource}`,
            unreadable: (value: number) => `Unreadable files (${formatNumber('en', value)})`,
            unreadableHint: 'The archetypes these files define are unknown.',
            problem: (problem: FileProblem) => fileProblemText(problem),
            notes: (value: number) => `Notes (${formatNumber('en', value)})`,
            notesHint:
                'What limits the prediction of which resources start and which files the clients load.',
            noteKinds: {
                orderNotGuaranteed:
                    'This system lists folders in no set order: which of two stream files of the same name FXServer sends may differ from the prediction.',
                cfgIncomplete:
                    'A file the cfg runs was not read: the resources it starts or stops are missing.',
                allResources:
                    'No cfg was read: every resource FXServer accepts is taken as started, in name order.',
                unsupportedGame: 'The cfg runs another game than GTA V: the tool does nothing there.',
                missingResource: 'The cfg names a resource FXServer does not find.',
                missingDependency: 'A resource depends on one FXServer does not find, and does not start.',
                dependencyNotStarted: "A resource's dependency does not start, so neither does it.",
                constraintNotChecked:
                    'A dependency on the server itself, which only FXServer decides, is taken as met.',
                duplicateResourceName:
                    'Two resource folders have the same name: FXServer uses the first one found.',
                noManifest: 'A resource folder has no fxmanifest.lua or __resource.lua, and never starts.',
                manifestRefused: 'FXServer refuses this manifest, so the resource never starts.',
                manifestEncrypted:
                    'The manifest is encrypted by the asset escrow: its dependencies and data files are unknown.',
                manifestUnreadable: 'The manifest could not be read.',
                manifestNote: 'The manifest uses something the tool does not follow.',
                rpfInStream: 'An .rpf in stream/, which the client refuses.',
                rpfDataFile:
                    'An RPF_FILE data file, whose archive may define archetypes the tool does not see.',
                dataFileMissing: 'A model-info data file names no file the resource ships.',
                dataFileMismatch: "A model-info data file's type differs from the file's own.",
                folderTooLarge:
                    'A folder holds more entries than the tool lists: what lies past them is unknown.',
                referenceUnreadable:
                    'A .ymf manifest or _cache_y.dat could not be read: the files it names are unknown.',
                baseGameUnseen:
                    "The archetypes of GTA V itself and of Rockstar's updates are not read: a resource that defines one of them again is not seen.",
            } satisfies Record<ToolNoteKind, string>,
            found: (times: number) => `found ${count(times, { one: 'time', other: 'times' })}`,
            more: (value: number) => `and ${formatNumber('en', value)} more`,
        },
        textures: {
            title: 'Make textures lighter',
            about: 'Tick the texture dictionaries to make lighter, and pick the longest side a texture keeps. Each texture over it is halved until it fits, in its own format, its mips made again; the others keep their pixels. Nothing is written before the next start of FXServer, and each file is kept as it was, for an undo.',
            side: 'Longest side',
            pixels: (side: number) => `${formatNumber('en', side)} px`,
            ticked: (files: number) => count(files, { one: '.ytd ticked', other: '.ytd ticked' }),
            noneTicked: 'Tick a .ytd in the list to plan it.',
            tooMany: (files: number, most: number) =>
                `${count(files, { one: '.ytd ticked', other: '.ytd ticked' })}: a plan takes ${formatNumber('en', most)} at most.`,
            tick: (file: string) => `Make ${file} lighter`,
            tickAll: 'Tick every .ytd shown',
            plan: 'Plan',
            planned: (textures: number, files: number) =>
                textures === 0
                    ? 'Nothing to make lighter in the files ticked.'
                    : `${count(textures, { one: 'texture', other: 'textures' })} to halve in ${count(files, { one: 'file', other: 'files' })}.`,
            report: 'Latest plan',
            reportMeta: (side: string, when: string) => `${side} · planned ${when}`,
            caption:
                'The files planned, the textures each makes smaller, and the memory each takes before and after',
            file: 'File',
            textures: 'Textures over the side',
            weight: 'Memory',
            weighs: (before: string, after: string) => `${before} → ${after}`,
            texture: (width: number, height: number, newWidth: number, newHeight: number) =>
                `${width}×${height} → ${newWidth}×${newHeight}`,
            kept: (width: number, height: number) =>
                `${width}×${height}, kept: Observer does not encode its format`,
            left: {
                notFound:
                    'Not found: its resource, or the file in its stream folder, is not in the server folder now.',
                notYtd: 'Not a texture dictionary.',
                escrowed: "FiveM's escrow protects its resource: Observer does not change it.",
                linked: 'Reached through a link or a junction: Observer does not write there.',
                refused: 'A path Observer never writes.',
                enhanced:
                    'Laid out for GTAV Enhanced: Observer does not rewrite that layout until it is measured.',
                unreadable: 'Could not be read.',
                small: 'No texture is over the side.',
                notReducible: 'Its textures over the side are in formats Observer does not encode.',
                noGain: 'Would not take less memory as Observer writes it: left as it is.',
            } satisfies Record<TextureLeft['kind'], string>,
            totals: (textures: number, files: number, saved: string) =>
                `${count(textures, { one: 'texture', other: 'textures' })} in ${count(files, { one: 'file', other: 'files' })}, ${saved} less memory`,
            stage: 'Write before the next start',
            staged: (by: string, when: string) =>
                `Staged by ${by} ${when}: written before FXServer next starts, if the files are still as planned.`,
            stagedNow: (textures: number) =>
                `${count(textures, { one: 'texture', other: 'textures' })} will be made lighter before the next start of FXServer.`,
            otherStaged: 'An earlier plan is staged: writing this one takes its place.',
            dropped: 'A start dropped this plan unwritten, as its files changed since: plan them again.',
            written: (files: number, when: string) =>
                `Written in ${count(files, { one: 'file', other: 'files' })} before the start of ${when}.`,
            unstage: 'Drop',
            enhanced:
                'Observer does not rewrite the textures of FiveM for GTAV Enhanced yet: their layout is not measured.',
        },
        changes: {
            title: 'Files changed',
            backups: (bytes: string) => `Backups take ${bytes}`,
            none: 'No file is changed. Each fix shows here, with the backup of the file as it was.',
            caption: 'Files the tool changed, with the copies taken out and their backups',
            file: 'File',
            entries: 'Copies taken out',
            backup: 'Backup',
            changed: 'Changed',
            actions: 'Undo',
            copyBackup: (path: string) => `Copy the backup's name of ${path}, under data/tools/backups`,
            pending: 'Being written',
            notYet: 'not yet',
            keptHere: (index: number) => `kept: #${index} in this file`,
            keptIn: (path: string, index: number) => `kept: ${path} #${index}`,
            showAll: (value: number) => `Show all ${formatNumber('en', value)}`,
            showFewer: 'Show fewer',
            undo: 'Undo',
            undoAll: 'Undo all',
            undoFile: (path: string) => `Undo the change of ${path}`,
            runs: 'Open changes by run',
            run: (id: number, files: number, removals: number) =>
                `Run ${id}: ${count(files, { one: 'file', other: 'files' })}, ${count(removals, { one: 'copy', other: 'copies' })} taken out`,
            undoRun: (id: number) => `Undo run ${id}`,
            elsewhere:
                "Some files lie in another server folder than the launch settings'. Undo all leaves them: undo them by file or by run, in their own folder.",
            unreachable:
                'Its folder is gone, or is another folder now: no undo reaches it. Copy its backup back by hand.',
            undone: (files: number) =>
                files === 0
                    ? 'Nothing was put back.'
                    : `Put back ${count(files, { one: 'file', other: 'files' })}. FXServer loads them the next time it starts their resources.`,
            closed: 'Recently closed',
            closedCaption: 'Changes closed in the last 30 days, the latest first',
            closeReasons: {
                undone: 'Undone',
                healed: 'Healed',
                stale: 'Changed by someone else',
                restored: 'Put back outside Observer',
                abandoned: 'Never written',
            } satisfies Record<ToolCloseReason, string>,
            halved: (levels: number) =>
                levels === 1 ? 'sides halved' : `sides halved ${formatNumber('en', levels)} times`,
            textures: {
                none: 'No texture is made lighter. Each plan written shows here, with the backup of the file as it was.',
                caption:
                    'Texture dictionaries Observer made lighter, with the textures halved and their backups',
                entries: 'Textures made smaller',
                run: (id: number, files: number, textures: number) =>
                    `Run ${id}: ${count(files, { one: 'file', other: 'files' })}, ${count(textures, { one: 'texture', other: 'textures' })} halved`,
            },
            formats: {
                ytyp: '.ytyp',
                modelInfo: 'model-info .meta',
                ytd: 'texture dictionary',
            } satisfies Record<ToolFileFormat, string>,
        },
        settings: {
            atStartModes: { off: 'Off', report: 'Report', fix: 'Fix' } satisfies Record<ToolMode, string>,
            differencesModes: {
                identical: 'Identical only',
                keepLatest: 'Keep the latest copy',
            } satisfies Record<Differences, string>,
            escrowedModes: { skip: 'Skip', allow: 'Allow' } satisfies Record<EscrowPolicy, string>,
            excludedInvalid: 'Each name is 1 to 255 characters without / or \\, and 1,000 names at most.',
            saved: 'Settings saved. The next scan, fix and start use them.',
            changedElsewhere:
                'These settings were changed in another session since you opened them. Discard your changes to see theirs, then make yours again.',
        },
    },
    server_state: {
        states: {
            stopped: 'Stopped',
            starting: 'Starting',
            online: 'Online',
            degraded: 'Degraded',
            hung: 'Not responding',
            stopping: 'Stopping',
            crashed: 'Crashed',
            crashLoop: 'Crash loop',
        } satisfies Record<ServerState, string>,
        started: (by: string) => `Started by ${by}.`,
        stopped: (by: string) => `Stopped by ${by}.`,
        stopping: (by: string) => `Stopped by ${by}: resources are told first, then FXServer quits.`,
        restarting: (by: string) =>
            `Restarting, as ${by} asked: resources are told first, then FXServer quits and starts again.`,
        restarted: (by: string) => `Restarted by ${by}.`,
        restartingOnSchedule:
            'Restarting on schedule: resources are told first, then FXServer quits and starts again.',
        restartedOnSchedule: 'Restarted on schedule.',
        restartingAsPlanned: (by: string) =>
            `Restarting, as ${by} planned: resources are told first, then FXServer quits and starts again.`,
        restartedAsPlanned: (by: string) => `Restarted as ${by} planned.`,
        observer: 'Observer',
        // Someone at the host's own status window, who signs in to nothing.
        local: 'someone at the host',
        recovery: 'Started again after a failure.',
        ready: 'Ready: its HTTP endpoint answers and the observer bridge reports in.',
        recovered: 'Healthy again.',
        unhealthy: (problems: string[]) => `Degraded: ${list(problems)}.`,
        problems: healthProblems,
        hangNoHeartbeat:
            'Not responding: the observer bridge does not report in. Its main loop is stuck, or its start stopped starting resources.',
        hangNoHttp: 'Not responding: its HTTP endpoint stopped answering.',
        hangAdvice: (minutes: number) =>
            `FXServer stayed silent for ${count(minutes, { one: 'minute', other: 'minutes' })}, the delay set under Server → Hang detection. While it starts, each resource it starts counts as a sign of life, and the console names the last one. A resource that takes longer than the delay, as a clothing pack can on a first start, needs it raised there, or hang detection turned off for that start.`,
        openHang: 'Open hang detection',
        exited: (description: string) => `FXServer exited: ${description}.`,
        fatalError: (message: string) => `FXServer reported a fatal error: ${message}`,
        bindError: (address: string) => `${address} is already in use by another program.`,
        licenceRejected: 'The licence key was refused. FXServer stays stopped until someone starts it again.',
        consoleQuit: (by: string) => `${by} typed quit in the console.`,
        shutdown: 'Observer is stopping, and FXServer with it.',
        crashLoop: (failures: number) =>
            `${count(failures, { one: 'failure', other: 'failures' })} in a row: automatic restarts are off until someone starts FXServer.`,
        spawnFailed: (reason: SpawnFailure) => `FXServer could not start: ${spawnFailures[reason]}`,
        restartIn: (delay: string) => `Restarting in ${delay}.`,
    },
    controls: {
        label: 'Server actions',
        actions: 'Actions',
        start: 'Start',
        stop: 'Stop',
        restart: 'Restart',
        notPermitted: 'Your account cannot start, stop or restart FXServer.',
        unknown: 'The state of FXServer is not known yet.',
        notConfigured: 'FXServer has no launch settings yet.',
        invalid: 'The launch settings need fixing in Settings, under Launch.',
        noBuild: 'No build is selected: install or import one on the FXServer builds page.',
        running: 'FXServer is already running.',
        notRunning: 'FXServer is not running.',
        stopping: 'FXServer is stopping.',
        restartTitle: 'Restart FXServer?',
        stopTitle: 'Stop FXServer?',
        connected: (players: number) =>
            players === 0
                ? 'No player is connected.'
                : `${count(players, { one: 'player is', other: 'players are' })} connected. They will be disconnected.`,
        noticeFirst:
            'Resources receive observer:shuttingDown first, then FXServer quits; whatever does not end in 15 seconds is killed.',
        heldBy: (resources: string[]) =>
            `${list(resources)} ${resources.length === 1 ? 'holds' : 'hold'} the stop: FXServer quits once ${resources.length === 1 ? 'it has' : 'they have'} released it, or once the limit in the launch settings has passed.`,
        waiting: (resources: string[]) => `Waiting for ${list(resources)} to release the stop.`,
        quitsIn: (left: string) => `FXServer quits in ${left} at the latest.`,
        quitsNow: 'FXServer quits now.',
        quitNow: 'Quit now',
        quitNowTitle: 'Quit without waiting?',
        quitNowBody: (resources: string[]) =>
            `${list(resources)} ${resources.length === 1 ? 'has' : 'have'} not released the stop: what ${resources.length === 1 ? 'it is' : 'they are'} still saving may be lost.`,
        quitNowAudit: 'The audit log keeps who did, and the resources left behind.',
        confirmRestart: 'Restart',
        confirmStop: 'Stop server',
        keepStoppedTitle: 'Keep FXServer stopped?',
        keepStopped:
            'FXServer is not running. Stopping it cancels any automatic restart and leaves it stopped until someone starts it.',
        confirmKeepStopped: 'Keep it stopped',
        failed: (action: string, reason: string) => `${action} failed. ${reason}`,
        unavailable: (action: string, reason: string) => `${action} is not available. ${reason}`,
        dismiss: 'Dismiss',
    },
    console: {
        title: 'Console',
        gloss: 'FXServer output, live.',
        card: 'Console',
        search: 'Search the output',
        streams: 'Streams shown',
        kinds: {
            stdout: 'stdout',
            stderr: 'stderr',
            command: 'commands',
            observer: 'observer',
        } satisfies Record<LineKind, string>,
        observerTag: 'observer',
        stderrTag: 'stderr',
        link: {
            connecting: 'connecting',
            live: 'streaming',
            offline: 'offline',
            refused: 'reload needed',
        } satisfies Record<LinkState, string>,
        paused: 'paused',
        pause: 'Pause',
        resume: 'Resume',
        download: 'Download logs',
        output: (lines: number) => `FXServer output, ${count(lines, { one: 'line', other: 'lines' })}`,
        empty: 'No line matches the search and the streams shown.',
        nothingYet: 'FXServer has printed nothing yet.',
        gap: 'Earlier lines are no longer in Observer’s memory: the log files keep them.',
        restarted:
            'Observer restarted here: whatever the previous one printed after the line above is in the log files.',
        newLines: (lines: number) => count(lines, { one: 'new line', other: 'new lines' }),
        commandLabel: 'Command to send to FXServer',
        enterKey: 'Enter',
        send: 'to send',
        history: 'history',
        complete: {
            label: 'Suggestions',
            hint: 'complete',
            tabKey: 'Tab',
            escapeKey: 'Esc',
            kinds: {
                command: 'command',
                convar: 'convar',
                resource: 'resource',
            } satisfies Record<WordKind, string>,
            more: (value: number) =>
                `${formatNumber('en', value)} more: type more of the name to narrow them`,
            move: 'move',
            choose: 'fill in',
            close: 'close',
            shown: (value: number) => count(value, { one: 'suggestion', other: 'suggestions' }),
        },
        stopped: 'FXServer is stopped.',
        notRunning: 'FXServer is not running.',
        stopping: 'FXServer is stopping: it takes commands until it has quit.',
        stateUnknown: 'The state of FXServer is not known: Observer answers when you send.',
        readOnly: 'Read only: your account cannot send commands.',
        sent: (command: string) => `Sent: ${command}`,
        sentMasked: 'Sent. Its secret is masked in the console and the audit log.',
        pending: 'FXServer has not read the command yet: it runs when the server reads its console again.',
        busy: 'FXServer is not reading its console, so the command was not sent. Try again in a moment.',
        summary: (lines: number, errors: number) =>
            errors === 0
                ? count(lines, { one: 'new line', other: 'new lines' })
                : `${count(lines, { one: 'new line', other: 'new lines' })}, ${count(errors, { one: 'error', other: 'errors' })}`,
        unavailable: 'The console shows again once the live link is back.',
        logs: {
            title: 'Console log files',
            body: 'A file a day, continued in a new one past 256 MB, without colours. The oldest go after 14 days, or sooner once all of them pass 2 GB. The newest is first.',
            caption: 'Console log files, newest first',
            name: 'File',
            size: 'Size',
            modified: 'Last written',
            actions: 'Actions',
            download: (name: string) => `Download ${name}`,
            none: 'No log file yet.',
            loadFailed: 'The log files could not be listed.',
        },
    },
    resources: {
        title: 'Resources',
        lead: 'Every resource FXServer knows, as it stands now. What is started or stopped here lasts until the next restart: the cfg decides what starts with the server.',
        rescan: 'Rescan',
        filtersLabel: 'Which resources show',
        filters: {
            all: 'All',
            started: 'Started',
            stopped: 'Stopped',
            failed: 'Did not start',
            warned: 'With warnings',
        } satisfies Record<ResourceFilter, string>,
        find: 'Find a resource',
        noMatch: 'No resource matches.',
        none: 'FXServer knows no resource.',
        orderLabel: 'Order of the list',
        orders: { folder: 'By folder', cost: 'By server time' } satisfies Record<ListOrder, string>,
        cost: {
            about: (span: string) =>
                `Server time is how long the Lua threads of each started resource ran themselves, a second, over the last ${span}, as Debug times them.`,
            aboutCapture: (at: string) =>
                ` A resource whose threads Debug does not time shows its time in the profiler's capture of ${at}.`,
            threadsPage: 'Threads',
            figure: (ms: string) => `${ms} ms/s`,
            fromCapture: 'profiler',
            threads: (ms: string, span: string) =>
                `Its Lua threads ran ${ms} ms a second themselves, over the last ${span}.`,
            capture: (ms: string, at: string, ticks: string) =>
                `In the profiler's capture of ${at}, over ${ticks} ticks: ${ms} ms a second, its ticks and its events.`,
            paused: 'Its timing paused for a while: its threads ran at least that long.',
            doubt: 'A report of it held more time than its second could: the figure is in doubt.',
            ranked: 'Every folder',
            label: 'Server time',
        },
        states: {
            started: 'Started',
            starting: 'Starting',
            stopped: 'Stopped',
            stopping: 'Stopping',
            unknown: 'State unknown',
        } satisfies Record<ResourceState, string>,
        didNotStart: 'Did not start',
        folder: {
            started: (started: number, total: number) =>
                `${formatNumber('en', started)} of ${formatNumber('en', total)} started`,
            build: 'FXServer’s own',
        },
        verbs: { start: 'Start', stop: 'Stop', restart: 'Restart' } satisfies Record<ResourceVerb, string>,
        actionsOn: (name: string) => `Actions on ${name}`,
        consoleOnly: 'Console only',
        consoleOnlyTip:
            'Observer names a resource in a console command only by letters, digits, _, . and -. Start and stop this one from the console.',
        ago: (duration: string | null) => (duration === null ? 'just now' : `${duration} ago`),
        last: {
            started: 'started',
            stopped: 'stopped',
            restarted: 'restarted',
        } satisfies Record<LiveChangeKind, string>,
        // `stopped with ox_lib, 2 min ago`: the resource it depends on, which FXServer stopped first.
        happened: (what: string, by: string | null, along: string | null, ago: string) => {
            const how = [along !== null && `with ${along}`, by !== null && `by ${by}`]
                .filter((part) => part !== false)
                .join(' ');
            return how === '' ? `${what} ${ago}` : `${what} ${how}, ${ago}`;
        },
        couldNotStart: (ago: string) => `FXServer could not start it, ${ago}`,
        asked: {
            start: (by: string) => `start asked by ${by}`,
            stop: (by: string) => `stop asked by ${by}`,
            restart: (by: string) => `restart asked by ${by}`,
        } satisfies Record<ResourceVerb, (by: string) => string>,
        warnings: (value: number) => count(value, { one: 'warning', other: 'warnings' }),
        warned: (times: number) =>
            times === 1
                ? 'FXServer warned once as it started it:'
                : `FXServer warned ${formatNumber('en', times)} times as it started it:`,
        heavy: (files: number, oversized: number) => {
            const streamed = count(files, { one: 'streamed file is', other: 'streamed files are' });
            if (oversized >= files) {
                return `${streamed} oversized`;
            }
            return oversized === 0
                ? `${streamed} heavy`
                : `${streamed} heavy, ${formatNumber('en', oversized)} of them oversized`;
        },
        missing: (files: number) =>
            `${count(files, { one: 'file its manifest names is', other: 'files its manifest names are' })} missing`,
        otherWarnings: (value: number) =>
            `${count(value, { one: 'other warning', other: 'other warnings' })}, in the console`,
        restartTitle: (name: ReactNode): ReactNode => ['Restart ', name, '?'],
        stopTitle: (name: ReactNode): ReactNode => ['Stop ', name, '?'],
        restartStops: (dependants: number, name: ReactNode): ReactNode => [
            'When FXServer stops a resource, it stops every resource that depends on it too, and does not start them again. ',
            count(dependants, { one: 'started resource depends', other: 'started resources depend' }),
            ' on ',
            name,
            ':',
        ],
        stopStops: (dependants: number, name: ReactNode): ReactNode => [
            'When FXServer stops a resource, it stops every resource that depends on it too. ',
            count(dependants, { one: 'started resource depends', other: 'started resources depend' }),
            ' on ',
            name,
            dependants === 1 ? ' and stops with it:' : ' and stop with it:',
        ],
        again: (dependants: number, name: string) =>
            dependants === 1
                ? `Start it again once ${name} is back`
                : `Start them again once ${name} is back`,
        againHint: (dependants: number) =>
            dependants === 1
                ? 'Without it the resource stays stopped until someone starts it, or the server restarts.'
                : 'Without it they stay stopped until someone starts them, or the server restarts.',
        stayStopped: (dependants: number) =>
            dependants === 1
                ? 'It stays stopped until someone starts it, or the server restarts.'
                : 'They stay stopped until someone starts them, or the server restarts.',
        confirmRestart: (name: string, resources: number) =>
            resources > 1 ? `Restart ${formatNumber('en', resources)} resources` : `Restart ${name}`,
        confirmStop: (name: string, resources: number) =>
            resources > 1 ? `Stop ${formatNumber('en', resources)} resources` : `Stop ${name}`,
        rescanned: {
            nothing: 'FXServer read its folders again: nothing new.',
            found: (what: ReactNode): ReactNode => ['FXServer read its folders again: ', what, '.'],
            added: (value: number) => count(value, { one: 'new resource', other: 'new resources' }),
            more: (value: number) => `${formatNumber('en', value)} more`,
            changed: (value: number) => count(value, { one: 'changed manifest', other: 'changed manifests' }),
            and: ', and ',
        },
        ordering: {
            start: (name: string) => `Starting ${name}`,
            stop: (name: string) => `Stopping ${name}`,
            restart: (name: string) => `Restarting ${name}`,
        } satisfies Record<ResourceVerb, (name: string) => string>,
        rescanning: 'The rescan',
        orderFailed: (what: string, why: string) => `${what} did not go through. ${why}`,
        truncated: (listed: number) =>
            `FXServer knows more resources than the ${formatNumber('en', listed)} listed here.`,
        unavailable: 'The resources show again once the live link is back.',
        disk: {
            lead: 'FXServer is stopped. This is its server folder as FXServer would read it at its next start: none of these resources runs.',
            build: 'The build’s own resources show once it runs.',
            readAgain: 'Read again',
            readFailed: 'The server folder could not be read.',
            filters: {
                all: 'All',
                starts: 'Start with the cfg',
                notStarted: 'Not started',
                problems: 'Problems',
            } satisfies Record<DiskFilter, string>,
            notRunning: 'Not running',
            starts: {
                starts: 'Starts with the cfg',
                notStarted: 'The cfg does not start it',
                refused: 'FXServer refuses its manifest',
                noManifest: 'No fxmanifest.lua: FXServer does not load it',
                duplicate: 'Another folder has its name: FXServer loads the one it finds first',
            } satisfies Record<DiskStart, string>,
            folder: (starts: number, total: number) =>
                `${formatNumber('en', starts)} of ${formatNumber('en', total)} start`,
            cfg: {
                incomplete:
                    'The cfg runs a file Observer could not read: more may start than this list says.',
                unreadable: 'The cfg could not be read, so what starts is not known.',
            } satisfies Record<Exclude<DiskCfg, 'read'>, string>,
            missing: (names: string[]) =>
                `The cfg starts ${list(names)}, which no folder holds: FXServer will say it cannot find ${names.length === 1 ? 'it' : 'them'}.`,
            truncated: (listed: number) =>
                `The folder holds more resources than the ${formatNumber('en', listed)} listed here.`,
            none: 'The server folder holds no resource.',
            problems: {
                launchNotConfigured:
                    'Set the server up first: its resources show here once Observer knows its folder.',
                folderUnreadable:
                    'The server folder could not be read: its resources show once FXServer runs.',
                unsupportedGame:
                    'Observer reads the folders of GTA V servers only: this server’s resources show once FXServer runs.',
            } satisfies Record<DiskProblem, string>,
        },
        empty: {
            stopped: {
                title: 'The server is not running',
                text: 'Its resources show here once it has started and run its cfg.',
            },
            starting: {
                title: 'The server is starting',
                text: (up: number | null, total: number | null) => {
                    if (up === null) {
                        return 'Its resources show here once its cfg has run.';
                    }
                    return total === null
                        ? `Its resources show here once its cfg has run: ${count(up, { one: 'is', other: 'are' })} up so far.`
                        : `Its resources show here once its cfg has run: ${formatNumber('en', up)} of ${formatNumber('en', total)} are up so far.`;
                },
            },
            unreported: {
                title: 'FXServer has not listed its resources',
                text: 'The list comes from Observer’s bridge once the cfg has run. If it stays away, the bridge is not reporting: the Overview says what the server is doing.',
            },
        },
    },
    notFound: {
        title: 'This page does not exist.',
        back: 'Back to the panel',
    },
    forbidden: {
        title: 'Not allowed',
        gloss: 'This page is not for your account.',
        body: (permission: string) =>
            `It needs a permission your account does not hold: ${permission}. Whoever manages users can grant it.`,
        anyOf: (names: string[]) =>
            `It needs one of these permissions, which your account does not hold: ${new Intl.ListFormat('en', { type: 'disjunction' }).format(names)}. Whoever manages users can grant one.`,
        ownerOnly:
            'Only the owner opens this page: how FXServer starts decides what runs on the host, which no permission grants.',
        back: 'Open my account',
    },
    signIn: {
        home: 'Observer, home',
        preferences: 'Language and theme',
        copyright: (year: number) => `© ${year} Observer`,
        stage: {
            title: 'Your server, live',
            live: 'Live',
            marker: 'Scheduled restarts',
            fact: 'Restarts on time.',
            factTone: 'Announced first.',
            factBody: {
                before: 'Restarts follow the schedule you set, in your time zone, daylight saving included. Before each one, your resources receive ',
                code: 'observer:restartScheduled',
                after: ' at every warning step, from 30 minutes down to 1, so they can warn players and save what they must.',
            },
            tick: { name: 'svMain', value: '6.8 ms' },
            players: { name: 'players', value: '187 / 256' },
            events: 'Latest events',
            sample: 'Sample data',
            ticker: 'Latest events on Main server, sample data',
            observer: 'Observer',
            ownerInitials: 'BA',
            samples: {
                user: { title: 'New sub-user', detail: 'kenji · Moderator', figure: '+1', time: '16:09' },
                crash: {
                    title: 'Crash recovered',
                    detail: 'lua54 · dump saved',
                    figure: '12 s',
                    time: '14:04',
                },
                hitch: {
                    title: 'Hitch analysed',
                    detail: 'svMain · I/O bound',
                    figure: '412 ms',
                    time: '13:40',
                },
                build: { title: 'Build applied', detail: 'probation passed', figure: '37872', time: '06:10' },
                restart: {
                    title: 'Restart done',
                    detail: 'on schedule, warned',
                    figure: '41 s',
                    time: '06:00',
                },
            },
        },
    },
    login: {
        eyebrow: 'Sign in',
        title: 'Welcome back.',
        tone: 'Observer keeps watch, signed in or not.',
        lead: "Sign in to get back to your server's console, schedule and metrics.",
        form: 'Sign in to Observer',
        username: 'Username',
        password: 'Password',
        forgot: 'Forgot your password?',
        forgotTitle: 'Ask for a temporary password',
        forgotBody: {
            before: 'Accounts are managed by the server owner, or someone they allow to manage users. They can reset your password from the Users page, or run ',
            code: 'observer user reset-password <name>',
            after: ' on the host.',
        },
        forgotAfter: 'You then sign in with the temporary password, valid for 72 hours, and choose your own.',
        closeHelp: 'Close the help',
        remember: 'Keep me signed in',
        submit: 'Sign in',
        wait: (seconds: number) => `Try again in ${formatDuration('en', seconds)}`,
        throttled: (seconds: number) => `Too many attempts. Try again in ${formatDuration('en', seconds)}.`,
        noSignUp: 'No sign-up: the server owner, or someone they allow to manage users, creates accounts.',
        discord: 'Sign in with Discord',
        discordOr: 'or with a password',
        discordElsewhere: 'Discord sign-in works at the panel’s own address.',
        discordOpen: (address: string) => `Open ${address}`,
        guard: 'After 5 failed attempts in 15 minutes, this username is paused from your network, for longer each time, up to 15 minutes. Failed attempts are written to the audit log.',
        second: {
            eyebrow: 'Two-factor authentication',
            title: 'One more step.',
            tone: 'Your password was right.',
            lead: 'Your account asks for a code from your authenticator app. Open it and enter the code it shows for Observer.',
            form: 'Enter your code',
            code: 'Code',
            codeHint: 'The 6 digits from your app. Lost your phone? Enter one of your recovery codes.',
            submit: 'Verify',
            back: 'Use another account',
        },
    },
    twoFactorRequired: {
        eyebrow: 'Two-factor authentication',
        title: 'Protect your account.',
        tone: 'The server owner asks for a second step.',
        lead: 'Every account with a password needs two-factor authentication here. Set it up with an authenticator app on your phone to open the panel.',
        signOut: 'Sign out instead',
    },
    twoFactorSetup: {
        title: 'Set up two-factor authentication',
        passwordBody:
            'You need an authenticator app on your phone, such as 2FAS, Aegis, Google Authenticator or a password manager. Enter your password to begin.',
        password: 'Password',
        continue: 'Continue',
        scan: 'Scan this QR code with your authenticator app.',
        qr: 'QR code to scan with your authenticator app',
        manual: 'Cannot scan it? Enter this key in the app instead.',
        key: 'Key',
        code: 'Code from the app',
        codeHint: 'The 6 digits the app now shows for Observer.',
        verify: 'Turn on',
        codesTitle: 'Save your recovery codes',
        codesBody:
            'If you lose your phone, each code signs you in once in place of the app. Keep them somewhere safe, away from your phone: they are not shown again.',
        codesLabel: 'Your recovery codes',
        copy: 'Copy the codes',
        copied: 'Copied',
        saved: 'I have saved them',
    },
    setup: {
        eyebrow: 'First run',
        title: 'Set up Observer.',
        tone: 'Start with the owner account.',
        lead: 'The owner holds every permission, now and later, and creates the other accounts. Choose a username and a password of at least 12 characters.',
        form: 'Create the owner account',
        username: 'Username',
        usernameHint: '3 to 32 letters, digits, dots, dashes or underscores.',
        password: 'Password',
        passwordHint: 'At least 12 characters.',
        confirm: 'Confirm the password',
        remember: 'Keep me signed in',
        submit: 'Create the owner account',
        noToken: 'This page needs the setup link Observer printed when it first started.',
        linkNote: {
            before: 'The link works once, for 30 minutes. For a new one, run ',
            code: 'observer setup-link',
            after: ' on the host.',
        },
        signInInstead: 'Go to the sign-in page',
    },
    passwordChange: {
        eyebrow: 'New password',
        title: 'Choose your own password.',
        tone: 'The temporary one ends here.',
        lead: 'Your account was given a temporary password. Choose one only you know, of at least 12 characters, to open the panel.',
        form: 'Choose a new password',
        current: 'Temporary password',
        next: 'New password',
        nextHint: 'At least 12 characters.',
        confirm: 'Confirm the new password',
        submit: 'Save and continue',
        note: 'Your other sessions end when the password changes.',
        signOut: 'Sign out instead',
    },
    reauth: {
        title: 'Confirm your password',
        body: 'This needs your password again. Once confirmed, it is not asked again for 10 minutes.',
        twoFactorTitle: 'Confirm it’s you',
        twoFactorBody:
            'This needs your password and a code from your authenticator app again. Once confirmed, they are not asked again for 10 minutes.',
        password: 'Password',
        code: 'Code',
        codeHint: 'From your authenticator app, or one of your recovery codes.',
        submit: 'Confirm',
        discordTitle: 'Confirm it’s you',
        discordBody:
            'This needs you to confirm who you are. You signed in with Discord: confirm with Discord, then try again. You come back to this page, and it is not asked again for 10 minutes.',
        discordSubmit: 'Continue with Discord',
        discordFailed: 'Discord did not confirm who you are',
    },
    server: {
        loadFailed: 'The launch settings could not be loaded.',
        unsaved: 'Nothing is saved yet: Observer needs these settings to start FXServer.',
        changedElsewhere:
            'These settings were changed in another session since you opened them. Discard your changes to see theirs, then make yours again.',
        buildSelected: (build: string) =>
            `FXServer starts build ${build}, chosen on the FXServer builds page.`,
        buildNone: 'No build is selected yet.',
        buildUnknown: 'The selected build is not known while the live link is down.',
        legacyBuild:
            'FXServer ran from a folder of yours until this version. Observer now runs builds from its data folder: import it on the FXServer builds page to keep using it.',
        onesync: 'OneSync',
        onesyncModes: { off: 'Off', on: 'On', legacy: 'Legacy' } satisfies Record<OneSync, string>,
        editions: {
            fivemLegacy: 'FiveM Legacy',
            fivemEnhanced: 'FiveM Enhanced',
            redm: 'RedM',
        } satisfies Record<Edition, string>,
        onesyncHint: 'Set on the command line, before your cfg runs: a cfg that sets onesync wins over it.',
        autoStart: 'Start FXServer with Observer',
        autoStartHint: 'When Observer starts, FXServer starts too.',
        txadminEvents: "Send txAdmin's events too",
        txadminEventsHint:
            "Resources written for txAdmin also receive txAdmin's events, such as txAdmin:events:scheduledRestart, next to Observer's.",
        argument: (position: number) => `Convar ${formatNumber('en', position)}`,
        argumentName: 'Name',
        argumentValue: 'Value',
        removeArgument: (position: number) => `Remove convar ${formatNumber('en', position)}`,
        addArgument: 'Add a convar',
        noArguments: 'No convar yet. Add one: its name suggests the convars FXServer declares.',
        discarded: 'Changes discarded: the form shows the settings as stored.',
        saved: 'Saved. FXServer uses these settings from its next start, a restart after a crash included.',
        savedHang: 'Saved. Hang detection applies at once, to a running server too.',
        savedBoth:
            'Saved. Hang detection applies at once, to a running server too; the other settings from the next start of FXServer, a restart after a crash included.',
        // A save that changed the wait at a stop: what each kind of setting it changed applies from.
        savedParts: (parts: ('hang' | 'stopHold' | 'rest')[]) => {
            const applies = {
                hang: 'hang detection applies at once, to a running server too',
                stopHold: 'the wait for resources applies from the next stop',
                rest: 'the other settings apply from the next start of FXServer, a restart after a crash included',
            };
            const said = parts.map((part) => applies[part]).join('; ');
            return `Saved. ${said.charAt(0).toUpperCase()}${said.slice(1)}.`;
        },
        problems: {
            required: 'Fill this in.',
            tooLong: 'Too long: 1,024 characters at most.',
            notAbsolute: 'Use a full path, from a drive letter such as C:\\ on Windows or from / on Linux.',
            networkPath: 'Use a folder of this host: network paths are not supported.',
            devicePath: 'This names a device, not a folder or a file.',
            controlCharacter: 'Remove the line breaks, tabs and other control characters.',
            fxdk: '-fxdk is refused: it would start FXServer for the development kit, outside Observer.',
            invalidCfgFile:
                'Use a path inside the server data folder, with letters, digits, dots, dashes, underscores and / between folders.',
            optionLike:
                'Start with something other than - or +: FXServer would read it as an option or a command of its own.',
            invalidName: 'Use 1 to 64 letters, digits or underscores.',
            forbiddenCharacter:
                'Remove the quotes, semicolons and backslashes: FXServer reads them as commands.',
            quoteOrSemicolon: 'Remove the quotes and semicolons: FXServer reads them as commands.',
            reserved: 'Observer sets this one itself, or it would break supervision.',
            secret: 'This holds a secret: set it in the cfg, never on the command line, which anyone on the host can read.',
            duplicate: 'An argument above already sets this name.',
            tooMany: 'At most 64 extra arguments.',
            outOfRange: 'A whole number of minutes, from 1 to 60.',
            notInEdition: 'FiveM Enhanced runs OneSync on, its only mode.',
        } satisfies Record<LaunchProblem, string>,
    },
    serverSetup: {
        title: 'Server setup',
        steps: 'Setup steps',
        stepNames: {
            edition: 'Edition',
            folder: 'Server folder',
            cfg: 'Config file',
            build: 'FXServer build',
            start: 'Review and start',
        } satisfies Record<SetupStep, string>,
        stepHints: {
            edition: 'FiveM Legacy, Enhanced or RedM',
            folder: 'Pick one Observer found, or a new one',
            cfg: 'Read from the folder',
            build: 'Install one, or import yours',
            start: 'Nothing runs before this',
        } satisfies Record<SetupStep, string>,
        stepOf: (step: number, total: number, name: string) =>
            `Step ${formatNumber('en', step)} of ${formatNumber('en', total)} · ${name}`,
        stepCount: (step: string, total: string) => `Step ${step} of ${total}`,
        headings: {
            edition: 'Which game does your server run?',
            folder: 'Which server should Observer run?',
            cfg: 'Choose the config file',
            build: 'Pick the FXServer build',
            start: 'Review and start',
        } satisfies Record<SetupStep, string>,
        later: 'Set up later',
        leave: 'Back to the panel',
        promise:
            'Observer runs your server where it is. It copies nothing into the folder, and changes your cfg only to write a licence key you give it.',
        promiseNew:
            'Observer writes a new server only in the empty folder you name: its server.cfg and one example resource. It downloads nothing.',
        said: { passed: 'done', failed: 'failed' },
        back: 'Back',
        continue: 'Continue',
        changedElsewhere:
            'The launch settings were changed in another session since the setup opened. Start again from them, then make your changes again.',
        startAgain: 'Start again from the saved settings',
        edition: {
            lead: 'Each edition has its own server program and its own builds. Observer keeps the one you pick: only this setup changes it.',
            legend: 'Edition',
            selected: 'Selected',
            earlyAccess: 'Early access',
            games: {
                fivemLegacy: 'GTA V',
                fivemEnhanced: 'GTA V Enhanced',
                redm: 'Red Dead Redemption 2',
            } satisfies Record<Edition, string>,
            about: {
                fivemLegacy: 'What most FiveM servers run today.',
                fivemEnhanced: 'FiveM for GTAV Enhanced, on a server of its own.',
                redm: 'FXServer, with gamename rdr3 in the cfg.',
            } satisfies Record<Edition, string>,
            onesync: {
                fivemLegacy: 'OneSync off, on or legacy',
                fivemEnhanced: 'OneSync on',
                redm: 'OneSync off, on or legacy',
            } satisfies Record<Edition, string>,
            changes: 'What changes with FiveM Enhanced',
            rows: [
                {
                    name: 'Server program',
                    text: "cfx-server, with builds numbered apart from FXServer's, which stay where they are.",
                },
                { name: 'OneSync', text: 'On, its only mode.' },
                {
                    name: 'Server ids',
                    text: 'An id passes to the next player as soon as one leaves. Kicks and messages check the licence before they act.',
                },
                {
                    name: 'Your cfg',
                    text: 'The config file step names what Enhanced reads otherwise: dead convars, a second endpoint, a game build.',
                },
            ],
            access: "Cfx.re has FiveM Enhanced in early access. On Windows, Observer installs cfx-server builds signed by Rockstar Games, as it does FXServer's. On Linux it lists them but installs none yet: what their archive holds was never checked.",
            running: (from: string, to: string) =>
                `FXServer runs ${from} now. Stop it before you move this server to ${to}: the two never share a build.`,
        },
        folder: {
            searching:
                'Observer is looking in the usual places on this machine: your home folder and the root of each drive.',
            found: (servers: number) =>
                servers === 0
                    ? 'Observer looked in the usual places on this machine and found no server. Point it at yours below.'
                    : `Observer looked in the usual places on this machine and found ${count(servers, { one: 'server', other: 'servers' })}. Pick one, or point it somewhere else.`,
            searchStopped:
                'The search stopped before it looked everywhere: if yours is missing, browse to it or type its path.',
            searchFailed: (reason: string) => `Observer could not search this machine. ${reason}`,
            foundHere: 'Found on this machine',
            servers: 'Servers found',
            selected: 'Selected',
            resourceCount: (resources: number, truncated: boolean) =>
                `${truncated ? 'At least ' : ''}${count(resources, { one: 'resource', other: 'resources' })}`,
            onesync: {
                off: 'OneSync off',
                on: 'OneSync on',
                legacy: 'OneSync legacy',
            } satisfies Record<OneSync, string>,
            usedByTxAdmin: 'In a txAdmin profile',
            clues: {
                cfxServer: 'cfx-server.exe lies in the folder.',
                gamename: 'The cfg sets gamename rdr3.',
                fxServer: 'FXServer.exe lies in the folder.',
                streamEnhanced: 'A resource has a stream_enhanced folder, which FiveM Enhanced alone reads.',
                nothing: 'No cfx-server.exe, no stream_enhanced folder, and no gamename rdr3.',
            } satisfies Record<EditionClue, string>,
            holdsBuild: {
                cfxServer: 'Holds a cfx-server build',
                fxServer: 'Holds an FXServer build',
            } satisfies Record<ServerProgram, string>,
            otherEdition: (clue: string, found: string, picked: string) =>
                `${clue} This folder runs ${found}, and the edition you picked is ${picked}.`,
            switchTo: (edition: string) => `Switch to ${edition}`,
            buildHere:
                "This folder holds an FXServer build beside your resources. The build step offers to import it: Observer copies the build's own files, the ones Cfx.re's archive holds, and nothing of your resources or cfg.",
            port: (port: number) => `Port ${formatNumber('en', port, { useGrouping: false })}`,
            portInUse: (port: number, program: string | null) =>
                `Port ${formatNumber('en', port, { useGrouping: false })} ${program === null ? 'in use' : `taken by ${program}`}`,
            portTaken: (
                port: number,
                holder: { program: string | null; fxServer: boolean },
                txAdmin: boolean,
            ) =>
                holder.fxServer
                    ? txAdmin
                        ? `FXServer already listens on port ${formatNumber('en', port, { useGrouping: false })}, and txAdmin is set up for this server. Stop it in txAdmin before the first start here, or both will fight for the port.`
                        : `Another FXServer already listens on port ${formatNumber('en', port, { useGrouping: false })}. Stop it before the first start here, or both will fight for the port.`
                    : `${holder.program ?? 'Another program'} already listens on port ${formatNumber('en', port, { useGrouping: false })}: FXServer cannot start on it until that program lets it go.`,
            elsewhere: 'Or a folder elsewhere',
            label: 'Server data folder',
            placeholder: 'Start typing a path',
            hint: 'The folder that holds your resources folder and your server.cfg. Observer lists the folders on this machine as you type.',
            browse: 'Browse…',
            rescan: 'Rescan',
            continueWith: (name: string) => `Continue with ${name}`,
            keys: { tab: 'Tab', enter: 'Enter', up: '↑', down: '↓' },
            complete: 'complete',
            move: 'move',
            chooseAndCheck: 'choose and check',
            suggestions: 'Folders',
            shown: (folders: number, truncated: boolean) =>
                truncated
                    ? `The first ${count(folders, { one: 'folder', other: 'folders' })}: keep typing to narrow them.`
                    : count(folders, { one: 'folder', other: 'folders' }),
            noMatch: 'No folder here starts with this.',
            kinds: {
                server: 'Server folder',
                txAdminData: 'txAdmin data',
                unreadable: 'Observer may not read it',
            },
            serverDetail: (resources: number | null, cfg: string | null) =>
                [resources === null ? null : count(resources, { one: 'resource', other: 'resources' }), cfg]
                    .filter((part) => part !== null)
                    .join(' · '),
            txAdminDetail: 'not a server folder',
            folderDetail: (folders: number, serverInside: boolean) =>
                `${count(folders, { one: 'folder', other: 'folders' })}${serverInside ? ' · holds a server below' : ''}`,
            link: 'link',
            browser: {
                label: 'Folders of this machine',
                typeInstead: 'Type a path instead',
                up: 'Up one folder',
                current: 'Current folder',
                filter: 'Filter folders',
                filterPlaceholder: 'Filter',
                places: 'Places',
                home: 'Home',
                found: 'Servers found',
                folders: (name: string) => `Folders in ${name}`,
                open: (name: string) => `Open ${name}`,
                holdsServer: 'holds a server',
                showSuggestion: 'Show it',
                reading: 'Reading the folder',
                empty: 'No folder here.',
                noMatch: 'No folder here matches the filter.',
                truncated: 'Only the first 200 folders are listed: type the path to reach the others.',
                selection: 'Selected folder',
                selected: 'Selected',
                checking: 'Checking the folder',
                resources: 'Resources',
                inCategories: (categories: number) =>
                    `in ${count(categories, { one: 'category', other: 'categories' })}`,
                cfgCount: 'Config files',
                cfgFirst: (name: string) => `${name} first`,
                use: 'Use this folder',
            },
            problems: {
                invalidPath: 'This path cannot be used.',
                missing: 'Nothing is at this path.',
                notAFolder: 'This is a file, not a folder.',
                unreadable: 'Observer cannot list this folder: check its permissions.',
                insideObserver: "This is Observer's data folder, or inside it: use your server's folder.",
                isResources: 'This is the resources folder: use the folder that holds it.',
                noResources: 'This folder holds no resources folder.',
                emptyResources: 'Its resources folder holds no resource.',
            } satisfies Record<FolderProblem, string>,
            suggestion: 'A folder nearby holds a server:',
            useSuggestion: 'Use this folder',
            accepted: 'FXServer can run from this folder',
            countStopped:
                'Observer stopped counting at 250 categories or 5,000 files and folders: the folder holds more.',
            withoutManifestCount: 'Without a manifest',
            skipped: 'FXServer does not start them',
            withoutManifest: (names: string[]) =>
                `Without fxmanifest.lua or __resource.lua, FXServer does not start ${list(names)}.`,
            cfgFiles: 'Config files found',
            noCfgFile: 'No cfg was found at the root or one folder down: name yours in the next step.',
            modes: { existing: 'A server on this machine', new: 'A new server' },
            modeLabel: 'Which server',
            newServer: {
                lead: 'Observer writes a server from nothing in an empty folder: a server.cfg and one example resource. The config file step then takes your licence key, and FXServer comes with the build you pick after it. Observer downloads nothing else.',
                label: 'Folder of the new server',
                hint: 'An empty folder, or a new one inside a folder that exists. Observer lists the folders on this machine as you type.',
                port: 'Port',
                portHint: 'Players connect on it, over TCP and UDP.',
                players: 'Players',
                playersHint: '1 to 2,048. More than 32 need OneSync, which you set at the last step.',
                checking: 'Checking the folder',
                exists: 'This folder is empty: Observer writes the server in it.',
                made: (name: string) => `Observer makes the folder ${name} and writes the server in it.`,
                writes: 'What Observer writes',
                cfg: 'The endpoints on your port, the players, and the resources it starts: chat, which comes with the build, and the example. The licence key goes in at the next step.',
                example:
                    'Prints the events Observer raises, for your own resources to follow. Remove it once yours do.',
                game: 'gamename rdr3, which RedM needs.',
                create: 'Create the server',
                problems: {
                    invalidPath: 'This path cannot be used.',
                    parentMissing:
                        'The folder above it does not exist: Observer makes one folder, not the ones above it.',
                    notAFolder: 'This is a file, not a folder.',
                    link: 'This is a link to a folder elsewhere: name the folder itself.',
                    notEmpty: 'This folder holds files already: pick an empty one, or a new name.',
                    unreadable:
                        'Observer cannot read this folder or the one above it: check their permissions.',
                    insideObserver:
                        "This is one of Observer's own folders, or inside one: pick another place.",
                } satisfies Record<NewFolderProblem, string>,
                portProblems: {
                    invalid: 'Port 0 is no port players can connect on.',
                    panel: "This is the panel's port: pick another.",
                    reserved: "Ports 40120 to 40150 are txAdmin's: pick another.",
                } satisfies Record<PortProblem, string>,
                pathMissing: 'Name the folder of the new server.',
                portRange: 'A port is a number from 1 to 65,535.',
                playersRange: 'Between 1 and 2,048.',
            },
        },
        cfg: {
            lead: 'FXServer starts from one cfg, which runs the others. Open a file to see what it sets: Observer only reads it, but for a licence key you give it, and fixes are made in your files.',
            browser: {
                label: 'Files of the server folder',
                tree: 'Folders and files',
                side: 'What the chosen cfg runs and sets',
                filter: 'Filter files',
                onlyCfg: 'Only config files',
                empty: 'This folder is empty.',
                noMatch: 'No file matches.',
                truncated: 'Only the first 500 entries are listed.',
                cannotOpen: 'Observer does not open this folder.',
                neverRead: 'never read',
                withheld: 'It holds secrets or belongs to FXServer or Observer: Observer never opens it.',
                link: 'A link, which Observer does not follow',
                runs: 'Runs',
                pick: 'Open a config file in the tree.',
                lines: (lines: number) => count(lines, { one: 'line', other: 'lines' }),
                hidden: 'Secrets hidden',
                secret: 'a secret, hidden by Observer',
                text: (file: string) => `${file}, as Observer reads it`,
                longFile: 'Only the first 2,000 lines are shown.',
                runBy: (file: string) =>
                    `${file} runs this file. FXServer starts from the first file of the chain.`,
                openMain: (file: string) => `Open ${file}`,
                chain: 'Runs, in order',
                typeInstead: 'Type the path instead',
            },
            label: 'Config file',
            hint: 'Relative to the server folder, such as server.cfg or configs/live.cfg.',
            checkAgain: 'Check again',
            checking: 'Reading the cfg',
            notChecked: 'Check the cfg to go on.',
            blocked: 'Fix what blocks in the cfg, then check again.',
            problems: {
                invalidPath: 'This path cannot be used.',
                missing: 'No file is at this path in the server folder.',
                notAFile: 'This is a folder, not a file.',
                unreadable: 'Observer cannot read this file: check its permissions.',
                tooLarge: 'This file is over 1 MB, more than a cfg ever holds.',
            } satisfies Record<CfgFileProblem, string>,
            folderRefused: 'The server folder no longer passes its check: go back to it.',
            files: 'Files',
            fileStates: {
                read: 'Read',
                missing: 'Missing',
                outside: 'Outside the folder, not checked',
                resource: 'In a resource, not checked',
                tooDeep: 'Too deep, not checked',
                repeated: 'Run again',
                tooLarge: 'Over 1 MB, not checked',
                tooMany: 'Past 32 files, not checked',
            } satisfies Record<CfgFileState, string>,
            facts: 'What the cfg sets',
            game: 'Game',
            games: { gta5: 'GTA V', rdr3: 'RedM' } satisfies Record<Game, string>,
            defaultGame: 'GTA V, as FXServer runs without gamename',
            endpoints: 'Endpoints',
            protocols: { tcp: 'TCP', udp: 'UDP' } satisfies Record<EndpointProtocol, string>,
            slots: 'Slots',
            onesync: 'OneSync',
            hostname: 'Hostname',
            licence: 'Licence key',
            licenceForm: {
                title: 'Add the licence key',
                about: (file: string) =>
                    `FXServer needs a key from Cfx.re to start. Observer writes it in ${file}, keeps the file as it was, and shows the key nowhere.`,
                key: 'Key from Cfx.re',
                write: 'Write it in the cfg',
                portal: 'Get a key on the Cfx.re portal',
                written: (file: string) => `The key is in ${file}.`,
            },
            licences: {
                set: 'Set',
                missing: 'Missing',
                placeholder: 'Placeholder',
                malformed: 'Not a Cfx.re key',
                unknown: 'Not found: it may be in a cfg Observer did not check',
            } satisfies Record<LicenceState, string>,
            notSet: 'Not set',
            none: 'None',
            findings: 'Findings',
            severities: { blocking: 'Blocking', warning: 'Warning', note: 'Note' } satisfies Record<
                Severity,
                string
            >,
            groups: {
                blocking: (value: number) => `Blocking · ${formatNumber('en', value)}`,
                warning: (value: number) =>
                    `${plural('en', value, { one: 'Warning', other: 'Warnings' })} · ${formatNumber('en', value)}`,
                note: (value: number) =>
                    `${plural('en', value, { one: 'Note', other: 'Notes' })} · ${formatNumber('en', value)}`,
            } satisfies Record<Severity, (value: number) => string>,
            clean: 'Nothing in the cfg works against Observer.',
            argument: (number: number) =>
                `Extra argument ${formatNumber('en', number)} of the launch settings`,
            kinds: cfgFindings,
        },
        build: {
            lead: 'The FXServer build Observer starts. Install the one Cfx.re recommends, or import a folder of FXServer you already have.',
            leadLatest:
                'The cfx-server build Observer starts. Install the one Cfx.re lists, or import a folder of cfx-server you already have.',
            selectedBuild: 'Selected build',
            selected: 'Selected',
            startsFromIt: 'FXServer starts from this build.',
            recommendedBuild: 'Recommended build',
            recommendedFor: (platform: string) => `The build Cfx.re recommends for ${platform} servers.`,
            none: 'No build is selected yet.',
            unknown: 'The builds are not known while the live link is down.',
            install: 'Install',
            catalogLoading: 'Reading the builds Cfx.re lists.',
            catalogFailed:
                'The builds Cfx.re lists could not be read: import a folder instead, or try again later.',
            catalogUnreadable:
                'Cfx.re changed the pages Observer reads its builds from, and this version of Observer cannot read them: import a folder instead.',
            noRecommended: 'Cfx.re recommends no build for this system right now: import a folder instead.',
            recommendedInstalled: (build: string) =>
                `The build Cfx.re recommends, ${build}, is installed already: use it below.`,
            latestBuild: 'Latest build',
            inFolder: 'In your server folder',
            inFolderBadge: 'Recommended here',
            inFolderDetail: (path: string) =>
                `An FXServer build lies in ${path}. Observer copies its own files into its builds: your resources and cfg stay where they are.`,
            importThis: 'Import this build…',
            before: 'Before the first start',
            checkAgain: 'Check again',
            vcInstalled: (version: string) => `Visual C++ Redistributable ${version} installed`,
            vcEnough: 'The x64 runtime cfx-server needs, from Visual C++ 2017 on.',
            vcMissing: 'Visual C++ Redistributable missing',
            vcTooOld: (version: string) => `Visual C++ Redistributable ${version} too old`,
            vcNeeded:
                "cfx-server needs Microsoft's Visual C++ 2017 Redistributable for x64, or a later one: install it from Microsoft, then check again.",
            pathsShort: 'Paths short enough',
            pathsShortDetail:
                "The builds folder leaves a build's deepest files under Windows' 260 characters.",
            pathsLong: 'Paths too long',
            pathsLongDetail: (length: string) =>
                `The builds folder's path is ${length} characters long: a build's deepest files would pass Windows' 260. Move Observer's data folder to a shorter path.`,
            writable: 'Builds folder writable',
            writableDetail: 'Observer can write in the folder of the cfx-server builds.',
            notWritable: 'Builds folder not writable',
            notWritableDetail:
                'Observer cannot write in the folder of the cfx-server builds: give its account that right, then check again.',
            latestFor: (platform: string) => `The one cfx-server build Cfx.re lists for ${platform} servers.`,
            noLatest: 'Cfx.re lists no cfx-server build for this system right now: import a folder instead.',
            latestInstalled: (build: string) =>
                `The build Cfx.re lists, ${build}, is installed already: use it below.`,
            moving: 'Observer is moving to the builds of cfx-server.',
            installed: 'Installed builds',
            use: (build: string) => `Use build ${build}`,
            otherWays: 'Other ways',
            change: 'Change the build',
            importTitle: 'Import a build you have',
            importDetail: "A folder of FXServer, copied into Observer's own.",
            choose: 'Choose…',
            anotherTitle: 'Another build',
            anotherDetail: 'Every build Cfx.re lists, on the FXServer builds page.',
            latestIs: (build: string) => `The latest is ${build}, newer than the recommended one.`,
            seeAll: 'See all',
            goesOn: 'The install goes on if you leave this page.',
            skip: 'Skip for now',
        },
        start: {
            how: 'How FXServer starts',
            lead: 'How FXServer starts, then what it starts from.',
            summary: 'Summary',
            folder: 'Server folder',
            cfg: 'Config file',
            build: 'Build',
            noBuild: 'None yet',
            findings: 'Findings',
            findingCount: (warnings: number, notes: number) =>
                warnings + notes === 0
                    ? 'None'
                    : list(
                          [
                              warnings > 0 ? count(warnings, { one: 'warning', other: 'warnings' }) : null,
                              notes > 0 ? count(notes, { one: 'note', other: 'notes' }) : null,
                          ].filter((part) => part !== null),
                      ),
            saveAndStart: 'Save and start',
            saveAndRestart: 'Save and restart',
            saveOnly: 'Save only',
            // Its own: the setup changes nothing that reaches a running server at once.
            saved: 'Saved. FXServer uses these settings from its next start, a restart after a crash included.',
            withoutBuild:
                'No build is selected, so FXServer cannot start yet: save now, then start it once a build is selected.',
            startFailed: (reason: string) => `Saved, but FXServer did not start. ${reason}`,
            argumentsRefused:
                'This host refuses the extra arguments saved with the launch settings, which the setup keeps as they are. Fix them in Settings, under Launch, then save here again.',
            openServer: 'Open the launch settings',
        },
        launch: {
            title: 'First launch',
            steps: {
                started: 'FXServer started',
                port: 'Port open',
                licence: 'Licence accepted',
                bridge: 'Observer bridge connected',
                ready: 'Server ready',
            } satisfies Record<LaunchStep, string>,
            ready: 'FXServer is ready: players can connect.',
            unknown: 'The state of FXServer is not known while the live link is down.',
            console: "The console shows FXServer's output, and what Observer found in the cfg as it started.",
            openConsole: 'Open the console',
            starting: 'Starting FXServer',
            online: (name: string | null) => `${name ?? 'Your server'} is online`,
            failed: 'FXServer did not start',
            following: 'Observer follows its first launch: each step ticks as it passes.',
            checked: 'What Observer checks',
            consoleTitle: 'Console',
            next: 'What most owners do next',
            nextRestarts: 'Schedule restarts',
            nextRestartsAbout: 'Fixed times or an interval, announced to your resources first.',
            nextStaff: 'Add your staff',
            nextStaffAbout: 'An account each, with only the permissions they need.',
            nextBackups: 'Back up the database',
            nextBackupsAbout: 'Before each restart, to a folder, SFTP or S3.',
            backToSettings: 'Back to the launch settings',
            overview: 'Go to the Overview',
        },
    },
    files: {
        onNode: "File access is each Observer's own. A node's is set in the node's own panel; this hub's once one of its own servers is shown in the rail.",
        intro: 'Groups say which parts of the server folder an access reaches. People log in with their own SSH keys; pipelines with a key Observer makes. Nothing connects until SFTP has an address to listen on.',
        groups: 'Groups',
        newGroup: 'New group',
        noGroups: 'No group yet. A group lists what it allows and denies, folder by folder.',
        reachTitle: 'Reach',
        rulesTitle: 'Rules',
        ruleCount: (rules: number) => (rules === 1 ? '1 rule' : `${rules} rules`),
        actions: 'Actions',
        edit: 'Edit',
        editNamed: (name: string) => `Edit ${name}`,
        delete: 'Delete',
        people: 'People',
        account: 'Account',
        keys: 'Keys',
        noAccess: 'No access',
        assignGroups: 'Groups',
        pipelines: 'Pipelines',
        newPipeline: 'New pipeline',
        noPipelines: 'No pipeline yet. A pipeline uploads from CI/CD with a key of its own.',
        keyEnds: 'Key ends',
        never: 'never',
        deleteGroup: (name: string) => `Delete ${name}?`,
        deleteGroupMessage: 'Every access holding it loses what it gives, and their sessions end.',
        deletePipeline: (name: string) => `Delete +${name}?`,
        deletePipelineMessage: 'Its key stops working at once and its sessions end.',
        pipelineOff: 'Off',
        noKey: 'No key',
        limitsTitle: 'Limits',
        amountInvalid: 'Type a number, such as 2.5.',
        countInvalid: 'Type a whole number, such as 8.',
        budget: (used: string, budget: string) => `${used} of ${budget} today`,
        sharedOnly: 'Shared limits',
        actionsFor: (name: string) => `Actions for +${name}`,
        newKey: 'New key',
        revokeKey: 'Revoke the key',
        whileOff:
            "SFTP is off or has no address, so nothing connects. A pipeline's key can still be revoked here, and each person removes their own keys under My account.",
        newKeyTitle: (name: string) => `New key for +${name}?`,
        newKeyMessage:
            "Observer makes a new key pair and shows its private key once. The current key stops working at once and the pipeline's sessions end: update the CI secret right after.",
        newKeyAction: 'Make a new key',
        revokeKeyTitle: (name: string) => `Revoke the key of +${name}?`,
        revokeKeyMessage:
            'The pipeline can no longer log in, and its sessions end. It keeps its groups and settings: make it a new key to use it again.',
        revokeKeyAction: 'Revoke',
        sessions: {
            title: 'Live sessions',
            about: 'Who is logged in over SFTP now. Refreshed every 5 seconds.',
            none: 'Nobody is logged in over SFTP now.',
            login: 'Login',
            servers: 'Servers',
            opened: 'Opened',
            transfer: (files: number, bytes: string) =>
                `${count(files, { one: 'file', other: 'files' })} · ${bytes}`,
            moved: 'Read and written',
            readLine: (moved: string) => `Read ${moved}`,
            writtenLine: (moved: string) => `Written ${moved}`,
            pipeline: 'Pipeline',
            close: 'Close',
            closeNamed: (login: string, ip: string) => `Close the session of ${login} from ${ip}`,
            closeTitle: (login: string) => `Close the session of ${login}?`,
            closeMessage:
                'Its transfers stop and an unfinished upload is thrown away. It may log in again: take its access away to keep it out.',
        },
        limits: {
            title: 'Transfer limits',
            about: 'What every SFTP session shares. They apply at once.',
            rate: 'Shared upload rate, in Mbit/s',
            rateHint: 'All uploads together. Empty for no cap.',
            floor: 'Free space to keep, in GB',
            floorHint: "An upload that would leave less on the server folder's disk fails.",
            pending: 'Connections not logged in yet',
            pendingHint: 'At once. One more is closed as it comes, and each has a minute to log in.',
            perNetwork: 'From one network',
            perNetworkHint: 'An IPv4 address or an IPv6 /64.',
            save: 'Save the limits',
            saved: 'Saved.',
            ownerOnly: 'Only the owner changes these limits.',
        },
        reach: { read: 'Read', assets: 'Assets', code: 'Code' },
        effects: { allow: 'Allow', deny: 'Deny' },
        depths: { tree: 'This folder and everything below', folder: 'This folder only' },
        rights: {
            list: 'List',
            read: 'Read',
            create: 'Create',
            modify: 'Modify',
            rename: 'Rename',
            delete: 'Delete',
            makeFolder: 'Make folders',
            removeFolder: 'Remove folders',
        },
        group: {
            create: 'New group',
            edit: 'Edit group',
            save: 'Save',
            name: 'Name',
            description: 'Description',
            rule: (number: number) => `Rule ${number}`,
            effect: 'Effect',
            depth: 'Reaches',
            folder: 'Folder',
            folderHint:
                'Relative to the server folder, such as resources/[maps]. * and ? match within one name.',
            names: 'Names',
            namesHint: 'Optional, separated by commas: *.ytd, fxmanifest.lua. Empty means every name.',
            rights: 'Rights',
            maxSize: 'Largest file, in MiB (optional)',
            addRule: 'Add a rule',
            removeRule: 'Remove this rule',
        },
        assign: {
            title: (name: string) => `Groups of ${name}`,
            save: 'Save',
            none: 'No group yet: the owner creates them first.',
        },
        service: {
            create: 'New pipeline',
            submit: 'Create',
            name: 'Name',
            nameHint: 'Lowercase letters, digits and dashes. It logs in as +name.',
            networks: 'Allowed networks',
            networksHint: 'Optional, such as 192.0.2.0/24. Empty means any address.',
            days: 'Key life, in days (365 at most)',
            groups: 'Groups',
            keyTitle: (login: string) => `Key of ${login}`,
            keyOnce: 'This is the only time the private key is shown. Store it in your CI secrets now.',
            login: 'Login',
            privateKey: 'Private key',
            saved: 'I stored it',
            copyKey: 'Copy the key',
            copied: 'Copied',
            downloadKey: (name: string) => `Download ${name}.key`,
            edit: (name: string) => `Edit +${name}`,
            save: 'Save',
            enabled: 'It may log in',
            ends: 'Key ends',
            endsHint: '365 days from now at most. Only the owner moves it later.',
            rate: 'Rate per session, in Mbit/s',
            rateHint: 'Reads and writes of each session. Empty for the shared cap only.',
            budget: 'Daily upload budget, in MB',
            budgetHint: 'Counted per UTC day. Empty for none.',
            budgetUsed: (used: string) => `${used} uploaded today.`,
        },
    },
    users: {
        add: 'Add a user',
        caption: 'Accounts',
        user: 'User',
        permissions: 'Permissions',
        lastLogin: 'Last sign-in',
        created: 'Created',
        actions: 'Actions',
        owner: 'Owner',
        you: 'You',
        temporary: 'Temporary password',
        twoFactorChip: 'Two-factor',
        twoFactor: {
            title: 'Two-factor authentication',
            require: 'Require it for every account with a password',
            about: 'An account without it can only set it up, from its own page, until it does. Accounts that sign in with Discord are not asked: Discord checks who they are.',
            ownerFirst: 'Turn it on for your own account first, in My account.',
            on: 'Every account with a password now needs two-factor authentication.',
            off: 'Accounts no longer need two-factor authentication.',
            loadFailed: 'The requirement could not be loaded.',
        },
        allPermissions: 'Every permission',
        permissionCount: (value: number) =>
            value === 0 ? 'No permission' : count(value, { one: 'permission', other: 'permissions' }),
        never: 'Never',
        actionsFor: (username: string) => `Actions for ${username}`,
        edit: 'Edit permissions',
        reset: 'Reset the password',
        revoke: 'Sign out everywhere',
        delete: 'Delete',
        loadFailed: 'The accounts could not be loaded.',
        create: {
            title: 'Add a user',
            username: 'Username',
            usernameHint: '3 to 32 letters, digits, dots, dashes or underscores.',
            submit: 'Create the account',
        },
        temporaryPassword: {
            created: (username: string) => `${username} can sign in`,
            reset: (username: string) => `New temporary password for ${username}`,
            body: 'Give them this password. It is shown once, works for 72 hours, and must be changed at the first sign-in.',
            label: 'Temporary password',
            done: 'Done',
        },
        editDialog: {
            title: (username: string) => `Permissions of ${username}`,
            submit: 'Save the permissions',
            discordRoles: 'Roles from Discord',
            discordRolesHint: 'Changed on Discord only. Read again every 2 minutes.',
            noRole: 'None',
            rolesHere: 'Roles given here',
            discordAccount:
                'This account signs in with Discord and has no password here. It confirms who it is through Discord.',
            servers: 'Where its own permissions hold',
            serversHint:
                'Its roles hold where each role says. Managing accounts, the audit log and file access are Observer’s own: permissions limited to some servers cannot include them.',
        },
        serversChoice: {
            reach: { every: 'Every server', some: 'Some servers' },
            choose: 'Choose at least one server.',
            hubServers: 'This hub',
            node: (node: string) => `Node ${node}`,
            everyServerOf: (node: string) => `Every server of ${node}`,
            everyServerOfHint: 'Servers this node adds later included',
            onNode: (node: string, server: string) => `${server} on ${node}`,
        },
        onServers: (names: string) => `On ${names} only`,
        ownOnServers: (names: string) => `Own permissions on ${names} only`,
        resetDialog: {
            title: (username: string) => `Reset the password of ${username}?`,
            body: 'Their sessions end now, and they sign in again with a temporary password you give them.',
            submit: 'Reset the password',
        },
        revokeDialog: {
            title: (username: string) => `Sign ${username} out everywhere?`,
            body: 'Every session of this account ends now. They can sign in again with their password.',
            submit: 'Sign out everywhere',
        },
        deleteDialog: {
            title: (username: string) => `Delete ${username}?`,
            body: 'The account and its sessions are deleted. The audit log keeps what it did. This cannot be undone.',
            confirm: (username: string) => `Type ${username} to confirm`,
            submit: 'Delete the account',
        },
        discord: 'Discord',
        roles: {
            caption: 'Roles',
            about: 'A user holds their own permissions and those of their roles.',
            add: 'New role',
            role: 'Role',
            permissions: 'Permissions',
            fromDiscord: 'Given by Discord',
            heldBy: 'Held by',
            none: 'None',
            empty: 'No role yet. A role is a set of permissions you give several accounts at once, by hand or through Discord.',
            edit: 'Edit',
            editFor: (name: string) => `Edit ${name}`,
            loadFailed: 'The roles could not be loaded.',
            unknownLink: (id: string) => `Discord role ${id}`,
            created: (name: string) => `The role ${name} was created.`,
            saved: (name: string) => `The role ${name} was saved.`,
            deleted: (name: string) => `The role ${name} was deleted.`,
            dialog: {
                createTitle: 'New role',
                editTitle: (name: string) => `Edit ${name}`,
                name: 'Name',
                nameHint: '1 to 32 characters.',
                links: 'Discord roles that give it',
                linksHint:
                    'Anyone holding one of these on Discord holds this role here, read again every 2 minutes. Only the owner links roles.',
                linksOff: 'Turn Discord sign-in on in its settings to give this role through Discord.',
                addLink: 'Add a role of your Discord server…',
                everyone: '@everyone (every member)',
                removeLink: (name: string) => `Remove ${name}`,
                holders: (holders: number) =>
                    `${count(holders, { one: 'account holds', other: 'accounts hold' })} this role. A change reaches them at their next click; nobody is signed out.`,
                servers: 'Where it holds',
                serversHint:
                    'Managing accounts, the audit log and file access are Observer’s own: a role limited to some servers cannot give them.',
                create: 'Create the role',
                save: 'Save the role',
                delete: 'Delete the role',
            },
            deleteDialog: {
                title: (name: string) => `Delete ${name}?`,
                body: (holders: number) =>
                    holders === 0
                        ? 'No account holds it. This cannot be undone.'
                        : holders === 1
                          ? 'One account holds it and loses what it gives now. This cannot be undone.'
                          : `${count(holders, { one: 'account', other: 'accounts' })} hold it and lose what it gives them now. This cannot be undone.`,
                submit: 'Delete the role',
            },
        },
        saved: (username: string) => `The permissions of ${username} were saved.`,
        revoked: (username: string) => `${username} was signed out everywhere.`,
        deleted: (username: string) => `${username} was deleted.`,
        editor: {
            legend: 'Permissions',
            implies: (names: string[]) => `Includes ${list(names)}.`,
            grantedWith: (names: string[]) => `Granted with ${list(names)}.`,
            notHeld: 'You do not hold this permission, so you cannot change it.',
            loadFailed: 'The permission catalog could not be loaded.',
        },
    },
    myAccount: {
        language: {
            title: 'Language',
            label: 'The language of the panel',
            about: 'The panel speaks it wherever you sign in. Server resources, convars and commands keep their own names.',
            failed: 'The language could not be saved for your account. It stays in this browser.',
        },
        files: {
            title: 'File access (SFTP)',
            login: 'Login',
            noGroups: 'No file access yet: ask whoever manages accesses.',
            groups: (names: string) => `Groups: ${names}`,
            folders: (folders: string) =>
                `Your groups are on several servers: each is a folder at the root of your login, ${folders}.`,
            keys: 'My SSH keys',
            fingerprint: 'Key',
            lastUsed: 'Last used',
            never: 'never',
            remove: 'Remove',
            removeNamed: (fingerprint: string) => `Remove the key ${fingerprint}`,
            addKey: 'Add an SSH public key',
            addKeyHint: 'Paste one line of your .pub file. Make one with ssh-keygen -t ed25519.',
            add: 'Add key',
            off: 'SFTP is off, so nothing connects. Your keys can still be removed.',
        },
        password: {
            title: 'Password',
            current: 'Current password',
            next: 'New password',
            nextHint: 'At least 12 characters.',
            confirm: 'Confirm the new password',
            submit: 'Change the password',
            changed: 'Password changed. Your other sessions were signed out.',
        },
        twoFactor: {
            title: 'Two-factor authentication',
            on: 'On',
            off: 'Off',
            aboutOff:
                'After your password, Observer asks for a code from an authenticator app on your phone. Someone who learns your password still cannot sign in.',
            aboutOn: (date: string) =>
                `On since ${date}. Each sign-in, and each time the panel asks for your password again, takes a code from your authenticator app.`,
            required: 'The server owner asks every account with a password for it: it stays on.',
            codesLeft: (left: number) =>
                left === 1 ? '1 recovery code left.' : `${left} recovery codes left.`,
            codesLow: 'Few recovery codes are left: make new ones before you run out.',
            setUp: 'Set up',
            newCodes: 'New recovery codes',
            turnOff: 'Turn off',
            discord:
                'You sign in with Discord, which checks who you are. Turn on two-factor authentication in Discord’s own settings.',
            loadFailed: 'Two-factor authentication could not be loaded.',
            turnedOn: 'Two-factor authentication is on.',
            turnedOff: 'Two-factor authentication is off.',
            renewed: 'New recovery codes are ready. The old ones no longer work.',
            turnOffTitle: 'Turn off two-factor authentication',
            turnOffBody:
                'Your password alone will sign you in again. Enter it and a code from your authenticator app to confirm.',
            newCodesTitle: 'Make new recovery codes',
            newCodesBody:
                'Your current recovery codes stop working. Enter your password and a code from your authenticator app to confirm.',
            newCodesSubmit: 'Make new codes',
            password: 'Password',
        },
        sessions: {
            title: 'Sessions',
            meta: 'Where your account is signed in.',
            caption: 'Your sessions',
            started: 'Started',
            lastSeen: 'Last active',
            expires: 'Expires',
            address: 'Address',
            browser: 'Browser',
            actions: 'Actions',
            current: 'This session',
            revoke: 'Sign out',
            revokeLabel: (started: string) => `Sign out the session started ${started}`,
            unknown: 'Unknown',
            revoked: 'The session was signed out.',
            loadFailed: 'The sessions could not be loaded.',
        },
    },
    settings: {
        title: 'Settings',
        categoriesLabel: 'Settings categories',
        ownerOnly:
            'Only the owner opens these settings: they decide what runs on the host, which no permission grants.',
        category: (name: string) => `Category: ${name}`,
        search: {
            label: 'Search the settings',
            placeholder: 'Search a setting',
            shortcut: 'Press / to search',
            clear: 'Clear the search',
            found: (found: number, query: string) =>
                `${count(found, { one: 'setting matches', other: 'settings match' })} “${query}”`,
            none: (query: string) => `No setting matches “${query}”. Try another word, or fewer.`,
        },
        groups: {
            server: 'Server',
            observer: 'Observer',
            people: 'People',
        } satisfies Record<CategoryGroup, string>,
        categories: {
            launch: {
                name: 'Launch',
                about: 'How Observer starts FXServer: the folder, the cfg, OneSync and what goes on the command line. Most of these apply at the next start of FXServer.',
            },
            bans: {
                name: 'Bans and kicks',
                about: 'What a banned player and a kicked player read, how much of a ban a player must show to be refused, and the reasons the ban dialog offers. Banning and lifting is on the Bans page.',
            },
            allowlist: {
                name: 'Allowlist',
                about: 'Open the server to approved players only, and write what the others read. Answering their requests is on the Allowlist page.',
            },
            maintenance: {
                name: 'Maintenance mode',
                about: 'Close the server to players while you work on it. It is turned on and off from the status card, above every page.',
            },
            map: {
                name: 'Live map',
                about: 'What the Live map draws under the players, your own image and where it sits in the game, and the colours of the players on it.',
            },
            clothing: {
                name: 'Clothing',
                about: 'What the clothing resources keep, what they offer, and the budgets they warn about.',
            },
            entities: {
                name: 'Entities',
                about: 'How often the server lists its vehicles, peds and objects while someone looks at them. Finding and deleting them is on the Entities page and the Live map.',
            },
            logs: {
                name: 'Log channels',
                about: 'How long the lines of the Logs page are kept, who reads each channel, and the rules that raise alerts as lines come.',
            },
            restarts: {
                name: 'Restarts',
                about: 'When FXServer restarts by itself, and how long before your resources hear of it. Skipping or delaying one restart is on the Restarts page.',
            },
            builds: {
                name: 'FXServer builds',
                about: 'Which builds Observer lists, keeps and falls back to. Installing and choosing a build is on the FXServer builds page.',
            },
            backups: {
                name: 'Backups',
                about: 'Copies of the game database: when they run, where they go, and how the last one went. They are set and run on the Backups page.',
            },
            features: {
                name: 'Features',
                about: 'Turn off what you do not use. A feature that is off runs nothing: no task in the background, no open port, no page, and its routes answer that it is off. What it kept stays until you delete it.',
            },
            servers: {
                name: 'Servers',
                about: 'The game servers this Observer runs, each with its own folder, FXServer, schedule and records. The first one keeps everything Observer had before there were others.',
            },
            nodes: {
                name: 'Nodes',
                about: 'The other Observers whose servers this hub shows. Each pairs once, with a string shown here, then opens its own link to the hub.',
            },
            node: {
                name: 'Node',
                about: 'This Observer as the node of a hub: the hub it pairs with, the link between them, and what the hub may do here.',
            },
            data: {
                name: 'Data kept',
                about: 'What Observer records, and for how long: file changes, players and their sessions, statistics.',
            },
            tools: {
                name: 'Server tools',
                about: 'What the duplicate archetypes tool does before each start. Scanning and fixing by hand is on the Tools page.',
            },
            panel: {
                name: 'Web panel',
                about: 'Where this panel listens and whom it trusts. Observer reads these from observer.toml when it starts: change them in that file, then restart Observer.',
            },
            users: {
                name: 'Users and permissions',
                about: 'Who signs in to this panel, and what each account may do.',
            },
            discord: {
                name: 'Discord sign-in',
                about: 'Let the staff sign in with Discord. Their roles on your community’s server decide what they hold here.',
            },
            files: {
                name: 'File access (SFTP)',
                about: 'Who reaches the server folder over SFTP, and which folders each group opens.',
            },
            account: {
                name: 'My account',
                about: 'Your language, your password, two-factor authentication, where you are signed in, and your SSH keys.',
            },
        } satisfies Record<CategoryId, { name: string; about: string }>,
        items: {
            dataPath: {
                label: 'Server data folder',
                about: 'The folder that holds your resources and your cfg. FXServer runs from it.',
            },
            cfgFile: {
                label: 'Config file',
                about: 'The cfg FXServer runs first, as a path inside the server data folder: server.cfg, or configs/live.cfg for one in a subfolder.',
            },
            build: {
                label: 'FXServer build',
                about: 'The build of FXServer that starts. It is installed, chosen and rolled back on the FXServer builds page.',
            },
            edition: {
                label: 'Edition',
                about: 'The game and the server program Observer runs. Only the setup changes it, while the server is stopped.',
            },
            onesync: {
                label: 'OneSync',
                about: "How many players the server holds, and whether the server or the players' games keep the world in sync. Observer sets it on the command line, which FXServer applies before your cfg: a cfg that sets onesync wins over it.",
            },
            autoStart: {
                label: 'Start FXServer with Observer',
                about: 'When Observer starts, with the machine or after an update, it starts FXServer too. Off, FXServer waits until someone presses Start.',
            },
            txadminEvents: {
                label: "Send txAdmin's events too",
                about: "For resources written for txAdmin: they also receive txAdmin:events:*, such as txAdmin:events:scheduledRestart, next to Observer's own events.",
            },
            hangDetection: {
                label: 'Restart a server that stops responding',
                about: 'Hang detection: Observer restarts FXServer once its main loop or its HTTP endpoints stay silent for the delay below. Off, a stuck server stays stuck until someone restarts it. A crash restarts FXServer either way.',
            },
            hangTimeout: {
                label: 'Wait before restarting',
                about: 'Minutes of silence, from 1 to 60, 6 by default. While FXServer starts, each resource it starts counts as a sign of life: raise the delay if one resource alone takes longer, as a clothing pack can on a first start.',
            },
            stopHold: {
                label: 'Wait for resources at a stop',
                about: 'Seconds, from 5 to 600, 60 by default. A resource that holds the stop through the bridge is waited for until it has saved, this long at most: past it FXServer quits anyway, and the console and the audit log name the resource. At 5, the notice every stop gives, no resource is waited for longer.',
            },
            extraArguments: {
                label: 'Convars',
                about: "Each goes on FXServer's command line as +set <name> <value>. FXServer applies them before your cfg, so a convar your cfg sets too keeps the cfg's value. Keep secrets in the cfg: anyone on the host can read a command line.",
            },
            scheduleEnabled: {
                label: 'Restart on a schedule',
                about: 'FXServer restarts at the times below, or at the interval, while it runs. Off, it restarts only when someone asks or after a crash.',
            },
            scheduleMode: {
                label: 'Plan restarts by',
                about: 'Fixed times, such as 04:00 and 16:00 every day, or an interval counted from each start, such as every 6 hours.',
            },
            scheduleTimes: {
                label: 'Restart times',
                about: 'Every day at these times, read in the time zone below, at least 30 minutes apart.',
            },
            scheduleInterval: {
                label: 'Interval',
                about: 'Time from each start of FXServer to its next restart, a start after a crash included: from 30 minutes to 7 days.',
            },
            timeZone: {
                label: 'Time zone',
                about: "The zone the restart times are read in: 04:00 is 04:00 there, clock changes included, wherever the host or your browser is. The panel shows restart times, and the days of the players' figures, in it too. The host's zone follows the machine Observer runs on.",
            },
            warnings: {
                label: 'Warnings before a restart',
                about: 'Minutes before each restart when Observer raises observer:restartScheduled. Your resources decide what players see: a chat line, a banner, or nothing.',
            },
            skipAfterStart: {
                label: 'Skip a restart right after a start',
                about: 'After a start the schedule did not make, by hand or after a crash, a fixed time this many minutes away or less is skipped, so the server does not restart twice in a row. 0 turns this off.',
            },
            skipWhenEmpty: {
                label: 'Skip a restart when no one is online',
                about: 'A restart of the schedule whose time comes while FXServer counts no player does not happen. Resources that heard its warnings hear that it is off. A restart planned once always happens.',
            },
            memoryLimit: {
                label: 'Restart past a memory limit',
                about: "When FXServer's private memory, the figure the Overview shows, stays past this limit for a minute, Observer plans one restart ten minutes ahead, with the usual warnings. Once per run, and not in a run's first hour: a server that needs this much from its start would only restart again. Cancel it on the Restarts page and it comes back only after the next start.",
            },
            keepBuilds: {
                label: 'Builds to keep',
                about: 'Only used when you press Clean up on the FXServer builds page: it deletes the oldest builds past this count, besides those in use. Observer never deletes a build by itself.',
            },
            autoRollback: {
                label: 'Go back to the last healthy build',
                about: 'A new build that crashes or stops answering before it stayed up 10 minutes is replaced by the last healthy one, and FXServer restarts on it.',
            },
            archiveMode: {
                label: 'What it keeps',
                about: 'The build archive downloads each build Cfx.re offers as soon as it does, and keeps it once Cfx.re no longer offers it. Current and installed: the recommended and latest builds, and every build installed here. Every build: all those Cfx.re offers for this system. Shared by every server.',
            },
            archiveBudget: {
                label: 'Disk budget',
                about: 'The most the kept builds may take. Past it, the oldest go first, never a build a server uses or goes back to, a pinned one, or one Cfx.re no longer offers. 0 for no limit.',
            },
            archiveRate: {
                label: 'Download rate',
                about: 'The most a download of the archive takes of the line, so that players do not feel it. One build at a time.',
            },
            archiveFolder: {
                label: 'Folder',
                about: "Where the builds are kept: empty for build-archive in Observer's data folder, or a full path of yours, on another disk for instance. Never one of Observer's own folders or a server's folder.",
            },
            followLatest: {
                label: 'Follow the latest build',
                about: 'Observer looks for the newest build Cfx.re lists every hour, downloads it, and runs it from the next scheduled restart, on trial as any new build. A build that already ran here, one that failed its trial included, is never taken again. Needs restarts on a schedule.',
            },
            branches: {
                label: 'Test branches',
                about: "Builds of these runtime.fivem.net branches are listed next to master's on the FXServer builds page, to try one before it is released. 10 at most.",
            },
            backupsBeforeRestarts: {
                label: 'Before restarts',
                about: 'Whether a restart waits for a copy of the game database, taken once FXServer has stopped and resources saved what they held.',
            },
            backupsTimes: {
                label: 'At fixed times',
                about: 'Times of day a backup runs, whatever the restarts.',
            },
            backupsDestinations: {
                label: 'Destinations',
                about: 'Where each copy goes, a folder, an SFTP server or S3 storage, each keeping as many copies as its retention says.',
            },
            backupsLast: {
                label: 'Latest backup',
                about: 'How the last backup went, and when the next one runs.',
            },
            switchSftp: {
                label: 'File access over SFTP',
                about: 'Lets people and pipelines read or upload server files over SFTP, within the folders their groups open.',
            },
            switchChanges: {
                label: 'File changes',
                about: 'Reads the server files at each start of FXServer and shows what changed since the start before.',
            },
            switchTools: {
                label: 'Server tools',
                about: 'Finds and fixes duplicate archetypes, when you ask or before each start of FXServer.',
            },
            switchDiagnostics: {
                label: 'Diagnostics',
                about: "Watches FXServer's processes and connections, keeps its crash dumps, and takes a snapshot before restarting a hung server.",
            },
            switchMetrics: {
                label: 'Statistics',
                about: 'Samples CPU, memory, tick and players every 5 seconds, for the charts.',
            },
            switchPlayers: {
                label: 'Players',
                about: 'Keeps a profile of everyone who joins: names, identifiers and play time.',
            },
            switchDrops: {
                label: 'Player drops',
                about: "Why players leave: crashes, timeouts and kicks, and the signatures behind them, read from the players' sessions.",
            },
            switchDebug: {
                label: 'Debug',
                about: "Counts the events, state bag writes and HTTP requests of every Lua resource, for the Debug pages. It adds two lines to the build's Lua scheduler at each start while it is on, and takes them out when it is off.",
            },
            switchEntities: {
                label: 'Entities',
                about: "The server's vehicles, peds and objects, listed while someone looks at them, found on the Live map and deleted on request. Nothing of them is kept. Off, the server is never asked for them.",
            },
            switchLogs: {
                label: 'Log channels',
                about: "What the server's resources write to their channels, and Observer's connections, bans, kicks, messages, console commands, starts and crashes, kept in logs.sqlite3 and searched on the Logs page. Off, the lines the resources write are dropped.",
            },
            switchRestore: {
                label: 'Database restores',
                about: 'Puts a backup back over the game database from the Backups page, while FXServer is stopped, after a backup of the database as it is. Off, nobody can restore, whatever their permissions.',
            },
            switchHub: {
                label: 'Hub',
                about: "Shows the servers of other Observers, its nodes, in this panel. Nodes connect to a port of the hub's own, which `[hub]` in observer.toml names, over TLS with a certificate the hub draws and each node pins. A node runs what the hub's users ask within what its own owner allows. Applies at Observer's next start; turned off, the nodes' port closes at once.",
            },
            switchNode: {
                label: 'Node',
                about: "Lets the hub this Observer pairs with use its servers' API, over a link this Observer opens itself: no port to open here. The hub's users act within the permissions the hub gives them and what this node allows. Applies at Observer's next start; turned off, the link closes at once.",
            },
            nodeHostCode: {
                label: 'Host code from the hub',
                about: "Lets the hub's owner do here what only this Observer's owner may: the launch settings, the host's folders, the server tools, the crash dumps. Off, the hub is refused there, and each refusal goes in the audit log.",
            },
            nodeLoopbackPanel: {
                label: 'This panel on this host only',
                about: 'This panel answers browsers on this host only: from anywhere else, the hub is the way in. A browser on the host stays the way in while the hub is gone.',
            },
            switchServers: {
                label: 'Several servers',
                about: 'More than one game server in this Observer, each with its own folder, FXServer, schedule and records, chosen at the top of the rail. The first server keeps everything it had. Turned off, the other servers keep running until Observer starts again, then only the first one runs.',
            },
            switchClothing: {
                label: 'Clothing',
                about: "Clothing projects for the freemode peds, kept with their versions in Observer's data folder and built into a resource of the server folder, put in place before the next start. Off, nothing is built or deployed, and the resources stay as they are.",
            },
            switchViews: {
                label: 'Player views',
                about: "What a connected player sees, watched live from the panel. At each start, a resource of Observer's has the watched player's game encode its view and send it to FXServer's own port. The player is not told. Off, no such resource is written and no player is ever asked.",
            },
            switchCrashKnowledge: {
                label: 'Crash knowledge',
                about: 'What the staff found out about crash signatures, shown beside each crash in Statistics › Stability, and shared with other servers as a file. Its entries are kept in observer.sqlite3. Off until you turn it on, since it shows text the staff and other communities wrote; off, the page and the explanations are gone, and the entries stay.',
            },
            switchUpdates: {
                label: 'Updates',
                about: 'Every 6 hours, Observer asks GitHub for a newer release, which the owner installs from the About page. Off, Observer never contacts GitHub.',
            },
            changesEnabled: {
                label: 'Take a snapshot at each start',
                about: 'Observer lists the server folder as FXServer starts, then reads what changed once it is up: the File changes page compares two starts with it.',
            },
            startEvent: {
                label: 'Raise observer:startChanges',
                about: 'Once a run, when the snapshot is done, for resources that post a changelog or tell the staff what changed.',
            },
            extensions: {
                label: 'Files compared line by line',
                about: 'Extensions, separated by spaces or commas, without the dot. Other files are compared by size and hash. A change here makes the next start read every file again.',
            },
            excluded: {
                label: 'Never looked at',
                about: 'Files and folders Observer skips. One pattern a line; * and ? are wildcards. A pattern with / is a path from the server data folder, one without names a file or folder anywhere.',
            },
            hidden: {
                label: 'Contents never kept',
                about: 'Files compared by hash only, for configs that hold secrets: their lines are never stored nor shown. Same patterns as above.',
            },
            maxText: {
                label: 'Largest text kept',
                about: 'In MB, up to 8. A larger text file is compared by hash only.',
            },
            budget: {
                label: 'Room for kept texts',
                about: 'In GB. Past it, the oldest texts go first; the two latest starts stay whole.',
            },
            retentionDays: {
                label: 'How long a start is kept',
                about: 'Days each start stays in the history, with what changed at it: from 1 to 3,650. The latest start, and the start of a server still running, stay whatever their age.',
            },
            hashRate: {
                label: 'Reading speed',
                about: "How fast Observer reads the server's files while FXServer runs, in MB/s, to hash them: a hash is a short fingerprint of a file, the same for the same bytes. Lower it if a snapshot slows the disk down.",
            },
            verifyDays: {
                label: 'Days between full verifications',
                about: 'Every so many days, a start hashes every file again instead of trusting its size and time, which catches a copy that kept both. 0 for never.',
            },
            sessionDays: {
                label: 'Player sessions',
                about: "Days each player's sessions, with their crash and kick texts, are kept: from 14 to 365. The hourly figures behind the Drops charts and rates stay.",
            },
            linkDays: {
                label: 'Identifiers and names',
                about: "Days each identifier of a player (Steam, Discord, licence…) and each name they used stays after it was last seen: from 30 up to the profiles' retention.",
            },
            addressDays: {
                label: 'Address fingerprints',
                about: "Observer never keeps a player's IP address, only a keyed fingerprint of it: the same address always gives the same fingerprint, which links accounts that play from one place, but the address cannot be read back from it. Days each one stays after it was last seen: from 7 up to the identifiers' retention.",
            },
            dayDays: {
                label: 'Play time per day',
                about: "Days each day of a player's play time is kept, for their profile and the community figures: from 30 up to the profiles' retention.",
            },
            profileDays: {
                label: 'Profiles',
                about: "Days a profile stays after the player's last visit, 365 or more, with everything attached to it. Or keep profiles until a player is forgotten on request.",
            },
            playersImport: {
                label: 'Import from txAdmin',
                about: "Takes in the play time, first and last visits, names and identifiers of txAdmin's players database, then its bans if you ask. Observer only reads the file; notes, warnings and the whitelist stay out. Importing it again changes nothing, and forgotten players stay forgotten.",
            },
            statisticsKept: {
                label: 'Statistics',
                about: 'How long the CPU, memory, tick and player figures are kept, finest first. Fixed in Observer: nothing here changes it.',
            },
            toolAtStart: {
                label: 'Before each start',
                about: 'Off runs the tool only when you ask. Report scans before each start of FXServer and writes to the console when the result changed. Fix applies the fixes before each start. Whatever this says, each start first puts back the copies whose kept copy is gone.',
            },
            toolDifferences: {
                label: 'Copies that differ',
                about: 'Keep the latest copy also fixes copies that differ, keeping the last one registered. Which copy the game uses when they differ is not known for sure: this can change the model, the textures or the draw distance players see.',
            },
            toolEscrowed: {
                label: 'Escrowed resources',
                about: 'Skip only reports resources protected by the asset escrow. Allow fixes their plain files too.',
            },
            toolExcluded: {
                label: 'Excluded resources',
                about: 'One resource name a line, as FXServer knows it, case included. The tool never changes them: put there those a pipeline or a file group keeps.',
            },
            listen: {
                label: 'Address',
                about: 'Where the panel listens. 0.0.0.0 answers on every network of the host; 127.0.0.1 on the host alone, for a reverse proxy on the same machine.',
            },
            hosts: {
                label: 'Host names',
                about: "The names the panel answers to, besides addresses and localhost. The API refuses any other name, which a stranger's page could have pointed at this host.",
            },
            trustedProxies: {
                label: 'Trusted proxies',
                about: 'Reverse proxies whose X-Forwarded-For and X-Forwarded-Proto Observer believes: the audit log then shows the address of each client, and the panel knows it was reached over HTTPS. From any other peer these headers are ignored.',
            },
            accounts: {
                label: 'Accounts and permissions',
                about: 'Add an account, change what it may do, reset its password or sign it out everywhere.',
            },
            roles: {
                label: 'Roles',
                about: 'Named sets of permissions, given to accounts by hand or through their roles on Discord.',
            },
            twoFactorRequired: {
                label: 'Require two-factor authentication',
                about: 'Every account with a password needs a code from an authenticator app. Accounts that sign in with Discord are not asked.',
            },
            discordApplication: {
                label: 'Application ID',
                about: 'On Discord’s developer portal, under General Information.',
            },
            discordSecret: {
                label: 'Client secret',
                about: 'Under OAuth2. Observer keeps it to itself and never shows it again.',
            },
            discordBot: {
                label: 'Bot token',
                about: 'Under Bot. The bot reads your server’s roles and each staff member’s roles. It needs no permission on the server.',
            },
            discordGuild: {
                label: 'Server ID',
                about: 'Your community’s Discord server. Turn on Developer Mode in Discord, then right-click the server.',
            },
            discordAddress: {
                label: 'Panel address',
                about: 'The address the staff open the panel at. HTTPS, under a name listed in observer.toml.',
            },
            discordRedirect: {
                label: 'Redirect to add on Discord',
                about: 'Under OAuth2 › Redirects, exactly as written.',
            },
            discordStaff: {
                label: 'Staff on Discord',
                about: 'The accounts made by a Discord sign-in, and the roles Discord gives each.',
            },
            discordOff: {
                label: 'Turn Discord sign-in off',
                about: 'Discord accounts lose their Discord roles and are signed out now. Your own password keeps working whatever happens to Discord.',
            },
            sftpAddress: {
                label: 'SFTP address',
                about: 'Where SFTP listens: the address and the port people and pipelines connect to.',
            },
            fileGroups: {
                label: 'Groups',
                about: 'Which folders of the server an SFTP access reaches, rule by rule.',
            },
            filePeople: {
                label: 'People',
                about: 'Who logs in over SFTP with their own SSH keys, and with which groups.',
            },
            filePipelines: {
                label: 'Pipelines',
                about: 'Uploads from CI/CD, each with a key of its own.',
            },
            fileSessions: {
                label: 'Live sessions',
                about: 'Who is logged in over SFTP now, what each moved, and closing one.',
            },
            fileLimits: {
                label: 'Transfer limits',
                about: 'The upload rate every session shares, the free space to keep, and the connections before login.',
            },
            language: {
                label: 'Language',
                about: 'The language the panel speaks to you, wherever you sign in.',
            },
            password: {
                label: 'Password',
                about: 'Change your password. Your other sessions are signed out.',
            },
            twoFactor: {
                label: 'Two-factor authentication',
                about: 'A code from an authenticator app after your password, and recovery codes for a lost phone.',
            },
            sessions: {
                label: 'Sessions',
                about: 'Where your account is signed in. Sign out one you do not know.',
            },
            sshKeys: {
                label: 'My SSH keys',
                about: 'The keys you log in with over SFTP.',
            },
            notifications: {
                label: 'Browser notifications',
                about: 'In this browser, while the panel is open in a tab you are not looking at: FXServer crashed, hung, did not start again or stopped answering, a new build failed its trial, or an alert rule of the log channels matched a line you read. Only what your account can see.',
            },
            refusalMessage: {
                label: 'Refusal message',
                about: 'What a banned player reads when the server refuses them, or drops them. {reason}, {ends}, {id}, {name} and {by} are filled in.',
            },
            kickMessage: {
                label: 'Kick message',
                about: 'What a player reads when the staff kicks them, or kicks everyone. {reason} and {by} are filled in.',
            },
            mapImagery: {
                label: 'Map',
                about: "What the Live map draws under the players. Atlas, Satellite and Roads are Rockstar's own maps of GTA V: each browser that opens the Live map loads them from Rockstar's servers, which then see its address. Observer neither ships nor keeps them. My image and Grid load nothing from elsewhere.",
            },
            mapImage: {
                label: 'My image',
                about: "For another map than Rockstar's, a custom island or RedM's for one: the path of an image on this host that you have the right to use, PNG, JPEG or WebP, up to 16,384 px a side and 64 MB. Observer keeps a copy in its data folder; only accounts that see the live map load it. It shows once Map is set to My image and the image is placed.",
            },
            mapBounds: {
                label: 'Where the image sits in the game',
                about: "The game coordinates of the image's edges. Stand somewhere you know on the image, pick yourself, then click where you stand; do it again far from the first spot. Or type the four edges.",
            },
            mapTiers: {
                label: 'Colours by play time',
                about: 'Play time Observer saw, plus what came from txAdmin. A player is new under the first threshold and a veteran from the second.',
            },
            mapCadence: {
                label: 'Positions sent every',
                about: 'The server reads positions only while someone has the map open, and stops within 30 seconds after the last one leaves. They need OneSync.',
            },
            logsRetention: {
                label: 'Keep lines for',
                about: "Lines older than this are deleted every hour, Observer's own included, but in the channels that keep theirs for another time. Forgetting a player deletes theirs at once.",
            },
            logsPrivate: {
                label: 'Private channels',
                about: "Only the staff who may read the private channels see these, as they do Observer's console commands and staff actions, and the lines a resource marks private.",
            },
            logsAlerts: {
                label: 'Alert rules',
                about: 'Each line is read against these as it comes, Observer’s own included. A rule that matches tells the staff who read the line, once for the lines that came together, and can note a finding.',
            },
            logsChannels: {
                label: 'Channels of their own',
                about: 'Who reads a channel, and how long its lines stay. A channel given roles shows only to the accounts that hold one of them, by hand or through Discord, and to the owner, on top of the permissions it already takes. Its own retention runs at the next hourly pass.',
            },
            clothingExports: {
                label: 'Download a built resource',
                about: 'A resource’s page offers its last build as a zip, to share or keep. Off, nobody downloads one.',
            },
            clothingLogBuilds: {
                label: 'Write each build to the logs',
                about: 'Each build goes to the audit log and to the Clothing channel of the logs. One follows every change.',
            },
            clothingKeepVersions: {
                label: 'Versions kept a resource',
                about: 'The latest ones besides the one in place and the ones Redo reaches, from 5 to 10,000. Empty keeps every one.',
            },
            clothingKeepTrash: {
                label: 'Days the trash is kept',
                about: 'Deleted garments and resources, from 1 to 3,650 days. Empty keeps them for good.',
            },
            clothingTextureBudget: {
                label: 'Texture dictionaries at most',
                about: 'A finding warns when the resources together stream more, from 100 to 155,500: the game’s TxdStore pool, 105,500 under FiveM Legacy and up to 50,000 more by the cfg, is shared with vehicles and maps. Empty warns about nothing.',
            },
            clothingStreamBudget: {
                label: 'Megabytes streamed at most',
                about: 'A finding warns when the resources together stream more, from 10 to 100,000. Empty warns about nothing.',
            },
            clothingDropFolder: {
                label: 'Drop folder',
                about: 'A folder under the server data folder, which SFTP reaches: files left there go into a resource once they stop changing, then move to imported/ or refused/.',
            },
            clothingPedPreview: {
                label: 'Draw garments on the ped',
                about: 'The 3D previews offer the freemode ped under each garment, once its files are sent below.',
            },
            clothingPed: {
                label: 'Freemode ped files',
                about: 'The ped each garment is drawn on, for each gender.',
            },
            clothingPedAnimations: {
                label: 'Play clips on the ped',
                about: 'The previews on the ped offer the clips sent below, played by the ped and the garment together. It needs the ped drawn above.',
            },
            clothingPedClips: {
                label: 'Ped clips',
                about: 'The .ycd animations the ped plays in the previews.',
            },
            clothingStore: {
                label: 'Check the store',
                about: 'Reads every file of the clothing store again against its digest and looks for every file a garment names. Repair puts back what it can from a kept build or the server’s resource.',
            },
            clothingPrune: {
                label: 'Sweep the store',
                about: 'Takes away now the versions, trash and files these settings no longer keep. Observer also sweeps on its own.',
            },
            entitiesCadence: {
                label: 'Entities listed every',
                about: 'Only while someone has the Entities page or the map layer open. Shorter is fresher and costs the server more; it spaces its sweeps out by itself when one costs it too much. They need OneSync.',
            },
            tokenMatches: {
                label: 'Hardware tokens to match',
                about: "How many of a ban's hardware tokens a player must show to be refused by them alone. Any identifier the ban holds refuses at once; 0 never refuses on tokens alone.",
            },
            banTemplates: {
                label: 'Ban templates',
                about: 'The reasons you ban for most, each with its usual length. The ban dialog offers them in this order: picking one fills in the reason and the length, which the staff can still change.',
            },
            allowlistEnabled: {
                label: 'Approved players only',
                about: 'A player who is not approved is refused with the message below, and what they asked shows on the Allowlist page. Bans come first. Players already connected stay.',
            },
            allowlistMessage: {
                label: 'Refusal message',
                about: 'What a player who is not approved reads when the server refuses them. {id} is the ID of their request and {name} their FiveM name. Keep {id}: the staff finds the request by it.',
            },
            maintenanceMessage: {
                label: 'Maintenance message',
                about: 'What a player reads when the server refuses them during maintenance. {name} is their FiveM name.',
            },
            maintenancePasses: {
                label: 'Who still gets in',
                about: 'These players get in during maintenance, approved on the allowlist or not. Bans still apply. A panel account has no licence: add the player each person plays as.',
            },
            maintenanceServerName: {
                label: 'Name in the server list',
                about: "The name the server takes in FiveM's server list while maintenance is on; it gets its own back after. Leave it empty to keep its name. FXServer tells the list within three minutes; when the list shows it is up to Cfx.re.",
            },
        } satisfies Record<SettingId, { label: string; about: string }>,
        applies: {
            now: 'Applies at once',
            nextDownload: 'From the next download',
            nextStart: 'At the next start of FXServer',
            observerStart: 'At the next start of Observer',
            withinHour: 'Within the hour',
            nextRun: 'At the next scan, fix or start',
            cleanup: 'At the next cleanup',
            file: 'In observer.toml, then a restart of Observer',
        } satisfies Record<SettingApplies, string>,
        /** How the save bar says when the changes apply, joined: `applies at once and at the next start`. */
        appliesWhen: {
            now: 'at once',
            nextDownload: 'from the next download',
            nextStart: 'at the next start',
            observerStart: 'when Observer next starts',
            withinHour: 'within the hour',
            nextRun: 'at the next scan, fix or start',
            cleanup: 'at the next cleanup',
            file: 'once Observer restarts',
        } satisfies Record<SettingApplies, string>,
        changed: 'Changed',
        bar: {
            changes: (value: number) => count(value, { one: 'unsaved change', other: 'unsaved changes' }),
            applies: (when: string[]) => `applies ${list(when)}`,
            notSaved: 'Not saved yet',
            discard: 'Discard',
            save: 'Save',
        },
        /** The way from a page to its settings, which used to sit at its bottom. */
        moved: (category: string) => `Settings · ${category}`,
        movedAbout: {
            schedule:
                'Restart times or interval, time zone, warnings, and when a restart is skipped or added: after a start, with no one online, past a memory limit.',
            artifacts:
                'Builds to keep, going back to the last healthy build, following the latest, test branches.',
            changes: 'What a snapshot looks at, what it keeps, and how long starts stay.',
            drops: 'How long player sessions and their crash and kick texts stay.',
            players: "How long player data stays, and taking in txAdmin's players.",
            tools: 'What the tool does before each start, and the resources it leaves alone.',
        },
        launch: {
            runSetup: 'Run the setup',
            openArtifacts: 'Open the FXServer builds page',
            groups: { files: 'Files', game: 'Game', hang: 'Hang detection', stop: 'Stop' },
            stopHoldRange: 'A whole number of seconds, from 5 to 600.',
            heldBy: (resources: string[]) =>
                `${resources.length === 1 ? 'Holds' : 'Hold'} each stop now: ${list(resources)}.`,
            heldByNone: 'No resource of the running server holds its stops.',
            onesync: {
                on: {
                    name: 'On',
                    about: 'Up to 2,048 slots, as many as your key allows. The server keeps the world and sends each player what is around them. What most servers run, and the default.',
                },
                legacy: {
                    name: 'Legacy',
                    about: 'The older OneSync, up to 64 slots, and every player receives every entity. Only for resources that still need it.',
                },
                off: {
                    name: 'Off',
                    about: "No OneSync: at most 32 slots, and the players' games sync entities among themselves.",
                },
            } satisfies Record<OneSync, { name: string; about: string }>,
            onlyOn: 'Up to 2,048 slots, as many as your key allows. The server keeps the world and sends each player what is around them. FiveM Enhanced runs no other mode.',
            advanced: 'Convars',
            argumentsSet: (value: number) =>
                value === 0 ? 'None set' : count(value, { one: 'convar', other: 'convars' }),
            convars: {
                catalog: (build: string) =>
                    `Names and values are suggested from the sources of FXServer ${build}. A convar they do not declare still goes on the command line as typed.`,
                kinds: {
                    bool: 'true or false',
                    int: 'whole number',
                    float: 'number',
                    string: 'text',
                    enum: 'one of its values',
                } satisfies Record<ConvarKind, string>,
                defaultValue: (value: string) => (value === '' ? 'empty by default' : `default ${value}`),
                defaultInCode: 'default set by FXServer',
                values: (values: string) => `values ${values}`,
                orAnyNumber: 'or any build number',
                flags: {
                    archive: 'archived',
                    serverInfo: 'public',
                    replicated: 'sent to players',
                    readOnly: 'set at start only',
                    userPref: 'user preference',
                    internal: 'internal',
                    scriptRestricted: 'hidden from scripts',
                } satisfies Record<ConvarFlag, string>,
                windows: 'Windows only',
                linux: 'Linux only',
                comment: (text: string) => `Comment in the sources: “${text}”`,
                undeclared: 'FXServer reads it, but its sources declare no type or default.',
                unknown: (build: string) =>
                    `Not declared in the sources of FXServer ${build}: passed as typed.`,
                cfgSets: (file: string, line: number, value: string) =>
                    `${file} line ${line} sets ${value}. FXServer runs the cfg after the command line: ${value} applies.`,
                cfgSetsSame: (file: string, line: number) => `${file} line ${line} sets the same value.`,
                cfgSetsSecret: (file: string, line: number) =>
                    `${file} line ${line} sets it too, and its value applies: FXServer runs the cfg after the command line.`,
                inCfg: (value: number) =>
                    `Set by your cfg: ${count(value, { one: 'more convar', other: 'more convars' })}`,
                secret: 'secret, not shown',
                place: (file: string, line: number) => `${file}:${line}`,
                incomplete:
                    'Your cfg runs files Observer did not read, outside the server data folder or past what it reads: a convar set there is not shown.',
                unreadable: (file: string) =>
                    `Observer could not read ${file}, so what it sets is not shown.`,
            },
        },
        restarts: {
            openSchedule: 'Open the Restarts page',
            groups: { when: 'When', around: 'Around each restart' },
            memoryGigabytes: 'Limit in GB',
            memoryNeedsStatistics:
                "Statistics are off, so Observer does not read FXServer's memory and this limit does nothing.",
        },
        notifications: {
            group: 'This browser',
            blocked: {
                insecure:
                    'Browsers show notifications only to a panel reached over HTTPS, or opened on the machine Observer runs on.',
                unsupported: 'This browser shows no notifications.',
                denied: "This browser blocks the panel's notifications: allow them in the site's settings, then turn this on.",
            },
        },
        builds: {
            openArtifacts: 'Open the FXServer builds page',
        },
        map: {
            openMap: 'Open the Live map',
            imagery: {
                atlas: 'Atlas',
                satellite: 'Satellite',
                roads: 'Roads',
                image: 'My image',
                grid: 'Grid',
            } satisfies Record<MapImagery, string>,
            path: 'Path on this host',
            use: 'Use this image',
            remove: 'Remove the image',
            none: 'No image yet.',
            image: (width: number, height: number, size: string, by: string, at: string) =>
                `${formatNumber('en', width)} × ${formatNumber('en', height)} px · ${size} · added by ${by}, ${at}`,
            added: 'Image added.',
            removed: 'Image removed.',
            ways: { players: 'Two players', edges: 'Edges' },
            spot: (index: number) => (index === 1 ? 'First spot' : 'Second spot'),
            pick: 'Who stands there',
            pickNobody: 'Pick a connected player',
            clickWhere: 'Then click where they stand on the image.',
            standsAt: (name: string, x: string, y: string) => `${name} at ${x}, ${y}`,
            onImage: (x: string, y: string) => `On the image: ${x}, ${y} px`,
            notClicked: 'Not placed on the image yet',
            tiles: {
                cutting: 'Being cut into tiles, once, so that the map loads only what it shows…',
                ready: (zooms: number) =>
                    `Cut into tiles over ${count(zooms, { one: 'zoom', other: 'zooms' })}: the map loads only what it shows, down to the image's own pixels.`,
                tooLarge:
                    'Too large to cut as a JPEG, a WebP or an interlaced PNG: the map loads it whole. Saved as a PNG without interlacing, it is cut whatever its size.',
                failed: 'It could not be cut into tiles: the map loads it whole.',
            },
            apply: 'Place the image',
            tooClose: 'The two spots are too close together: pick spots far apart, across the map.',
            noOneOnline:
                'No player is connected with a position: start the server and join it to place the image by players, or type the edges.',
            edges: { west: 'West x', east: 'East x', south: 'South y', north: 'North y' },
            calibrated: 'Placed',
            notCalibrated: 'Not placed',
            edgesInvalid: 'East must be greater than west and north greater than south.',
            newUnder: 'New under',
            veteranFrom: 'Veteran from',
            hours: 'h',
            tiersInvalid: 'The veteran threshold must be above the new one.',
            seconds: (value: number) => `${formatNumber('en', value)} s`,
            saved: 'Saved.',
            discarded: 'Changes discarded.',
            readOnly:
                'Your account can read these; changing them takes the permission to change settings, and the image the owner.',
            loadFailed: 'These settings could not be read.',
        },
        discord: {
            on: 'On',
            off: 'Off',
            loadFailed: 'The Discord settings could not be loaded.',
            application: 'Discord application',
            savedAt: (when: string) => `Saved ${when}`,
            saved: 'The Discord settings were saved. Discord saw the bot on the server.',
            turnedOn: 'Discord sign-in is on. Link roles in Users and permissions.',
            discarded: 'Your changes were discarded.',
            secretSaved: 'Saved',
            replace: 'Replace',
            replaceThe: (name: string) => `Replace the ${name}`,
            secretNames: { clientSecret: 'client secret', botToken: 'bot token' },
            failingSince: (when: string) => `Last read at ${when}.`,
            keptMeanwhile: 'Discord accounts keep the roles last read until Discord answers again.',
            ownerKeeps: 'Your own password keeps working whatever happens to Discord.',
            steps: {
                title: 'Set it up in four steps',
                application:
                    'Make an application on Discord’s developer portal, and copy its application ID and client secret.',
                redirect: 'Add this redirect under OAuth2 › Redirects:',
                bot: 'Add its bot to your community’s server, with no permission: it only reads roles.',
                form: 'Fill in the form below and save, then link roles in Users and permissions.',
            },
            staff: 'Staff on Discord',
            readEvery: 'Roles read again every 2 minutes',
            readAt: (when: string) => `Roles read again every 2 minutes · last at ${when}`,
            noStaff: 'Nobody has signed in with Discord yet.',
            noRole: 'No linked role left',
            noAccess: 'No access',
            turnOff: {
                title: 'Turn Discord sign-in off',
                button: 'Turn off…',
                confirmTitle: 'Turn Discord sign-in off?',
                confirmBody:
                    'Discord accounts lose their Discord roles and are signed out now. The links between roles stay, for when you turn it on again.',
                submit: 'Turn off',
            },
        },
        logs: {
            openLogs: 'Open the Logs page',
            days: (value: number) => count(value, { one: 'day', other: 'days' }),
            add: 'Add',
            addLabel: 'A channel to make private',
            addPlaceholder: 'Add a channel…',
            invalid: "A resource's channel: lowercase letters, digits, - and _, 32 at most.",
            remove: (name: string) => `Make ${name} public again`,
            none: 'No channel is private but the console and the staff actions.',
            noChannelSettings:
                'Every channel is read by the staff who read the log channels, and keeps its lines as long as the others.',
            addChannelPlaceholder: 'Add a channel…',
            addChannel: 'Add the channel',
            invalidChannel:
                "A channel's name: lowercase letters, digits, - and _, 32 at most, or one of Observer's.",
            forgetChannel: (name: string) => `Give ${name} the default settings again`,
            keepFor: (name: string) => `Keep the lines of ${name} for`,
            defaultDays: (days: number) => `As the others (${count(days, { one: 'day', other: 'days' })})`,
            keptDays: (days: number) => count(days, { one: 'day', other: 'days' }),
            everyReader: 'Everyone who reads the log channels',
            readers: (name: string) => `Roles that read ${name}`,
            addRole: (name: string) => `Give a role ${name}`,
            addRolePlaceholder: 'Add a role…',
            removeRole: (role: string, name: string) => `Take ${name} from ${role}`,
            deletedRole: 'Deleted role',
            noRoles: 'No role exists yet: roles are made in Users and permissions.',
            alerts: {
                none: 'No rule yet: lines come and go without telling anyone.',
                everyChannel: 'Every channel',
                atLeast: {
                    info: 'any level',
                    success: 'any level',
                    warning: 'warnings and errors',
                    error: 'errors only',
                } satisfies Record<LogLevel, string>,
                notifies: 'Tells the staff',
                notes: 'Findings',
                enabled: (name: string) => `Rule ${name} reads the lines`,
                edit: (name: string) => `Edit ${name}`,
                remove: (name: string) => `Delete ${name}`,
                add: 'Add a rule',
                addTitle: 'New alert rule',
                editTitle: 'Edit the rule',
                submitAdd: 'Add the rule',
                submitEdit: 'Keep the changes',
                name: 'Name',
                nameMissing: 'Give the rule a name, 64 characters at most.',
                channels: 'Channels',
                channelsHint: 'Their names, apart by spaces. Empty for every channel.',
                channelWrong: (name: string) => `${name} is no channel’s name.`,
                search: 'Words',
                searchHint:
                    'Each must start a word of the line, as the Logs page searches. Empty for any line.',
                narrowsNothing:
                    'Give it a channel, words or a level: a rule that matched every line would flood the panel.',
                notify: 'Tell the staff',
                notifyAbout:
                    'Each match comes up in the panel of the staff who read the line, and as a notification in the browsers that asked for one.',
                finding: 'Note it on the Findings page',
                findingAbout:
                    'Counts the matches by rule and resource, with their channel, until the next start. The line itself stays in its channel.',
                doesNothing: 'A rule tells the staff, notes a finding, or both.',
            },
            saved: 'Saved.',
            discarded: 'Changes discarded.',
            readOnly: 'Your account can read these; changing them takes the permission to change settings.',
            loadFailed: 'These settings could not be read.',
        },
        clothing: {
            open: 'Open Clothing',
            loadFailed: 'These settings could not be read.',
            saved: 'Saved.',
            discarded: 'Back to the saved settings.',
            readOnly: 'Your account can read these; changing them takes the permission to manage clothing.',
            offered: 'Offered',
            kept: 'Kept and warned about',
            none: 'No limit',
            prune: 'Sweep now',
            pedAbout:
                'These are files of your own game install: the freemode ped’s .yft, with its skeleton, and its body parts, such as uppr_000_r.ydd, with their textures. Observer ships none of them and keeps them for the previews only. Send the folder that holds them.',
            pedNone: 'No ped sent yet.',
            pedHeld: (parts: number, textured: number) =>
                `Skeleton read, ${count(parts, { one: 'body part', other: 'body parts' })}, ${formatNumber('en', textured)} with a texture.`,
            pedSend: 'Send the files…',
            pedReplace: 'Send them again…',
            pedSendFor: (gender: string) => `Send the ${gender} ped’s files`,
            clipsAbout:
                'These are files of your own game install: .ycd animation dictionaries made for the freemode ped. Observer ships none of them and keeps them for the previews only. Sending new ones replaces those sent before.',
            clipsSend: 'Send .ycd files…',
            clipsHeld: (clips: number) =>
                clips === 0
                    ? 'No clip yet, or clips are off.'
                    : `${count(clips, { one: 'clip', other: 'clips' })} the ped plays.`,
            clipsSent: (files: number) => `${count(files, { one: 'file', other: 'files' })} sent.`,
            clipBound: (percent: number) =>
                `${formatNumber('en', percent)}% of the bones it moves are the ped’s`,
            check: 'Check',
            repair: 'Repair',
            checked: (files: number, bytes: string) =>
                `${count(files, { one: 'file', other: 'files' })} read again, ${bytes}.`,
            healthy: 'Every file matches its digest, and none a garment names is missing.',
            damaged: (files: number) =>
                `${count(files, { one: 'file no longer matches', other: 'files no longer match' })} its digest.`,
            missing: (files: number) =>
                `${count(files, { one: 'file a garment names is', other: 'files garments name are' })} missing.`,
            repaired: (files: number) => `${count(files, { one: 'file', other: 'files' })} put back.`,
            dropOn: 'Watch a drop folder',
            dropPath: 'Folder under the server data folder',
            dropProject: 'Into the resource',
            dropPack: 'Pack filled first',
            dropFirstAddon: 'Its first addon pack',
            dropNoProject: 'Start a clothing resource first: the drop folder fills one.',
            swept: (versions: number, trash: number, files: number, bytes: string) =>
                `${count(versions, { one: 'version', other: 'versions' })}, ${count(trash, { one: 'trashed item', other: 'trashed items' })} and ${count(files, { one: 'file', other: 'files' })} taken away: ${bytes} freed.`,
        },
        entities: {
            openEntities: 'Open the Entities page',
            seconds: (value: number) => `${formatNumber('en', value)} s`,
            saved: 'Saved. The server follows from its next sweep.',
            discarded: 'Changes discarded.',
            readOnly: 'Your account can read these; changing them takes the permission to change settings.',
            loadFailed: 'These settings could not be read.',
        },
        allowlist: {
            openAllowlist: 'Open the allowlist',
            on: 'On',
            off: 'Off',
            approved: (value: number) =>
                `${count(value, { one: 'player is', other: 'players are' })} approved.`,
            insert: 'Insert',
            preview: 'What the player reads',
            example: { id: '7KQ-2XP', name: 'kaito' },
            messageMissing: 'Write a message: a refused player always reads one.',
            messageTooLong: (max: number) => `${formatNumber('en', max)} characters at most.`,
            idMissing:
                'This message gives no {id}: a refused player cannot tell the staff which request is theirs.',
            saved: 'Saved. The next connection goes by it.',
            discarded: 'Changes discarded.',
            readOnly: 'Your account can read these; changing them takes the permission to change settings.',
            loadFailed: 'These settings could not be read.',
        },
        maintenance: {
            on: 'On',
            off: 'Off',
            insert: 'Insert',
            preview: 'What the player reads',
            example: { name: 'kaito' },
            messageMissing: 'Write a message: a refused player always reads one.',
            messageTooLong: (max: number) => `${formatNumber('en', max)} characters at most.`,
            nameTooLong: (max: number) =>
                `${formatNumber('en', max)} characters at most: the server list keeps no more of a name.`,
            saved: 'Saved. The next refusal reads it.',
            discarded: 'Changes discarded.',
            readOnly: 'Your account can read these; changing them takes the permission to change settings.',
            loadFailed: 'These settings could not be read.',
            passes: {
                loading: 'Loading the list',
                loadFailed: 'The list could not be read.',
                empty: 'No one is on the list: during maintenance, the server refuses every player.',
                noName: 'No name yet',
                added: (by: string, day: string) => `${by} · ${day}`,
                remove: 'Remove',
                removeOf: (who: string) => `Remove ${who}`,
                removedNotice: (who: string) => `${who} is off the list.`,
                field: "A player's name, or a licence",
                fieldLicence: 'A licence',
                hint: 'Typing a name lists the players Observer knows, those online first.',
                hintLicence:
                    "license: and 40 hex digits, as a player's profile shows it. The 40 digits alone work too.",
                suggestions: 'Players Observer knows',
                online: 'online',
                noMatch:
                    'No player Observer knows starts with this. Paste the licence of someone it has not seen.',
                picked: (name: string, licence: string) => `${name} · ${licence}`,
                note: 'Name or note',
                noteHint:
                    'Who it is, for whoever reads the list. Their FiveM name shows once they have joined.',
                noteTooLong: (max: number) => `${formatNumber('en', max)} characters at most.`,
                pickFirst: 'Pick a player in the list, or paste a licence.',
                add: 'Add',
                addedNotice: (who: string) => `${who} gets in during maintenance.`,
            },
        },
        bans: {
            openBans: 'Open the Bans page',
            insert: 'Insert',
            preview: 'Preview, with an example ban',
            example: {
                reason: 'Aimbot, seen on stream',
                ends: '2026-11-16 21:04 (Europe/Paris)',
                code: 'K7QM-2XPA',
                name: 'kaito',
                by: 'maxime',
            },
            messageMissing: 'Write a message: a banned player always reads one.',
            messageTooLong: (max: number) => `${formatNumber('en', max)} characters at most.`,
            bans: 'Bans',
            kicks: 'Kicks',
            kickPreview: 'Preview, with an example kick',
            kickExample: { reason: 'RDM at the hospital', by: 'maxime' },
            kickMessageMissing: 'Write a message: a kicked player always reads one.',
            kickSaved: 'Saved. The next kick reads it.',
            tokensOutOfRange: (max: number) => `From 0 to ${formatNumber('en', max)}.`,
            templates: 'Templates, in the order the ban dialog offers them',
            noTemplates: 'No template yet: the ban dialog asks for a length and a reason each time.',
            addTemplate: 'Add a template',
            templatesFull: (max: number) =>
                `${formatNumber('en', max)} templates at most: remove one to add another.`,
            moveUp: (template: string) => `Move “${template}” up`,
            moveDown: (template: string) => `Move “${template}” down`,
            editTemplate: (template: string) => `Edit “${template}”`,
            removeTemplate: (template: string) => `Remove “${template}”`,
            templateDialog: {
                add: 'Add a template',
                edit: 'Edit the template',
                reasonHint: 'What the ban dialog fills in as the reason, which the banned player reads.',
                listed: 'This reason is listed already with this length.',
                kept: 'It is kept once you save the settings.',
                submitAdd: 'Add',
                submitEdit: 'Done',
            },
            saved: 'Saved. The next connection and the next ban read it.',
            discarded: 'Changes discarded.',
            readOnly: 'Your account can read these; changing them takes the permission to change settings.',
            loadFailed: 'These settings could not be read.',
        },
        data: {
            changes: 'File changes',
            drops: 'Player drops',
            players: 'Players',
            statistics: 'Statistics',
            openChanges: 'Open the File changes page',
            samples: (days: number) => `Five-second samples · ${count(days, { one: 'day', other: 'days' })}`,
            minutes: (days: number) => `Minute averages · ${count(days, { one: 'day', other: 'days' })}`,
            hours: 'Hour averages and runs · kept for good',
            loadFailed: 'These values could not be read.',
        },
        tools: {
            openTools: 'Open the Tools page',
        },
        backups: {
            openBackups: 'Open the Backups page',
            noTimes: 'No fixed time',
            noDestination: 'None yet: a backup needs somewhere to go.',
            destination: (name: string, enabled: boolean) => (enabled ? name : `${name} (turned off)`),
        },
        features: {
            count: (on: number, all: number) => `${formatNumber('en', on)} of ${formatNumber('en', all)} on`,
            locked: 'A feature locked in observer.toml cannot be turned on from here, even by the owner: only someone with access to the machine can.',
            readOnly:
                'Your account can see these switches; only the owner turns a feature on or off, with the password asked again.',
            alwaysOn: 'Always on',
            alwaysOnBody:
                "supervision of FXServer, the live console and its logs, accounts and sign-in, the audit log, the restart schedule and FXServer's builds. Observer cannot run without them.",
            loadFailed: 'The features could not be read.',
            states: {
                on: 'On',
                off: 'Off',
                locked: 'Locked off in observer.toml',
                notConfigured: 'On, but it waits for its address',
                portRefused: 'On, but its port did not open',
                requires: (names: string[]) => `On, but waits for ${list(names)}`,
                pending: {
                    now: 'On, starting',
                    nextServerStart: 'On from the next start of FXServer',
                    observerRestart: 'On from the next start of Observer',
                } satisfies Record<Applies, string>,
            },
            turnOn: {
                now: 'Turning it on applies at once',
                nextServerStart: 'Turning it on applies at the next start of FXServer',
                observerRestart: 'Turning it on takes a restart of Observer',
            } satisfies Record<Applies, string>,
            turnOff: {
                now: 'Turning it off applies at once',
                nextServerStart: 'Turning it off applies at the next start of FXServer',
                observerRestart: 'Turning it off takes a restart of Observer',
            } satisfies Record<Applies, string>,
            cadences: {
                every: (every: string) => `every ${every}`,
                continuous: 'always running',
                observerStart: 'at each start of Observer',
                serverStart: 'at each start of FXServer',
                crash: 'after a crash',
                hang: 'when FXServer hangs',
            },
            listens: (address: string) => `listens on ${address}`,
            serverFolder: {
                untouched: null,
                reads: 'reads the server folder',
                writes: 'writes into the server folder',
            } satisfies Record<ServerFolder, string | null>,
            file: (path: string, size: string | null) => (size === null ? path : `${path} · ${size}`),
            whileOff: (tasks: string[]) => `While off, it still finishes ${list(tasks)}.`,
            tasks: {
                sftpServer: 'the SFTP server',
                sftpUpkeep: 'the count of failed SFTP logins',
                uploadsSweep: 'the cleanup of unfinished uploads',
                snapshots: 'the snapshot of the server folder',
                changesUpkeep: 'the retention of file changes',
                toolsAtStart: 'the tool before each start',
                toolsHeal: 'putting back the entries a fix took out',
                processRecords: 'the records of processes',
                connections: 'the list of connections',
                crashAnalysis: 'the analysis of crashes',
                hangSnapshot: 'the snapshot of a hung server',
                diagnosticsUpkeep: 'the retention of crash dumps',
                sampler: 'the sampler',
                metricsUpkeep: 'the aggregates and retention of statistics',
                playersFollower: 'following players as they come and go',
                dropsWorker: 'the analysis of drops',
                updateCheck: 'the check for a newer release',
                updateProbation: 'settling an update once Observer restarted',
                hookLines: "the two lines in the build's Lua scheduler",
                hookCounts: 'reading what the resources count',
                entityList: 'listing the entities while someone looks at them',
                logWriter: 'writing the lines of the log channels',
                logsUpkeep: 'the retention of the log channels',
                clothingBuilds: 'building each clothing project after a change',
                clothingDeploy: 'putting the clothing builds in place before a start',
                viewResource: "writing the player views' resource into FXServer's build",
                viewRelay: "relaying a player's view while someone watches it",
                nodesPort: "taking the nodes' connections on the hub's port",
                hubLink: 'keeping the link to the hub open',
            } satisfies Record<FeatureTask, string>,
            turnedOn: (name: string) => `${name} is on.`,
            turnedOnLater: (name: string, state: string) => `${name}: ${state}.`,
            turnedOff: (name: string) => `${name} is off: its tasks have stopped.`,
        },
        sftpAddress: {
            waits: 'It waits for its address, which the owner gives under File access.',
            refusedShort: 'Its port did not open on the address it was given.',
            give: 'Give it its address',
            see: 'See why',
            ownerGives: 'SFTP is on, but it waits for its address: the owner gives it on this page.',
            none: 'No address yet: SFTP listens nowhere, and nobody connects.',
            listening: (listen: string) => `Listening on ${listen}`,
            closed: (listen: string) => `Not listening. Its address is ${listen}.`,
            off: (listen: string) =>
                `SFTP is turned off under Features. Turned on, it listens on ${listen} at once.`,
            locked: (listen: string) =>
                `observer.toml turns SFTP off, so it listens nowhere. Its address is ${listen}.`,
            refused: (listen: string) => `The port did not open on ${listen}.`,
            said: (reason: string) => `The host said: ${reason}`,
            key: 'Host key',
            copyKey: 'Copy the fingerprint of the host key',
            pinned: 'observer.toml names this address, so it is changed in that file, followed by a restart of Observer. Without its [sftp] section, the address is given here.',
            reach: 'Who reaches the port',
            reaches: {
                every: 'Other machines',
                local: 'This machine only',
                other: 'One address',
            },
            reachAbout: {
                every: "Listens on every address of the host (0.0.0.0). The port also has to be let through the host's firewall, and your provider's if it has one.",
                local: 'Listens on 127.0.0.1: for an SSH tunnel, or a program on the host itself. No other machine reaches it.',
                other: "Listens on one of the host's own addresses, a private network's for one.",
            },
            host: 'Address',
            hostHint: 'An IP address of the host, not a name.',
            port: 'Port',
            portHint: '1 to 65535. Observer suggests 40126.',
            open: 'Open the port',
            move: 'Move the port',
            again: 'Try again',
            close: 'Close the port',
            applies: 'Applies at once: neither Observer nor FXServer restarts.',
        },
        servers: {
            list: 'Servers',
            off: 'Several servers is off: Observer runs its first server alone. Turn it on under Features to add more.',
            loadFailed: 'The servers could not be read.',
            notRunning: 'Not running',
            rename: 'Rename',
            name: 'Name',
            save: 'Save',
            renamed: 'Renamed.',
            moved: 'Order saved.',
            up: (name: string) => `Move ${name} up`,
            down: (name: string) => `Move ${name} down`,
            remove: (name: string) => `Remove ${name}…`,
            removeTitle: (name: string) => `Remove ${name}?`,
            removeAbout:
                'Its launch settings, schedule, builds choice, backups settings, tools and records go. Its folder in Observer’s data folder is set aside under servers/.removed, and its server folder is left as it is. Its FXServer must be stopped first.',
            removeConfirm: 'Remove the server',
            removed: 'Removed.',
            add: 'Add a server',
            id: 'ID',
            idHint: 'In the panel’s addresses and the data folder: it never changes.',
            idRule: (max: number) =>
                `Lowercase letters, digits and hyphens, ${max} at most, not first or last.`,
            nameMissing: 'Give the server a name.',
            addButton: 'Add',
            added: (name: string) => `${name} added. Set up its folder under Launch, then choose its build.`,
        },
        nodes: {
            list: 'Nodes',
            off: 'This Observer is no hub. Give observer.toml a [hub] section, turn the Hub feature on under Features, then restart Observer.',
            loadFailed: 'The nodes could not be read.',
            empty: 'No node yet. Add one below: the hub then shows the string to paste into it.',
            states: {
                pairing: 'Waiting to pair',
                expired: 'String expired',
                online: 'Online',
                offline: 'Offline',
                outdated: 'To update',
            },
            key: (key: string) => `key ${key}`,
            onlineSince: (when: string) => `Online since ${when}.`,
            lastSeen: (when: string) => `Last seen ${when}.`,
            neverSeen: 'Not seen since it paired.',
            runs: (version: string) => `Observer ${version}.`,
            outdated: (version: string | null) =>
                version === null
                    ? 'Runs another version of Observer than this hub: update one of them.'
                    : `Runs Observer ${version}, another version than this hub: update one of them.`,
            waiting: (until: string) => `Its string works until ${until}.`,
            expired: 'Its string expired unused: show a new one to pair it.',
            servers: 'Servers',
            lastServers: 'Servers, as last seen',
            notRunning: 'not running',
            serverState: (name: string, state: string) => `${name} · ${state}`,
            newString: 'New pairing string',
            askUpdate: "Ask to run this hub's version",
            updateAsked: (name: string) =>
                `${name} runs this hub's version at its next attempt to connect, if its owner lets the hub run code on its host. Its audit log says why not otherwise.`,
            updateAskedAt: (when: string) => `Asked to run this hub's version ${when}.`,
            remove: (name: string) => `Remove ${name}…`,
            removeTitle: (name: string) => `Remove ${name}?`,
            removeAbout:
                'The hub forgets its key and closes its link: it can no longer connect, and the copies of its audit log kept here go. Its servers go on running on their host. To pair it again, add it anew.',
            removeConfirm: 'Remove the node',
            removed: 'Removed.',
            add: 'Add a node',
            name: 'Name',
            id: 'ID',
            idHint: "In the hub's addresses and in the audit log: it never changes.",
            idRule: (max: number) =>
                `Lowercase letters, digits and hyphens, ${max} at most, not first or last.`,
            nameMissing: 'Give the node a name.',
            addButton: 'Add',
            pairing: {
                title: (name: string) => `Pair ${name}`,
                body: 'On the node, with its Node feature on, paste this string under Settings › Node. Or run observer node pair on its host, and paste it there.',
                once: (until: string) =>
                    `It is shown once, pairs once, and works until ${until}. Whoever holds it can pair as this node until then: pass it on as you would a password.`,
                again: 'The node keeps its link until it pairs with this string; the key it brings then replaces the one before.',
                label: 'Pairing string',
                done: 'Done',
            },
        },
        node: {
            off: 'This Observer is no node. Turn the Node feature on under Features, then restart Observer.',
            loadFailed: 'The link to the hub could not be read.',
            pair: 'Pair with a hub',
            pairing: 'Pairing string',
            pairingHint:
                "The hub's owner adds this Observer under Settings › Nodes, which shows the string once. It works once, for 30 minutes.",
            pairButton: 'Pair',
            pairingMissing: 'Paste the string the hub shows.',
            paired: (url: string) => `Paired with ${url}.`,
            hub: 'Hub',
            link: 'Link',
            links: {
                connecting: 'Connecting',
                online: 'Connected',
                offline: 'Not connected',
                outdated: 'Versions differ',
                revoked: 'Refused by the hub',
            },
            since: (when: string) => `since ${when}`,
            revokedAbout:
                "The hub no longer knows this Observer's key: it was removed at the hub, or the key file was lost. Forget the hub, then pair again with a new string.",
            outdatedAbout:
                'Hub and node run different versions of Observer: nothing goes through until one of them is updated.',
            address: 'Address',
            nodeId: 'Known to the hub as',
            hubKey: "Hub's key",
            certificate: 'Certificate',
            pinned: 'Pinned at pairing',
            authorities: "Checked against the system's authorities",
            pairedAt: 'Paired',
            auditPending: 'Audit entries to send',
            unpair: 'Forget the hub…',
            unpairTitle: 'Forget the hub?',
            unpairAbout:
                "This Observer's key is erased and the link closes: the hub can no longer reach its servers. Pairing again takes a new string from the hub.",
            unpairConfirm: 'Forget the hub',
            unpaired: 'The hub is forgotten.',
            limits: 'What the hub may do',
            saved: 'Saved.',
            discarded: 'Changes dropped.',
            awayTitle: 'Keep this panel to its host?',
            awayAbout:
                'You reach this panel from another machine. Once this is saved, this browser loses it: the way in is then the hub, or a browser on the host.',
            awayConfirm: 'Save',
        },
        panel: {
            file: (path: string) => `Read from ${path} when Observer starts.`,
            noHosts: 'None: the panel answers to its addresses and localhost only.',
            noProxies: 'None: the panel takes each connection as it comes, over plain HTTP.',
            loadFailed: 'The values of observer.toml could not be read.',
        },
    },
    logs: {
        title: 'Logs',
        gloss: 'What the server writes, live',
        channels: 'Channels',
        allChannels: 'All channels',
        observerGroup: 'Observer',
        resourcesGroup: 'Server resources',
        channelNames: {
            'observer.connections': 'Connections',
            'observer.bans': 'Bans',
            'observer.kicks': 'Kicks',
            'observer.messages': 'Messages',
            'observer.console': 'Console',
            'observer.server': 'Server',
            'observer.staff': 'Staff actions',
            'observer.clothing': 'Clothing',
        } satisfies Record<ObserverChannel, string>,
        channel: 'Channel',
        private: 'Private',
        privateLine: 'Private line',
        levels: {
            info: 'Info',
            success: 'Success',
            warning: 'Warning',
            error: 'Error',
        } satisfies Record<LogLevel, string>,
        level: 'Level',
        levelChoices: {
            any: 'Any level',
            warning: 'Warnings and errors',
            error: 'Errors only',
        } satisfies Record<'any' | LogLevelFilter, string>,
        target: 'Target',
        export: {
            label: 'Export',
            csv: 'CSV, for a spreadsheet',
            jsonl: 'JSON lines, one per line',
            failed: 'The lines could not be exported.',
        },
        saved: {
            title: 'Saved searches',
            save: 'Save this search',
            saveTitle: 'Save this search',
            saveSubmit: 'Save',
            name: 'Name',
            nameMissing: 'Give it a name, 64 characters at most.',
            share: 'Show it to the staff',
            shareAbout:
                'Everyone who reads the log channels sees it among their saved searches, each with the lines they may read.',
            shared: '(shared)',
            sharedBy: (name: string) => `Shared by ${name}`,
            remove: (name: string) => `Delete the saved search ${name}`,
        },
        alerts: {
            title: 'Alerts',
            clear: 'Clear',
            lines: (value: number) => count(value, { one: 'line', other: 'lines' }),
            show: (name: string) => `Show the lines ${name} matched`,
            notification: (name: string, value: number) =>
                value > 1 ? `${name}: ${count(value, { one: 'line', other: 'lines' })}` : name,
        },
        unseen: (value: number) => count(value, { one: 'new line', other: 'new lines' }),
        search: 'Search the lines',
        searchPlaceholder: 'Search the lines',
        clearSearch: 'Clear the search',
        player: 'Player',
        playerTitle: 'Lines about one player',
        playerPlaceholder: 'A name or a licence',
        playerHint: 'Paste a licence, or type the start of a name the Players page knows.',
        playerNone: 'No player matches.',
        playerPick: 'Show their lines',
        clearPlayer: (name: string) => `Show every player again, not only ${name}`,
        period: 'Period',
        periods: { hour: '1 h', day: '24 h', week: '7 days', custom: 'Dates' } satisfies Record<
            LogPeriod,
            string
        >,
        from: 'From',
        to: 'To',
        apply: 'Apply',
        pause: 'Pause',
        resume: 'Resume',
        live: 'Live',
        paused: 'Paused',
        notLive: 'Not live while searching',
        linkDown: 'Not live: the link is down',
        newLines: (value: number) => count(value, { one: 'new line', other: 'new lines' }),
        kept: (value: number) => `${count(value, { one: 'line', other: 'lines' })} kept`,
        shown: (value: number) => `Newest ${count(value, { one: 'line', other: 'lines' })}`,
        allShown: (value: number) => count(value, { one: 'line', other: 'lines' }),
        older: 'Older lines',
        loadFailed: 'The lines could not be read.',
        noMatch: 'No line matches these filters.',
        emptyTitle: 'No line yet',
        emptyBody:
            'Observer writes its own channels as players join and the staff acts. Your resources write theirs through the bridge, from contract 8:',
        openDocs: 'Open the documentation',
        playerMenu: (name: string) => `${name}: show their lines or their profile`,
        openProfile: 'Open their profile',
        serverId: (id: number) => `#${formatNumber('en', id)}`,
        resource: (name: string) => `from ${name}`,
        events: {
            joined: 'joined',
            left: 'left',
            online: 'The server is online',
            crashed: 'The server crashed',
            hung: 'The server stopped answering',
        },
        // The staff's actions that read as a sentence; the others show the audit log's name for them.
        verbs: {
            player_banned: 'banned',
            ban_lifted: 'lifted a ban',
            ban_edited: 'edited a ban',
            player_kicked: 'kicked',
            everyone_kicked: 'kicked everyone',
            announcement_sent: 'sent an announcement',
            direct_message_sent: 'wrote to',
            console_command_sent: 'typed a command',
            server_started: 'started the server',
            server_stopped: 'stopped the server',
            server_restarted: 'restarted the server',
            server_start_extended: 'gave the start more time',
            server_stop_hold_skipped: 'stopped the server without waiting',
        } satisfies Partial<Record<AuditAction, string>> as Partial<Record<AuditAction, string>>,
        /** The actions whose sentence names the player after the verb. */
        namesPlayer: ['player_banned', 'player_kicked', 'direct_message_sent'] as AuditAction[],
        fieldNames: {
            reason: 'Reason',
            message: 'Message',
            command: 'Command',
            description: 'Why',
            target: 'Target',
            resource: 'Resource',
            endsAt: 'Ends',
            players: 'Players',
            refusal: 'Refused',
            automatic: 'By itself',
            resources: 'Resources',
            waitedSeconds: 'Waited, s',
        } as Partial<Record<string, string>>,
    },
    audit: {
        title: 'Audit log',
        gloss: 'Every action, by whom and from where.',
        timeNote: 'Times in your time zone',
        export: 'Export CSV',
        filters: 'Filters',
        actor: 'Username',
        action: 'Action',
        anyAction: 'Any action',
        outcome: 'Outcome',
        anyOutcome: 'Any outcome',
        server: 'Server',
        anyServer: 'Any server',
        from: 'From',
        to: 'Until',
        apply: 'Apply',
        clear: 'Clear',
        caption: 'Audit entries, newest first',
        time: 'Time',
        actorColumn: 'Actor',
        target: 'Target',
        address: 'Address',
        details: 'Details',
        empty: 'No entry matches these filters.',
        loadFailed: 'The audit log could not be loaded.',
        loadMore: 'Load more',
        shown: (value: number) => `${count(value, { one: 'entry', other: 'entries' })} shown`,
        allShown: (value: number) => `All ${count(value, { one: 'entry', other: 'entries' })} shown`,
        logOf: { here: 'This Observer', nodes: 'Nodes' },
        logOfLabel: 'Whose audit log',
        node: 'Node',
        anyNode: 'Any node',
        nodesGloss: 'What happened on each node, as the hub keeps it.',
        nodesTimeNote:
            'A node sends its entries while it is linked, and the ones it missed when it comes back.',
        nodesCaption: "The nodes' audit entries, newest first",
        nodesEmpty: 'No entry of a node matches these filters.',
        nodesLoadFailed: "The nodes' audit log could not be loaded.",
        actions: {
            setup_completed: 'Setup completed',
            setup_link_created: 'Setup link created',
            login_succeeded: 'Signed in',
            login_failed: 'Sign-in failed',
            logout: 'Signed out',
            session_revoked: 'Session ended',
            password_changed: 'Password changed',
            language_changed: 'Language changed',
            user_created: 'User created',
            user_deleted: 'User deleted',
            user_permissions_changed: 'Permissions changed',
            user_password_reset: 'Password reset',
            user_unlocked: 'User unlocked',
            permission_denied: 'Permission denied',
            audit_exported: 'Audit log exported',
            reauthenticated: 'Password confirmed',
            launch_settings_changed: 'Launch settings changed',
            server_started: 'Server started',
            server_stopped: 'Server stopped',
            server_restarted: 'Server restarted',
            server_start_extended: 'Start given more time',
            server_stop_hold_expired: 'Stop not released by its resources',
            server_stop_hold_skipped: 'Wait for resources skipped',
            server_cfg_changed: 'server.cfg saved',
            server_cfg_restored: 'server.cfg version put back',
            server_created: 'New server written',
            tool_fix_staged: 'Tool fix staged for the next start',
            tool_fix_unstaged: 'Staged tool fix dropped',
            console_command_sent: 'Console command',
            console_log_downloaded: 'Console log downloaded',
            server_crash_loop: 'Crash loop: restarts stopped',
            schedule_changed: 'Schedule changed',
            scheduled_restart_skipped: 'Scheduled restart skipped',
            scheduled_restart_restored: 'Scheduled restart restored',
            scheduled_restart_delayed: 'Scheduled restart delayed',
            scheduled_restart_missed: 'Scheduled restart missed',
            one_off_restart_planned: 'Single restart planned',
            one_off_restart_cancelled: 'Single restart cancelled',
            build_install_started: 'Build install started',
            build_install_cancelled: 'Build install cancelled',
            build_install_finished: 'Build install finished',
            build_selected: 'Build selected',
            pending_build_set: 'Build set for the scheduled restart',
            pending_build_cancelled: 'Pending build cancelled',
            pending_build_applied: 'Pending build applied',
            pending_build_dropped: 'Pending build not applied',
            probation_passed: 'Probation passed',
            probation_failed: 'Probation failed',
            build_rolled_back: 'Went back to the last healthy build',
            build_deleted: 'Build deleted',
            artifact_settings_changed: 'Artifact settings changed',
            build_archived: 'Build kept in the archive',
            build_archive_pruned: 'Build let go from the archive for its budget',
            archived_build_removed: 'Build removed from the archive',
            archived_build_pinned: 'Archived build pinned',
            build_archive_settings_changed: 'Build archive settings changed',
            observer_stopped: 'Observer stopped',
            tree_process_started: 'Process started by FXServer',
            hang_snapshot_taken: 'Hung server pictured',
            crash_file_downloaded: 'Crash file downloaded',
            crash_files_deleted: 'Crash files deleted',
            tree_records_full: 'Process records full',
            file_session_opened: 'File session opened',
            file_session_closed: 'File session closed',
            file_login_failed: 'File sign-in failed',
            file_written: 'File written',
            file_deleted: 'File deleted',
            folder_created: 'Folder created',
            folder_removed: 'Folder removed',
            file_renamed: 'File renamed',
            folder_renamed: 'Folder renamed',
            file_refused: 'File operation refused',
            file_records_full: 'File records full',
            file_group_created: 'File group created',
            file_group_changed: 'File group changed',
            file_group_deleted: 'File group deleted',
            file_access_changed: 'File access changed',
            service_access_created: 'Pipeline created',
            service_access_changed: 'Pipeline changed',
            service_access_deleted: 'Pipeline deleted',
            file_key_added: 'SFTP key added',
            file_key_removed: 'SFTP key removed',
            file_session_disconnected: 'File session ended',
            file_settings_changed: 'File settings changed',
            file_host_key_created: 'SFTP host key created',
            player_forgotten: 'Player forgotten',
            players_imported: "txAdmin's players imported",
            bans_imported: "txAdmin's bans imported",
            players_retention_changed: 'Player retention changed',
            player_drops_exported: 'Drop log exported',
            player_banned: 'Player banned',
            ban_lifted: 'Ban lifted',
            ban_edited: 'Ban edited',
            bans_settings_changed: 'Ban settings changed',
            map_image_changed: 'Map image changed',
            map_settings_changed: 'Live map settings changed',
            entities_deleted: 'Entities deleted',
            entities_settings_changed: 'Entities settings changed',
            drop_rates_exported: 'Drop rates exported',
            drops_retention_changed: 'Drop retention changed',
            change_contents_viewed: 'Changed file read',
            change_settings_changed: 'Change tracking settings changed',
            change_contents_purged: 'Kept contents of a file purged',
            change_verify_requested: 'Full verification of the files asked for',
            change_check_requested: 'Check of the disk asked for',
            tool_settings_changed: 'Tool settings changed',
            tool_files_changed: 'Files changed by a tool',
            tool_files_restored: 'Files restored by a tool',
            feature_changed: 'Feature turned on or off',
            sftp_listen_changed: 'SFTP address changed',
            debug_host_known: 'Host marked as known in Debug',
            backup_settings_changed: 'Backup settings changed',
            backup_destination_created: 'Backup destination added',
            backup_destination_changed: 'Backup destination changed',
            backup_destination_deleted: 'Backup destination deleted',
            backup_finished: 'Backup of the game database',
            backup_cancelled: 'Backup cancelled',
            backup_downloaded: 'Backup downloaded',
            backup_deleted: 'Backup deleted',
            backups_expired: 'Old backups deleted by their retention',
            backup_restore_started: 'Backup restore started',
            backup_restore_finished: 'Backup restore ended',
            statistics_link_dismissed: 'Crash wave marked not related to a change',
            statistics_link_restored: 'Crash wave link restored',
            observer_update_started: 'Observer update started',
            observer_update_cancelled: 'Observer update cancelled',
            observer_update_finished: 'Observer update finished',
            resource_started: 'Resource started',
            resource_stopped: 'Resource stopped',
            resource_restarted: 'Resource restarted',
            resources_rescanned: 'Resource folders rescanned',
            player_kicked: 'Player kicked',
            everyone_kicked: 'Everyone kicked',
            kick_settings_changed: 'Kick message changed',
            announcement_sent: 'Announcement sent',
            direct_message_sent: 'Message sent to a player',
            allowlist_request_approved: 'Allowlist request approved',
            allowlist_request_denied: 'Allowlist request denied',
            allowlist_requests_denied: 'Allowlist requests denied',
            allowlist_licence_approved: 'Licence approved on the allowlist',
            allowlist_approval_removed: 'Allowlist approval removed',
            allowlist_settings_changed: 'Allowlist settings changed',
            maintenance_started: 'Maintenance mode turned on',
            maintenance_ended: 'Maintenance mode turned off',
            maintenance_pass_added: 'Player added to the maintenance list',
            maintenance_pass_removed: 'Player removed from the maintenance list',
            maintenance_settings_changed: 'Maintenance settings changed',
            role_created: 'Role created',
            role_changed: 'Role changed',
            role_deleted: 'Role deleted',
            discord_settings_changed: 'Discord settings changed',
            discord_settings_removed: 'Discord sign-in turned off',
            discord_links_changed: 'Discord roles linked',
            discord_login_refused: 'Discord sign-in refused',
            discord_roles_synced: 'Discord roles read again',
            logs_settings_changed: 'Log channel settings changed',
            profiler_recorded: 'Profiler capture started',
            clothing_project_created: 'Clothing project created',
            clothing_project_taken_over: 'Resource taken over as a clothing project',
            clothing_project_edited: 'Clothing project edited',
            clothing_imported: 'Garments imported',
            clothing_edit_undone: 'Clothing edit undone',
            clothing_edit_redone: 'Clothing edit redone',
            clothing_version_restored: 'Clothing version restored',
            clothing_trash_restored: 'Clothing put back from the trash',
            clothing_project_deleted: 'Clothing project deleted',
            clothing_project_restored: 'Clothing project restored',
            clothing_deployed: 'Clothing put in place',
            clothing_deploy_failed: 'Clothing not started by FXServer',
            clothing_roll_back_asked: 'Clothing rollback asked',
            clothing_rolled_back: 'Clothing rolled back',
            clothing_settings_changed: 'Clothing settings changed',
            clothing_pruned: 'Clothing store swept',
            clothing_exported: 'Clothing resource downloaded',
            clothing_built: 'Clothing built',
            clothing_store_checked: 'Clothing store checked',
            clothing_ped_set: 'Clothing ped files sent',
            clothing_ped_clips_set: 'Clothing ped clips sent',
            player_view_started: "Player's view watched",
            player_view_ended: "Player's view closed",
            crash_note_created: 'Crash explanation written',
            crash_note_edited: 'Crash explanation edited',
            crash_note_deleted: 'Crash explanation deleted',
            crash_finding_added: 'Crash finding noted',
            crash_finding_deleted: 'Crash finding deleted',
            crash_knowledge_imported: 'Crash knowledge imported',
            crash_knowledge_exported: 'Crash knowledge exported',
            logs_exported: 'Log lines exported',
            log_search_saved: 'Log search saved',
            log_search_deleted: 'Log search deleted',
            server_added: 'Server added',
            server_renamed: 'Server renamed',
            server_removed: 'Server removed',
            servers_reordered: 'Servers reordered',
            node_added: 'Node added',
            node_pairing_issued: 'Node pairing string shown',
            node_paired: 'Node paired',
            node_removed: 'Node removed',
            node_signature_refused: 'Node refused: wrong key',
            hub_paired: 'Paired with a hub',
            hub_unpaired: 'Hub forgotten',
            hub_signature_refused: 'Hub refused: wrong key',
            node_settings_changed: "Hub's limits changed",
            node_update_requested: 'Node asked to update',
            node_update_refused: "Hub's update not run",
            hub_bans_received: "Hub's bans taken",
            two_factor_enabled: 'Two-factor authentication turned on',
            two_factor_disabled: 'Two-factor authentication turned off',
            two_factor_reset: 'Two-factor authentication reset from the host',
            recovery_codes_regenerated: 'Recovery codes renewed',
            recovery_code_used: 'Recovery code used',
            two_factor_requirement_changed: 'Two-factor requirement changed',
        } satisfies Record<AuditAction, string>,
        outcomes: {
            success: 'Success',
            failure: 'Failure',
            denied: 'Denied',
        } satisfies Record<Outcome, string>,
        actors: {
            user: 'User',
            local: 'Host window',
            cli: 'Command line',
            system: 'Observer',
            anonymous: 'Anonymous',
            service: 'Pipeline',
            hub: 'Hub',
        } satisfies Record<ActorKind, string>,
        updateRefusals: {
            hostCode: "the node's owner keeps host code from the hub",
            updatesOff: 'updates are off on the node',
            blocked: 'updates are blocked on the node',
            notAvailable: "the hub's version is not the latest release",
            failed: 'the install could not start',
        } as Record<string, string>,
        // A failed sign-in whose username names no account: it may have been a password.
        unknownUsername: 'Unknown username',
        noPermission: 'none',
        unset: 'not set',
        off: 'off',
        // A schedule with no zone of its own follows the host's.
        hostZone: "the host's zone",
        minutes: (value: string) => `${value} min`,
        rate: (value: string) => `${value}/s`,
        // Change tracking's sizes, in the units its settings are typed in.
        megabytes: (value: string) => `${value} MB`,
        gigabytes: (value: string) => `${value} GB`,
        gibibytes: (value: string) => `${value} GiB`,
        // How a read of changed contents showed them.
        views: { diff: 'the diff', file: 'the whole file' },
        // What a change of the schedule's settings took away with the occurrence it removed.
        dropped: {
            skip: 'a skip',
            delay: 'a delay',
        },
        buildKinds: {
            install: 'Install',
            import: 'Import',
            fromArchive: 'From the archive',
        } satisfies Record<JobKind, string>,
        // When a feature switched or an update applies.
        applies: {
            now: 'At once',
            nextServerStart: 'At the next start of FXServer',
            observerRestart: 'At the next start of Observer',
            scheduledRestart: 'At the next scheduled restart',
        } satisfies Record<Applies | UpdateWhen, string>,
        applyModes: {
            now: 'Restart now',
            nextStart: 'At the next start',
            scheduledRestart: 'At the next scheduled restart',
        } satisfies Record<ApplyMode, string>,
        // Why a probation failed or a build was kept, and the failure codes of a job.
        buildReasons: {
            crashed: 'crashed',
            hung: 'stopped answering',
            disabled: 'automatic return off',
            noHealthyBuild: 'no healthy build',
            broken: 'broken',
            kvp: 'would cross build 6449',
            notInstalled: 'deleted',
            replaced: 'another build chosen since',
            unreachable: 'Cfx.re unreachable',
            httpStatus: 'HTTP error',
            archiveTooLarge: 'archive too large',
            badLength: 'wrong length',
            truncated: 'cut short',
            archiveChanged: 'archive changed',
            checksumMismatch: 'checksum mismatch',
            diskSpace: 'disk full',
            unsafeEntry: 'unsafe entry',
            damaged: 'damaged archive',
            layout: 'incomplete build',
            signature: 'not signed by Rockstar Games',
            alreadyInstalled: 'installed already',
            cancelled: 'cancelled',
            interrupted: 'Observer stopped',
            io: 'file error',
            notAFolder: 'not a folder',
            link: 'link',
            insideArtifacts: 'inside the artifacts folder',
            tooManyFiles: 'too many files',
            tooLarge: 'too large',
            notAnArchive: 'not an archive',
            alreadyKept: 'kept already',
            keptChanged: 'kept archive changed',
            followLatest: 'following the latest build',
        },
        // A launch setting only the owner may read: the log says it changed, never what it holds.
        changed: 'changed',
        pair: (label: string, value: string) => `${label}: ${value}`,
        argumentsSet: (names: string) => `set ${names}`,
        argumentsRemoved: (names: string) => `removed ${names}`,
        argumentsReordered: 'reordered',
        seconds: (value: string) => `${value} s`,
        // Why a stop went on without the resources that held it.
        holdReasons: {
            limit: 'their limit passed',
            consoleClosed: "Windows was closing Observer's console",
        },
        yes: 'yes',
        no: 'no',
        detail: {
            updateRefusal: 'Not run because',
            block: 'Blocked by',
            latest: 'Latest release',
            changed: 'Changed',
            lifted: 'Lifted',
            clashing: 'Codes taken here',
            bansKept: "Hub's bans kept",
            holdsOn: 'Holds on',
            userId: 'Account id',
            sessionId: 'Session id',
            sessions: 'Sessions ended',
            permissions: 'Permissions',
            added: 'Added',
            removed: 'Removed',
            permission: 'Permission',
            username: 'Username',
            network: 'Network',
            failures: 'Failures',
            firstAt: 'First',
            lastAt: 'Last',
            lockedNetworks: 'Networks locked out',
            repeated: 'Repeated',
            attempted: 'Attempted',
            refusal: 'Reason',
            actor: 'Username',
            action: 'Action',
            outcome: 'Outcome',
            from: 'From',
            to: 'Until',
            ownerOnly: 'Owner only',
            buildPath: 'Build folder',
            build: 'Build',
            fromBuild: 'From build',
            toBuild: 'To build',
            previous: 'Replaced',
            step: 'Step',
            apply: 'Applied',
            why: 'Kept because',
            bytes: 'Size',
            archiveSha256: 'Archive SHA-256',
            allowEndOfLife: 'Past its end of life',
            endOfLifeAllowed: 'Past its end of life',
            kvpConfirmed: 'Below 6449 confirmed',
            adopted: 'Adopted from the launch settings',
            first: 'First build installed',
            cleanup: 'Cleanup',
            rollback: 'Back to the last healthy build',
            keepBuilds: 'Builds kept',
            autoRollback: 'Automatic return',
            branches: 'Test branches',
            followLatest: 'Follow the latest build',
            dataPath: 'Data folder',
            cfgFile: 'Config file',
            edition: 'Edition',
            onesync: 'OneSync',
            autoStart: 'Start with Observer',
            txadminEvents: 'txAdmin events',
            hangDetection: 'Hang detection',
            hangTimeoutSeconds: 'Restart a hung server after',
            stopHoldSeconds: 'Wait for resources at a stop',
            resources: 'Resources',
            waitedSeconds: 'Waited',
            extraArguments: 'Extra arguments',
            setup: 'From the server setup',
            command: 'Command',
            automatic: 'With Observer',
            reason: 'Reason',
            at: 'At',
            occurrence: 'Scheduled for',
            previousAt: 'Before',
            startedAt: 'Started',
            source: 'From',
            plannedBy: 'Planned by',
            lateBySeconds: 'Late by',
            state: 'State',
            scheduled: 'On schedule',
            dropped: 'Dropped',
            enabled: 'On',
            mode: 'Mode',
            times: 'Times',
            intervalMinutes: 'Interval',
            timeZone: 'Time zone',
            warnings: 'Warnings',
            skipAfterStart: 'Skip after a start',
            skipWhenEmpty: 'Skip when no one is online',
            memoryLimitMb: 'Memory limit',
            memoryBytes: 'Memory',
            limitMb: 'Limit',
            licenceKey: 'Licence key written',
            kind: 'Kind',
            by: 'By',
            name: 'Program',
            image: 'Image',
            commandLine: 'Command line',
            pid: 'Pid',
            parent: 'Parent',
            generation: 'Run',
            file: 'File',
            tookMs: 'Took',
            crash: 'Crash',
            names: 'Files',
            unrecorded: 'Command lines not kept',
            // A read of changed contents compares two snapshots: starts, or a start and a check of the disk.
            fromSnapshot: 'From snapshot',
            toSnapshot: 'To snapshot',
            fromPath: 'Path before',
            resource: 'Resource',
            view: 'Read',
            versions: 'Versions cleared',
            extensions: 'Extensions with line diffs',
            excluded: 'Never walked',
            hidden: 'Contents never kept',
            maxText: 'Largest text kept',
            budget: 'Contents kept at most',
            retentionDays: 'Starts kept',
            hashRate: 'Hashing rate',
            verifyDays: 'Full verification every',
            startEvent: 'observer:startChanges',
            before: 'Before',
            after: 'After',
            linkDays: 'Identifiers and names',
            addressDays: 'Address fingerprints',
            dayDays: 'Play time per day',
            profileDays: 'Profiles',
            read: 'Read',
            written: 'Written',
            imported: 'New',
            updated: 'Updated',
            forgotten: 'Skipped as forgotten',
            invalid: 'Invalid',
            known: 'Imported already',
            endsAt: 'Ends',
            refusalMessage: 'Refusal message',
            tokenMatches: 'Hardware tokens to match',
            templates: 'Ban templates',
            // The started resources that depended on the one stopped or restarted.
            dependants: 'Stopped with it',
            startedAgain: 'Started again',
            asked: 'Asked for',
            deleted: 'Deleted',
            outcomes: 'Not deleted',
            entities: 'Entities',
            more: 'In smaller groups',
            everySeconds: 'Every',
            serverId: 'Server ID',
            license: 'Licence',
            message: 'Message',
            players: 'Players connected',
            playerName: 'Player',
            note: 'Note',
            denied: 'Denied',
            until: 'Tried up to',
            passes: 'On the maintenance list',
            since: 'On since',
            player: 'Profile',
            minutes: 'Length',
            identifiers: 'Identifiers',
            tokens: 'Hardware tokens',
            applies: 'Applies',
            seconds: 'Watched for',
            title: 'Title',
            version: 'Version',
            language: 'Language',
            // Where a role's permissions, or an account's own, hold: every server when it names none.
            servers: 'Servers',
            previousServers: 'Servers before',
            roleId: 'Role id',
            roles: 'Roles',
            holders: 'Holders',
            method: 'Signed in with',
            discordId: 'Discord id',
            discordRoles: 'Discord roles',
            clientId: 'Client id',
            guildId: 'Discord server id',
            panelAddress: 'Panel address',
            clientSecretChanged: 'Client secret changed',
            botTokenChanged: 'Bot token changed',
            signedOut: 'Accounts signed out',
            rules: 'Rules',
            reach: 'Reach',
            groups: 'Groups',
            groupsAdded: 'Groups added',
            groupsRemoved: 'Groups removed',
            networks: 'Networks',
            fingerprint: 'Key fingerprint',
            algorithm: 'Key type',
            comment: 'Key comment',
            expiresAt: 'Expires',
            project: 'Project',
            category: 'Category',
            packs: 'Packs',
            garments: 'Garments',
            unresolved: 'Unresolved',
            edits: 'Edits',
            head: 'Version',
            items: 'Items restored',
            prepared: 'Prepared',
            damaged: 'Damaged files',
            missing: 'Missing files',
            repair: 'Repair',
            repaired: 'Repaired files',
            attachEnhanced: 'Garment given an Enhanced model',
            optimiseTextures: 'Textures optimised',
            textures: 'Textures',
            gender: 'Ped',
            parts: 'Parts',
            files: 'Files',
            program: 'Program',
            sha256: 'SHA-256',
            // The name a server or a node was given, where `name` would read as a process's program.
            called: 'Name',
            pinned: 'Pinned',
            budgetGib: 'Archive size limit',
            copy: 'Copy',
            destination: 'Destination',
            database: 'Database',
            stored: 'Stored',
            failed: 'Failed',
            error: 'Error',
            safetyRun: 'Safety backup',
            leftPartial: 'Left partly restored',
            run: 'Run',
            trigger: 'Started by',
            count: 'Count',
            fixes: 'Fixes',
            planChanged: 'Report changed',
            entries: 'Entries',
            finding: 'Finding',
            kept: 'Kept',
            same: 'Unchanged',
            skipped: 'Skipped',
            replaced: 'Replaced',
            filters: 'Filters',
            rows: 'Rows',
            days: 'Days',
            format: 'Format',
            filter: 'Filter',
            id: 'Id',
            shared: 'Shared',
            lock: 'Locked by',
            listen: 'Address',
            width: 'Width',
            height: 'Height',
            host: 'Host',
            hubCapped: 'Kept from the hub',
            node: 'Node',
            hubKey: 'Hub key',
            key: 'Key',
            port: 'Port',
            maxClients: 'Player slots',
            ids: 'Order',
            ticks: 'Ticks',
            fromArchive: 'From the build archive',
            garmentSource: 'Taken from',
            retention: 'Retention',
            keepLast: 'Copies kept',
            keepDays: 'Kept for',
        },
        // How an account signed in.
        methods: { discord: 'Discord' },
        // Who keeps a feature as it is.
        locks: { host: 'the host' },
        // Which server program a build of the archive runs.
        programs: { fxServer: 'FXServer', cfxServer: 'cfx-server' } satisfies Record<ServerProgram, string>,
        // Where a build the archive keeps came from.
        archiveKinds: {
            download: 'downloaded from Cfx.re',
            import: 'imported',
            copy: 'copied from an installed build',
        } satisfies Record<ArchiveJobKind, string>,
        // What an SFTP group's rules let it do, as the Code group needs the owner.
        reaches: { read: 'read only', assets: 'write assets', code: 'write code' },
        rules: (value: number) => count(value, { one: 'rule', other: 'rules' }),
        edits: (value: number) => count(value, { one: 'edit', other: 'edits' }),
        days: (value: number) => count(value, { one: 'day', other: 'days' }),
        // A profile whose retention is unset is never deleted.
        keptForGood: 'kept for good',
        // A permanent ban has no end.
        neverEnds: 'never',
        // A ban made for every server names none.
        everyServer: 'every server',
        noTemplate: 'none',
        template: (reason: string, length: string) => `${reason} (${length})`,
        snapshotKinds: { dump: 'a stack dump', report: 'a thread report' },
        // Why a player view ended, as the audit log keeps it.
        viewEnds: {
            closed: 'closed by the staff',
            left: 'the player left',
            server_stopped: 'FXServer stopped',
            time_up: 'it reached its longest length',
            unsupported: "the player's game cannot send video",
            capture_failed: "the player's game reported an error",
            no_answer: "the player's game did not answer",
            off: 'player views were turned off',
            forbidden: 'the right to watch was taken away',
        },
        snapshotFailures: {
            lowDisk: 'less than 1 GB free',
            timeout: 'it took over 15 s',
            failed: 'the system refused it',
        },
        milliseconds: (value: string) => `${value} ms`,
        sources: {
            schedule: 'the schedule',
            oneOff: 'a single restart',
        },
        // Where the request to stop Observer came from.
        garmentSources: {
            upload: 'files sent from the panel',
            drop: 'the drop folder',
            packages: 'Vestium and DurtyClothTool files',
        },
        stopSources: {
            window: 'the host window',
            console: "Observer's console",
            signal: 'a signal',
            update: 'an update',
        } satisfies Record<StopSource, string>,
        missReasons: {
            late: 'Observer saw the time pass too late',
            serverBusy: 'FXServer was busy',
            launchInvalid: 'Launch settings this host refuses',
        },
        dropReasons: {
            serverRestarted: 'FXServer restarted first',
            serverStopped: 'FXServer stopped first',
            recentStart: 'FXServer started shortly before',
            serverEmpty: 'No one was online',
            memory: "FXServer's memory passed its limit",
        },
        launchFailures: {
            notConfigured: 'No launch settings',
            invalidSettings: 'Settings this host refuses',
            notABuild: 'Not an FXServer build',
            missingData: 'No server data folder',
            cfgUnreadable: 'Unreadable server cfg',
            bridge: 'Bridge not written',
            spawn: 'Refused by the system',
        } satisfies Record<SpawnFailure, string>,
        refusals: {
            reserved: 'Reserved to Observer',
            escalation: 'Permissions they do not hold',
            owner_protected: 'The owner account',
            hierarchy: 'An account holding more than they do',
            self_edit: 'Their own account',
        },
    },
    download: {
        received: (received: string, total: string) => `${received} of ${total}`,
        rate: (rate: string) => `${rate}/s`,
        left: (left: string) => `${left} left`,
    },
    updates: {
        title: 'Updates',
        rail: 'New release',
        railBusy: 'Updating',
        checked: (when: string) => `Checked ${when}`,
        neverChecked: 'Not checked yet',
        checking: 'Checking GitHub…',
        check: 'Check now',
        upToDate: (version: string) => `Observer ${version} is the newest release.`,
        from: (current: string, next: string) => `${current} → ${next}`,
        published: (date: string) => `published ${date}`,
        signed: 'signed',
        unsigned: 'not signed',
        notes: 'Release notes',
        notesCut: 'These notes go on: the release on GitHub has them all.',
        noNotes: 'This release has no notes.',
        onGithub: 'Open the release on GitHub',
        when: 'When FXServer stops',
        whenWords: {
            now: 'Now',
            scheduledRestart: 'At the next restart',
        } satisfies Record<UpdateWhen, string>,
        whenAbout: {
            now: 'FXServer stops with the usual notice to your resources, Observer restarts into the new release, then FXServer starts again.',
            scheduledRestart: (time: string) =>
                `Observer verifies the release now, then restarts into it at the next restart, ${time}. Your resources hear the schedule's warnings as usual, and the restart takes a few seconds longer.`,
            stopped:
                'FXServer is stopped: Observer restarts into the new release, and FXServer stays stopped.',
        },
        noRestart:
            'No restart is planned while FXServer runs: plan a single restart on the Restarts page to give players notice.',
        noAsset: 'This release has no archive for this platform, so Observer cannot install it.',
        unsignedRelease: 'This release carries no signature, so Observer will not install it.',
        install: (version: string) => `Install ${version}`,
        confirm: (version: string) => `Install Observer ${version}?`,
        confirmNow:
            'FXServer stops with the usual notice to your resources, Observer restarts into the new release, then FXServer starts again. The panel reconnects by itself.',
        confirmAtRestart: (time: string) =>
            `Observer downloads and verifies the release now, and restarts into it at the next restart, ${time}.`,
        confirmStopped: 'Observer restarts into the new release. FXServer stays stopped.',
        rollbackNote:
            'Should the new release not start, Observer puts the previous one back, with its database, and starts it again.',
        steps: {
            download: 'Download',
            verify: 'Verify',
            wait: 'Wait for the restart',
            restart: 'Restart',
        } satisfies Record<UpdateStep, string>,
        stepsLabel: (version: string) => `Installing ${version}`,
        progress: 'Download progress',
        verifying: 'Checking the signature, the checksums, and that the new executable runs.',
        waiting: (time: string) => `Verified. Observer restarts into it at the next restart, ${time}.`,
        waitingUnknown: 'Verified. Observer restarts into it at the next restart.',
        restarting: (version: string) =>
            `Observer is restarting into ${version}. The panel reconnects and reloads by itself.`,
        cancel: 'Cancel',
        cancelled: 'The install was cancelled. Nothing changed.',
        failed: (reason: string) => `The install stopped: ${reason} Nothing changed.`,
        retry: 'Try again',
        failures: {
            unreachable: 'GitHub could not be reached.',
            httpStatus: (status: number) => `GitHub answered HTTP ${status}.`,
            badLength: 'the archive was not the size GitHub lists.',
            truncated: 'the download stopped before its end.',
            tooLarge: 'the archive is larger than Observer accepts.',
            unsigned: 'the release carries no signature, so it cannot be told genuine.',
            badSignature: "the release is not signed with Observer's release key.",
            notListed: "the release's signed checksums do not list its archive.",
            checksumMismatch: 'the archive is not the one its signed checksums describe.',
            digestMismatch: 'the archive is not the one GitHub stores.',
            damaged: 'the archive is damaged, or holds something other than Observer.',
            wontRun: 'the new executable did not run, or named another version.',
            signature: 'the new executable is not signed as this one is.',
            diskSpace: (needed: string, available: string) =>
                `${needed} of free space is needed for the download, and ${available} is left.`,
            io: "a file could not be read or written; Observer's log says which.",
            interrupted: 'Observer stopped while it was under way.',
            restartMissed: 'the restart it waited for did not come.',
        },
        checkFailures: {
            unreachable: 'GitHub could not be reached. Observer tries again in 6 hours.',
            httpStatus: (status: number) =>
                `GitHub answered HTTP ${status}. Observer tries again in 6 hours.`,
            noRelease: 'GitHub lists no release of Observer yet.',
            rateLimited: (until: string | null) =>
                until === null
                    ? 'GitHub allows 60 checks an hour from this address, and they are spent.'
                    : `GitHub allows 60 checks an hour from this address, and they are spent until ${until}.`,
            malformed: "GitHub's answer was not one Observer reads.",
        },
        blocked: updateBlocks,
        last: {
            installed: (from: string, to: string, at: string) => `Updated from ${from} to ${to}, ${at}.`,
            rolledBack: (from: string, to: string, at: string) =>
                `${to} did not start, ${at}: Observer ${from} is back, with its database.`,
        },
        rollbackReasons: {
            failed: "It stopped with an error as it started; Observer's log says why.",
            crashed: 'It ended as it started, before it was up.',
            swap: 'Observer could not put the new executable in place.',
        } satisfies Record<RollbackReason, string>,
        off: 'Update checks are off: Observer never contacts GitHub.',
        turnOn: 'Turn them on in Settings',
        reloading: 'Observer restarted: loading the panel of the new release…',
    },
    about: {
        title: 'About',
        gloss: 'This build of Observer, and the software it is made with.',
        build: 'This build',
        version: 'Version',
        commit: 'Commit',
        development: 'Development build',
        commitDate: 'Commit date',
        platform: 'Platform',
        profile: 'Profile',
        profiles: { release: 'Release', debug: 'Debug' },
        systems: { windows: 'Windows', linux: 'Linux' },
        thirdParty: 'Third-party software',
        counts: (crates: number, npm: number) =>
            `${count(crates, { one: 'crate', other: 'crates' })} · ${count(npm, { one: 'npm package', other: 'npm packages' })}`,
        search: 'Search by name or licence',
        ecosystems: { crate: 'Crates', npm: 'npm packages' },
        name: 'Name',
        licence: 'Licence',
        noLicence: 'None declared',
        licenceText: 'Licence text',
        textOf: (name: string, version: string) => `Licence text of ${name} ${version}`,
        repository: 'Repository',
        fromSpdx: 'Text from the SPDX licence list: the package ships none.',
        noMatch: 'No package matches the search.',
        missing: 'This build carries no licence list. cargo xtask web and cargo xtask dist write it.',
        loadFailed: 'The licence list could not be loaded.',
    },
    // The contract itself is not here: the page draws the text this build of Observer ships, as it
    // draws a licence or a release's notes. These are the panel's own words around it.
    docs: {
        title: 'Documentation',
        gloss: "for your server's resources",
        find: 'Find an event or an export',
        toc: 'On this page',
        contract: 'The contract',
        copyLink: (section: string) => `Copy the link to ${section}`,
        linkCopied: 'Link copied',
        event: 'Event',
        exports: 'Exports',
        lua: 'Lua',
        copyNamed: (what: string) => `Copy ${what}`,
        handlerOf: (event: string) => `the handler for ${event}`,
        codeOf: (section: string) => `the code of ${section}`,
        lines: (value: number) => count(value, { one: 'line', other: 'lines' }),
        loading: 'Reading the documentation',
        failed: 'The documentation could not be read.',
        server: {
            title: 'This server',
            startedAt: (when: string) => `FXServer started ${when}`,
            running: 'FXServer is running',
            stopped: 'FXServer is stopped',
            contract: 'Contract',
            version: (version: number) => `Version ${formatNumber('en', version)}`,
            versionAbout: "What this Observer's bridge speaks.",
            bridge: 'Bridge',
            bridgeRunning: 'Running',
            bridgeStarting: 'Starting',
            bridgeName: (name: ReactNode): ReactNode => [
                'As ',
                name,
                ', the name drawn for this start. The next start draws another.',
            ],
            bridgeStopped: 'Not running',
            bridgeStoppedAbout: 'It starts with FXServer, under a name drawn for that start.',
            txadmin: "txAdmin's events",
            on: 'On',
            off: 'Off',
            txadminOn: "Raised right after Observer's own events.",
            txadminOff: "Only Observer's own events are raised.",
            txadminNext: (on: boolean) =>
                on ? 'On from the next start of FXServer.' : 'Off from the next start of FXServer.',
            txadminFromNext: 'From the next start of FXServer.',
            notSet: 'Not set',
            notSetAbout: 'The launch settings are not saved yet.',
            launchSettings: 'Launch settings',
        },
        notes: {
            panel: 'In the panel.',
            server: 'This server.',
            labels: (players: ReactNode): ReactNode => [
                'Online now shows a label in place of the FiveM name, with a tag. The ',
                players,
                ' page finds players by it, and each profile keeps it with the resource that gave it.',
            ],
            startChanges: (changes: ReactNode): ReactNode => [
                changes,
                ' lists every resource this event names, and those it left out.',
            ],
            bans: (bans: ReactNode, message: ReactNode): ReactNode => [
                'The staff bans from a profile or the ',
                bans,
                ' page. The ',
                message,
                ' banned players read is in the settings.',
            ],
            txadminOn: "txAdmin's events are on: the bridge raises them right after Observer's own.",
            txadminOff: "txAdmin's events are off: the bridge raises Observer's events only.",
            txadminStopped: (on: boolean) =>
                on
                    ? "txAdmin's events are on in the launch settings: the bridge raises them from the next start."
                    : "txAdmin's events are off in the launch settings: the next start raises Observer's events only.",
            refusalMessage: 'refusal message',
        },
    },
    permissions,
    clothing: {
        slots: {
            head: 'Head',
            berd: 'Masks',
            hair: 'Hair',
            uppr: 'Arms',
            lowr: 'Legs',
            hand: 'Bags',
            feet: 'Shoes',
            teef: 'Necklaces',
            accs: 'Undershirts',
            task: 'Vests',
            decl: 'Decals',
            jbib: 'Tops',
            p_head: 'Hats',
            p_eyes: 'Glasses',
            p_ears: 'Earrings',
            p_mouth: 'Mouth',
            p_lhand: 'Left hand',
            p_rhand: 'Right hand',
            p_lwrist: 'Watches',
            p_rwrist: 'Bracelets',
            p_hip: 'Hip',
            p_lfoot: 'Left foot',
            p_rfoot: 'Right foot',
            p_unk1: 'Other prop 1',
            p_unk2: 'Other prop 2',
        } satisfies Record<Slot, string>,
        flags: {
            bulky: 'Bulky',
            notInCar: 'Remove in vehicles',
            armoured: 'Armoured',
            lightlyArmoured: 'Lightly armoured',
            defaultHelmet: 'Motorcycle helmet',
            randomHelmet: 'Random helmet',
            flightHelmet: 'Flight gear',
            hideInFirstPerson: 'Hide in first-person view',
            usePhysicsHat: 'Hat physics',
            pilotHelmet: 'Pilot gear',
        } as Record<string, string>,
        severities: {
            error: 'Error',
            warning: 'Warning',
            message: 'Note',
        } satisfies Record<ClothingSeverity, string>,
        issues: {
            'invalid-resource-name': {
                title: 'Resource name refused',
                about: 'A resource name takes lower-case letters, digits and _ only: FiveM breaks on anything else.',
            },
            'duplicate-item-id': {
                title: 'Two garments share an id',
                about: 'The project was edited outside Observer.',
            },
            'missing-skin-type': {
                title: 'No skin tone',
                about: 'A component needs _u (universal) or _r (skin tone): the build cannot name its file.',
            },
            'unexpected-skin-type': { title: 'Skin tone on a prop', about: 'Props take no skin tone.' },
            'missing-asset': { title: 'Model missing', about: 'The garment has no .ydd: import it again.' },
            'unexpected-asset': {
                title: 'Reserved place with a file',
                about: 'A reserved place holds no model.',
            },
            'texture-missing-asset': {
                title: 'Texture missing',
                about: 'A texture has no .ytd: import it again.',
            },
            'texture-unexpected-asset': {
                title: 'Held letter with a file',
                about: 'A held letter holds no texture.',
            },
            'too-many-textures': {
                title: 'Over 26 textures',
                about: 'The game takes 26 textures a garment, a to z.',
            },
            'texture-order-mismatch': {
                title: 'Letters out of order',
                about: 'The file names give other letters than the list does; the build follows the list.',
            },
            'no-textures': { title: 'No texture', about: 'The garment shows nothing in game.' },
            'invalid-pack-name': {
                title: 'Pack name refused',
                about: 'A collection name takes lower-case letters, digits and _ only.',
            },
            'duplicate-pack-id': {
                title: 'Two packs share an id',
                about: 'The project was edited outside Observer.',
            },
            'duplicate-pack-name': {
                title: 'Two packs share a name',
                about: 'Each collection needs its own name.',
            },
            'duplicate-replace-target': {
                title: 'Two packs replace one collection',
                about: 'Only one pack can take the place of a Rockstar collection.',
            },
            'missing-replace-target': {
                title: 'Replacement with no target',
                about: 'Pick the collection it replaces.',
            },
            'unexpected-replace-target': {
                title: 'Addon with a target',
                about: 'An addon pack replaces nothing.',
            },
            'unknown-pack': { title: 'Garment in an unknown pack', about: 'Move it to one of the packs.' },
            'item-without-pack': {
                title: 'Garment set aside',
                about: 'It waits outside every pack: move it to one.',
            },
            'pack-slot-overflow': {
                title: 'Over the slot limit',
                about: 'The game loads only the first places of a slot: the last ones cannot be built.',
            },
            'pack-props-overflow': {
                title: 'Too many props',
                about: 'The pack holds more props than the game reads.',
            },
            'ymt-budget-exceeded': {
                title: 'Too many YMT files',
                about: "The server's game build leaves fewer YMT files than the packs need. Merge packs, or replace Rockstar collections.",
            },
            'duplicate-model': {
                title: 'Same model twice',
                about: 'These garments carry the very same .ydd.',
            },
            'asset-unreadable': {
                title: 'File unreadable',
                about: 'Observer could not read it as a game file.',
            },
            'file-too-large': {
                title: 'File over 16 MB',
                about: 'FiveM does not stream a file this large: the garment shows without it.',
            },
            'model-no-drawables': { title: 'Empty model', about: 'The .ydd holds no drawable.' },
            'model-no-lod': {
                title: 'No lower levels of detail',
                about: 'The model draws at full detail however far it is seen.',
            },
            'model-polys': {
                title: 'Too many triangles',
                about: 'A level of detail is heavier than a garment needs.',
            },
            'model-not-skinned': {
                title: 'Model not skinned',
                about: 'No part binds a bone: the garment will not follow the ped.',
            },
            'model-lod-same-poly': {
                title: 'Levels of detail as heavy as the high one',
                about: 'They lighten nothing at a distance.',
            },
            'model-no-samplers': {
                title: 'No texture bound',
                about: 'No shader of the model samples a texture.',
            },
            'model-missing-sampler': {
                title: 'Texture slot missing',
                about: 'A shader binds no diffuse, normal or specular texture.',
            },
            'model-invalid-shader': {
                title: 'Shader not for peds',
                about: 'Only the ped shaders draw on a ped.',
            },
            'embedded-invalid-name': {
                title: 'Embedded texture without a name',
                about: 'The game cannot bind it.',
            },
            'embedded-illegal-symbols': {
                title: 'Embedded texture name',
                about: 'Letters, digits and underscores only.',
            },
            'embedded-unused': {
                title: 'Embedded texture unused',
                about: 'The model carries a texture no shader binds.',
            },
            'texture-not-pow2': {
                title: 'Size not a power of two',
                about: 'Textures must be 256, 512, 1024 or 2048 pixels wide and high.',
            },
            'texture-dimensions-too-big': {
                title: 'Texture too large',
                about: 'Above the size the game takes.',
            },
            'texture-ultra-hd': {
                title: 'Very large texture',
                about: 'It costs memory for detail nobody sees.',
            },
            'texture-bigger-than-needed': {
                title: 'Larger than needed',
                about: 'A smaller size looks the same in game.',
            },
            'texture-zero-mipmaps': {
                title: 'No mipmaps',
                about: 'Seen from afar, the garment shimmers and takes more memory.',
            },
            'texture-bc2': { title: 'BC2 texture', about: 'BC1, BC3 or BC7 look the same and weigh less.' },
            'texture-uncompressed': { title: 'Uncompressed texture', about: 'It weighs several times more.' },
            'ytd-extra-textures': {
                title: 'Extra textures in a .ytd',
                about: 'The game reads one texture a dictionary here.',
            },
            'asset-memory-high': { title: 'Heavy garment', about: 'It takes much memory in game.' },
            'enhanced-model-missing': {
                title: 'No Enhanced model',
                about: 'The resource streams to FiveM Enhanced, and this garment has only its Legacy model. Attach its Gen9 files.',
            },
            'asset-memory-excessive': {
                title: 'Very heavy garment',
                about: 'It takes far too much memory in game.',
            },
            'texture-dictionaries-over-budget': {
                title: 'Texture budget passed',
                about: 'All clothing resources together stream more texture dictionaries than the settings allow.',
            },
            'stream-over-budget': {
                title: 'Streaming budget passed',
                about: 'All clothing resources together stream more megabytes than the settings allow.',
            },
            'txd-store-pool': {
                title: 'Texture pool not grown',
                about: 'Each .ytd takes a place in the game’s TxdStore pool, which the game, the vehicles and the maps fill too. When clothing streams more than the cfg adds to the pool, players can crash with “TxdStore Pool Full” as they join.',
            },
        } satisfies Record<Issue['code'], { title: string; about: string }>,
        position: (position: number) => String(position).padStart(3, '0'),
        textures: (value: number) => count(value, { one: 'texture', other: 'textures' }),
        reserved: 'Reserved place',
        marks: { new: 'New', changed: 'Changed' } satisfies Record<'new' | 'changed', string>,
        findings: { error: 'Has an error', warning: 'Has a warning' } satisfies Record<
            'error' | 'warning',
            string
        >,
        noPreview: 'No preview yet',
        grid: (slot: string) => `${slot}: garments`,
        places: {
            label: (slot: string) => `${slot}: places`,
            kinds: {
                garment: 'Garment',
                reserved: 'Reserved',
                free: 'Free',
                locked: 'Locked by the game',
            } satisfies Record<'garment' | 'reserved' | 'free' | 'locked', string>,
            place: (position: string, what: string) => `Place ${position}, ${what}`,
            picked: 'selected',
        },
        rows: {
            heading: (name: string, code: string, held: number, cap: number) =>
                `${name} (${code}) — ${formatNumber('en', held)}/${formatNumber('en', cap)}`,
            left: (left: number) => (left <= 0 ? 'Full' : `${formatNumber('en', left)} left`),
            place: (position: string) => `[R${position}]`,
            textures: (value: number) => `${formatNumber('en', value)} tex`,
            reservedBadge: 'reserved',
            findingBadges: { error: 'Error', warning: 'Check' } satisfies Record<'error' | 'warning', string>,
            sort: 'Order of the list',
            sorts: {
                place: 'By place',
                name: 'By name',
                weight: 'Heaviest first',
                polygons: 'Most triangles first',
                textures: 'Most textures first',
            } satisfies Record<GarmentSort, string>,
        },
        menu: {
            copyToOther: (value: number) =>
                value === 1
                    ? 'Copy to the other gender'
                    : `Copy ${formatNumber('en', value)} to the other gender`,
            duplicate: (value: number) =>
                value === 1 ? 'Duplicate' : `Duplicate ${formatNumber('en', value)}`,
            reserve: (value: number) =>
                value === 1
                    ? 'Replace with a reserved place'
                    : `Replace ${formatNumber('en', value)} with reserved places`,
            delete: (value: number) =>
                value === 1 ? 'Delete, to the trash' : `Delete ${formatNumber('en', value)}, to the trash`,
        },
        garments: {
            packs: 'Pack',
            replaces: (target: string) => `Replaces ${target}`,
            gender: 'Gender',
            search: 'Name, number or file',
            only: 'Show',
            filters: {
                all: 'All',
                changed: 'Changed',
                findings: 'Findings',
                reserved: 'Reserved',
                noGen9: 'Without Gen9',
            },
            view: 'View',
            views: { grid: 'Garments', places: 'Places' },
            showAll: (shown: number) => `Show all ${formatNumber('en', shown)}`,
            empty: 'No garment in this pack for this gender yet. Import some, or drop files on the page.',
            noMatch: (query: string) => `Nothing matches “${query}”.`,
            reserveOne: 'Reserve a place',
            reserveUpTo: (position: string) => `Reserve the free places up to ${position}`,
            reserveCount: (places: number) =>
                `Reserve ${places === 1 ? 'it' : `the ${formatNumber('en', places)}`}`,
            clear: 'Clear',
        },
        targets: {
            legacy: 'Legacy',
            enhanced: 'Enhanced',
            both: 'Legacy and Enhanced',
        } satisfies Record<ClothingTarget, string>,
        states: {
            new: 'Not built yet',
            building: (percent: number) => `Building · ${formatNumber('en', percent)} %`,
            ready: 'Ready for the next restart',
            held: (errors: number) => `Held by ${count(errors, { one: 'error', other: 'errors' })}`,
            failed: 'Build failed',
            deployed: 'Deployed',
            inError: (since: string) => `In error since ${since}`,
            rollingBack: 'Going back at the next restart',
        },
        list: {
            title: 'Clothing',
            lead: 'The clothing resources Observer keeps for this server. A change is built in the background and put in place before the next start of FXServer; the folder in the server is only what the build writes.',
            takeOver: 'Take over a resource',
            create: 'New resource',
            loadFailed: 'The clothing resources could not be read.',
            nextRestart: (names: string[]) =>
                `${count(names.length, { one: 'resource changes', other: 'resources change' })} at the next restart: ${list(names)}.`,
            garments: (value: number) => count(value, { one: 'garment', other: 'garments' }),
            textures: (value: number) => count(value, { one: 'texture', other: 'textures' }),
            gen9: (covered: number, garments: number) =>
                `Gen9 ${formatNumber('en', covered)}/${formatNumber('en', garments)}`,
            gen9About:
                'Garments FiveM for GTAV Enhanced can draw: with a Gen9 model of their own or carried beside the Legacy one.',
            frozen: 'frozen',
            open: 'Open',
            addon: 'Addon',
            replaces: (target: string) => `Replaces ${target}`,
            slotOf: (slot: string, gender: string) => `${slot}, ${gender}`,
            emptyPack: 'No garment yet',
            packs: (value: number) => count(value, { one: 'pack', other: 'packs' }),
            errors: (value: number) => count(value, { one: 'error', other: 'errors' }),
            warnings: (value: number) => count(value, { one: 'warning', other: 'warnings' }),
            notes: (value: number) => count(value, { one: 'note', other: 'notes' }),
            noFindings: 'No findings',
            emptyTitle: 'No clothing resource yet',
            emptyLead:
                'Start a new one, or take over a resource the server already runs: Observer reads its models, textures and YMT files, and keeps every garment at its number.',
            emptyReadOnly: 'Nobody has started a clothing resource here yet.',
            startTitle: 'Start a new resource',
            startLead:
                'Give it a name and a folder in the server, then import garments. Its first pack, an addon, is made for you.',
            takeOverTitle: 'Take over a resource',
            takeOverLead:
                'Found in the server folder. Observer copies what it reads and changes nothing there until the next deploy.',
            noCandidates: 'No other resource of the server streams clothing for the freemode peds.',
            candidate: (models: string, textures: string, ymts: string) =>
                `${models} models · ${textures} textures · ${ymts} YMT files`,
            take: 'Take over',
            singlePack: 'Make its addon collections one pack',
            singlePackAbout:
                'Every garment of the collections after the first takes another number: shops, saved outfits and scripts that name one must be made again.',
            newTitle: 'New clothing resource',
            resourceName: 'Resource name',
            resourceHint: 'Lower-case letters, digits and _, as the folder will be named.',
            category: 'Folder under resources/',
            categoryHint: 'Such as [clothes]; empty puts it right under resources/.',
            target: 'Streams to',
        },
        off: {
            title: 'Clothing is off',
            about: 'Nothing runs and nothing is read while it is off: no build, no route, no folder.',
            turnOn: 'Turn on',
            ownerOnly: 'The owner turns it on, here or in Settings, under Features.',
            locked: 'observer.toml turns Clothing off on this host: only a change there turns it on.',
            changes: 'What turning it on changes',
            points: [
                {
                    title: "Resources live in Observer's data folder",
                    text: 'Garments, their source files and every version stay in the data folder, with the rest of what Observer keeps.',
                },
                {
                    title: 'One folder per resource in the server',
                    text: 'Observer writes only the resources it manages, before FXServer starts, and keeps the version each one replaces.',
                },
                {
                    title: 'Files sent from the browser',
                    text: 'Observer reads what you import with size limits and checks an archive before it opens it.',
                },
                {
                    title: 'Three permissions',
                    text: 'View clothing lets an account look; Manage clothing lets it import and edit; Deploy clothing lets it go back to an earlier version.',
                },
            ],
        },
        count: (value: number) => formatNumber('en', value),
        severityPlurals: { error: 'Errors', warning: 'Warnings', message: 'Notes' } satisfies Record<
            ClothingSeverity,
            string
        >,
        causes: (cause: VersionCause) => {
            switch (cause.kind) {
                case 'created':
                    return 'the creation';
                case 'takenOver':
                    return `the take-over of ${cause.resource}`;
                case 'imported':
                    return `the import of ${count(cause.garments, { one: 'garment', other: 'garments' })}`;
                case 'edited': {
                    const what = EDIT_NAMES[cause.edit] ?? cause.edit;
                    return cause.count > 1 ? `${what} (${formatNumber('en', cause.count)} changes)` : what;
                }
                case 'restored':
                    return `the return to version ${formatNumber('en', cause.from)}`;
                case 'takenFromTrash':
                    return `${count(cause.items, { one: 'garment', other: 'garments' })} put back`;
            }
        },
        project: {
            loadFailed: 'This clothing resource could not be read.',
            said: {
                done: (what: string) => `Done: ${what}`,
                undone: (what: string) => `Undone: ${what}`,
                redone: (what: string) => `Redone: ${what}`,
            },
            undo: (what: string | null) => (what === null ? 'Nothing to undo' : `Undo ${what} · Ctrl Z`),
            redo: (what: string | null) => (what === null ? 'Nothing to redo' : `Redo ${what} · Ctrl Y`),
            parts: 'Parts of the resource',
            editor: 'Editor',
            editorAbout: 'Open the editor, laid out as Vestium is',
            export: 'Download',
            exportAbout: 'The resource as its last build wrote it, as a zip',
            import: 'Import garments',
            tabs: {
                garments: 'Garments',
                findings: 'Findings',
                duplicates: 'Duplicates',
                changes: 'Changes',
                history: 'History',
                formats: 'Output formats',
                settings: 'Settings',
            },
        },
        gauges: {
            fullest: 'Fullest slot',
            of: (cap: string) => `of ${cap}`,
            left: (slot: string, gender: string, left: number) =>
                left < 0
                    ? `${slot}, ${gender}: ${formatNumber('en', -left)} past the limit`
                    : `${slot}, ${gender}: ${count(left, { one: 'place', other: 'places' })} left`,
            ymt: 'YMT files',
            perGender: 'per gender',
            unknownBuild: "The server's game build is not one Vestium knows.",
            ymtNote: (build: number | null) =>
                build === null ? 'Per gender' : `Per gender, game build ${build}`,
            dictionaries: 'Texture dictionaries',
            shared: 'Shared with vehicles and maps',
            pool: (base: string, increase: string) => `TxdStore pool: ${base}, plus ${increase} from the cfg`,
            poolUnmeasured: (increase: string) => `The cfg adds ${increase} to the TxdStore pool`,
            largest: 'Largest dictionary',
            gen9: 'Gen9 files',
            gen9Missing: (missing: number) =>
                `${count(missing, { one: 'garment', other: 'garments' })} without: FiveM Enhanced cannot draw them`,
            gen9All: 'Every garment can stream to FiveM Enhanced',
            tooLarge: 'Too large to stream',
            underLimit: 'Under the streaming limit',
        },
        facts: {
            drawables: (value: number) => count(value, { one: 'drawable', other: 'drawables' }),
            triangles: (value: number) => count(value, { one: 'triangle', other: 'triangles' }),
            enhanced: 'Enhanced',
            texture: (index: number) => `Texture ${'abcdefghijklmnopqrstuvwxyz'[index] ?? '?'}`,
            unread: 'Not read yet',
            texturePlain: (width: number, height: number, kind: string, size: string) =>
                `${formatNumber('en', width)} × ${formatNumber('en', height)} · ${kind} · ${size}`,
        },
        findingsView: {
            clean: (models: number) => `Clean ${count(models, { one: 'model', other: 'models' })}`,
            cleanAbout:
                'Remakes each model without the embedded textures no shader binds. It makes a version, which Undo takes back.',
            cleaned: (models: number, textures: number, before: string, after: string, failed: number) =>
                `${count(models, { one: 'model', other: 'models' })} cleaned, ${count(textures, { one: 'embedded texture', other: 'embedded textures' })} taken out: ${before} before, ${after} now.${failed > 0 ? ` ${count(failed, { one: 'model', other: 'models' })} could not be remade.` : ''}`,
            pass: 'Let it pass',
            passLabel: (rule: string) => `Let “${rule}” pass`,
            waive: (garments: number) =>
                garments === 1 ? 'For this garment' : `For these ${formatNumber('en', garments)} garments`,
            turnOff: 'Turn this check off for the resource',
            errorsHold: (errors: number) =>
                `${count(errors, { one: 'error stops', other: 'errors stop' })} the build: until fixed, the next restart keeps the version built before.`,
            show: 'Show',
            all: 'All',
            fixAll: (edits: number) => `Fix the ${formatNumber('en', edits)} that can be`,
            none: 'Nothing found: the checks pass.',
            garment: (slot: string, position: string) => `${slot} ${position}`,
            more: (value: number) => `and ${formatNumber('en', value)} more`,
            fix: (code: string, edits: number) => {
                const what = code === 'duplicate-model' ? 'Keep both' : 'Sort by file name';
                return edits > 1 ? `${what} (${formatNumber('en', edits)})` : what;
            },
            undoHint: 'Each fix is one change: Ctrl Z undoes it, and it is built like any other.',
            txdStore: (dictionaries: number, increase: number) =>
                increase === 0
                    ? `All clothing resources stream ${count(dictionaries, { one: 'texture dictionary', other: 'texture dictionaries' })}, and the cfg does not grow the pool.`
                    : `All clothing resources stream ${count(dictionaries, { one: 'texture dictionary', other: 'texture dictionaries' })}, and the cfg grows the pool by ${formatNumber('en', increase)}.`,
            txdStoreLine: 'Add this line to the cfg, then restart the server:',
            txdStoreCopy: 'Copy the line',
            txdStoreMax: (left: number) =>
                `FiveM takes no larger increase: ${count(left, { one: 'dictionary', other: 'dictionaries' })} still use the game’s own room. Take garments out, or keep their textures in fewer files.`,
        },
        importPage: {
            crumb: 'Import',
            title: 'Import garments',
            lead: 'Observer reads the gender, the slot, the skin tone and the texture letters from the file names, and asks you only about what it cannot read. Nothing changes in the resource until you import.',
            steps: 'Steps of the import',
            stepNames: ['Drop the files', 'Check what Observer read', 'Import'],
            into: 'Into',
            firstWithRoom: 'The first pack with room',
            gender: 'Gender',
            fromNames: 'Read from the names',
            allOf: (gender: string) => `All ${gender}`,
            drop: 'Drop YDD, YTD and YLD files, folders or a .zip',
            dropAbout:
                'A FiveM resource folder works as it is. Vestium’s .vestfile and DurtyClothTool’s .dctpackage files come in whole, dropped on their own.',
            packagesAlone:
                'Drop the .vestfile and .dctpackage files on their own: they come in whole, the other files by their names.',
            packagesTitle: 'Garments added',
            packagesDone: (garments: number) =>
                `${count(garments, { one: 'garment', other: 'garments' })} added from Vestium and DurtyClothTool files`,
            skipped: {
                dummies: (value: number) =>
                    `${count(value, { one: 'reserved place', other: 'reserved places' })} left out: they mean nothing once appended`,
                invalid: (value: number) =>
                    `${count(value, { one: 'garment', other: 'garments' })} whose slot, gender or model could not be read`,
                decorations: (value: number) =>
                    `${count(value, { one: 'tattoo', other: 'tattoos' })} left out: a resource holds no tattoos`,
                facialOverlays: (value: number) =>
                    `${count(value, { one: 'facial overlay', other: 'facial overlays' })} left out`,
                unresolvedFiles: (value: number) =>
                    `${count(value, { one: 'file', other: 'files' })} a garment names but the package does not carry`,
                excessTextures: (value: number) =>
                    `${count(value, { one: 'texture', other: 'textures' })} past the 26 letters, dropped`,
            } satisfies Record<keyof PackageSkipped, (value: number) => string>,
            seeGarments: 'See the garments',
            importMore: 'Import more',
            chooseFiles: 'Choose files',
            chooseFolder: 'Choose a folder',
            limits: 'One .zip at a time. Files already in the resource are found by their content and left out.',
            oneZip: 'Drop one .zip at a time: an import reads a single archive.',
            sending: 'Sending the files',
            reading: 'Reading the folders',
            sent: (sent: string, total: string) => `${sent} of ${total} sent`,
            namesTitle: 'Names Observer reads',
            names: [
                ['mp_m_freemode_01_mp_m_pack^jbib_042_u.ydd', 'Male · Tops · universal skin'],
                ['jbib_diff_042_a_uni.ytd', 'Texture a of that top'],
                ['jbib_042_u_1.ydd', 'Its first-person model'],
                ['jbib_042_u.yld', 'Its cloth physics'],
                ['p_head_007.ydd · p_head_diff_007_b.ytd', 'A hat and its texture b'],
            ] as const,
            tiles: {
                garments: 'Garments',
                garmentsNote: (placed: number, waiting: number) =>
                    `${formatNumber('en', placed)} placed, ${formatNumber('en', waiting)} need you`,
                textures: 'Textures',
                texturesNote: 'Images become texture dictionaries',
                others: 'Other files',
                othersNote: 'Neither models nor textures: left out',
                duplicates: 'Already in the resource',
                duplicatesNote: 'Same content: left out',
            },
            unplaced: (value: number) =>
                `${count(value, { one: 'garment finds', other: 'garments find' })} no room in any pack: add a pack, or free places, then import again.`,
            needYou: 'Need you',
            files: (value: number) => count(value, { one: 'file', other: 'files' }),
            needYouAbout: 'Pick what is missing; select several rows to set them at once.',
            selected: (value: number) =>
                `${formatNumber('en', value)} selected: what you pick on one applies to all`,
            select: (file: string) => `Select ${file}`,
            reasons: {
                'unrecognized-name': 'No slot in the name',
                'missing-gender': 'No gender in the name',
                'orphan-texture': 'Texture without its model',
                'orphan-linked': 'File without its model',
                'conflicting-file': 'A second file for the same model',
                'unsupported-extension': 'Not a file Observer reads',
            } satisfies Record<UnresolvedReason, string>,
            linked: (value: number) => `${count(value, { one: 'file', other: 'files' })} with it`,
            genderPick: 'Gender',
            slot: 'Slot',
            slotPick: 'Slot',
            leaveOut: (file: string) => `Leave out ${file}`,
            placed: 'Placed by Observer',
            into2: (pack: string, overflowed: boolean) =>
                overflowed ? `into ${pack}, as the pack asked for is full` : `into ${pack}`,
            waiting: (value: number) =>
                `${count(value, { one: 'file still needs', other: 'files still need' })} you, or leave them out.`,
            ready: 'Everything is settled.',
            again: 'Drop other files',
            import: (value: number) => `Import ${count(value, { one: 'garment', other: 'garments' })}`,
        },
        changes: {
            title: {
                new: 'Not built yet',
                building: 'Building',
                ready: 'Ready for the next restart',
                heldByErrors: 'Held by errors',
                failed: 'The build failed',
                deployed: 'In place',
                inError: 'In error since the restart',
                rollingBack: 'Going back to the previous version',
            },
            new: 'Nothing was built yet: the first change starts a build.',
            building: (version: number, done: number, total: number) =>
                `Version ${formatNumber('en', version)} is being built: ${formatNumber('en', done)} of ${formatNumber('en', total)} files.`,
            ready: (version: number, at: string) =>
                `Version ${formatNumber('en', version)} was built at ${at}. FXServer gets it at its next start.`,
            held: (errors: number, ready: number | null) =>
                `${count(errors, { one: 'error stops', other: 'errors stop' })} the latest changes. ${ready === null ? 'Nothing is ready for the next start yet.' : `The next start takes version ${formatNumber('en', ready)}, built before them.`}`,
            failed: (version: number, at: string) =>
                `Version ${formatNumber('en', version)} could not be built at ${at}. Nothing changed in the server folder.`,
            deployed: (version: number, at: string) =>
                `Version ${formatNumber('en', version)} has been in place since ${at}.`,
            inError: (version: number, since: string) =>
                `FXServer reported the resource in error after version ${formatNumber('en', version)} was put in place, at ${since}. The previous version comes back at the next start.`,
            rollingBack: (version: number, since: string) =>
                `Someone asked at ${since} for the version before ${formatNumber('en', version)}: it comes back at the next start.`,
            rollback: 'Put the previous version back',
            rollbackAbout:
                'At the next start of FXServer, the resource as it was before this version comes back.',
            discard: 'Discard the changes',
            steps: [
                'Before FXServer starts, Observer swaps the resource in the server folder for the version ready, and keeps the one it replaces.',
                'If FXServer does not start it, or reports it in error, the previous version comes back at the next start. While a version is in place, this page can put the previous one back too.',
            ],
            changedTitle: 'Changed garments',
            neverDeployed: 'Since the start: nothing was deployed yet',
            since: (version: number) => `Since version ${formatNumber('en', version)}, in place`,
            nothingChanged: 'Nothing changed since the version in place.',
            where: (slot: string, position: string, gender: string) => `${slot} ${position} · ${gender}`,
            deploymentsTitle: 'Deployments',
            noDeployments: 'No deployment yet: the first comes at the next start of FXServer.',
            outcomes: {
                placed: 'Put in place',
                started: 'Started',
                failed: 'Failed',
                rolledBack: 'Put back',
                rollBackAsked: 'Put back asked',
                notStarted: 'Not started',
            } satisfies Record<DeployOutcome, string>,
            discardTitle: 'Discard the changes?',
            discardAbout: (garments: number, version: number) =>
                `${count(garments, { one: 'garment goes', other: 'garments go' })} back to how version ${formatNumber('en', version)} has them. This makes a new version: Undo takes it back.`,
            discardConfirm: (version: number) => `Go back to version ${formatNumber('en', version)}`,
        },
        history: {
            versions: 'Versions',
            versionsAbout: 'Every change makes one, kept with its files',
            head: 'Current',
            inPlace: 'In place',
            by: (who: string | null, what: string, items: number) =>
                `${who ?? 'Observer'} · ${what} · ${count(items, { one: 'garment', other: 'garments' })}`,
            restore: 'Restore',
            restoreAbout:
                'Restoring makes a new version from an old one: it waits for the next restart like any change, and Undo takes it back.',
            trash: 'Trash',
            trashAbout: 'The garments deleted, until someone puts them back',
            emptyTrash: 'The trash is empty.',
            deleted: (slot: string, at: string, who: string | null) =>
                `${slot} · deleted ${at}${who === null ? '' : ` by ${who}`}`,
            putBack: 'Put back',
        },
        preview: {
            label: 'The garment in 3D: drag to turn it, use the wheel to zoom',
            loading: 'Loading the model…',
            level: 'Level of detail shown',
            stop: 'Stop turning',
            turn: 'Turn',
            wireframe: 'Wireframe',
            reset: 'Back to the first view',
            onPed: 'On the ped',
            clip: 'Clip the ped plays',
            noClip: 'Standing still',
            playClip: 'Play the clip',
            pauseClip: 'Pause the clip',
            clipTime: 'Time in the clip',
            clipAt: (at: string, of: string) => `${at}/${of}s`,
            noPed: 'No ped sent: send its files in Settings',
            onPedAbout:
                'Draws the garment on the freemode ped, from the files of your game sent in the clothing settings.',
            hint: 'Drag to turn · wheel to zoom',
        },
        formats: {
            which: 'Output format',
            create: 'New format',
            newName: (index: number) => `format_${formatNumber('en', index)}`,
            none: 'No output format: the build writes only the resource itself. Add one for your scripts.',
            reads: 'What a format can read',
            readsAbout:
                'A format reads only this: no file, no network, no other template. dump_json is Vestium’s clothes_dump.json as text.',
            name: 'Name',
            file: 'File in the resource',
            checkedAs: 'Checked as',
            languages: { lua: 'Lua', json: 'JSON', text: 'Text' } satisfies Record<FormatLanguage, string>,
            written: 'Written at each build',
            template: 'Template',
            preview: 'Preview',
            from: (revision: number) => `from version ${formatNumber('en', revision)}`,
            valid: (language: string) => `Valid ${language}`,
            invalid: (language: string, line: number) =>
                line > 0
                    ? `Not valid ${language}, line ${formatNumber('en', line)}`
                    : `Not valid ${language}`,
            problem: (line: number, message: string) =>
                line > 0 ? `Line ${formatNumber('en', line)}: ${message}` : message,
            save: 'Save',
            revert: 'Undo my edits',
            remove: 'Remove the format',
            about: 'Saving makes a version, built like any change: until the format is valid, builds keep its last valid render.',
        },
        undo: 'Undo',
        redo: 'Redo',
        editor: {
            where: 'Where you are',
            back: 'Back to the panel',
            tools: 'Tools',
            import: 'Add',
            findings: 'Findings',
            changes: 'Changes',
            formats: 'Formats',
            keys: 'Help',
            pages: 'Pages',
            list: 'Garments',
            preview: 'Preview',
            pick: 'Pick a garment in the list: its details show here, and it turns on the right.',
            backToList: 'Back to the list',
            selected: (value: number) => `${formatNumber('en', value)} garments selected`,
            mixed: 'Mixed',
            copyToOther: 'Copy to the other gender',
            reserveAll: 'Replace with reserved places',
            deleteAll: (value: number) => `Delete the ${formatNumber('en', value)}`,
            ready: 'Ready',
            last: (what: string) => `Last change: ${what}`,
            count: (value: number, pack: string) =>
                `${count(value, { one: 'garment', other: 'garments' })} in ${pack}`,
            findingCount: (value: number) => `Findings (${formatNumber('en', value)})`,
        },
        shortcuts: {
            title: 'Keyboard shortcuts',
            groups: [
                {
                    title: 'Anywhere in a resource',
                    keys: [
                        [['Ctrl', 'Z'], 'Undo'],
                        [['Ctrl', 'Y'], 'Redo'],
                        [['Ctrl', 'F'], 'Find a garment'],
                        [['?'], 'These shortcuts and the help'],
                    ],
                },
                {
                    title: 'The garments',
                    keys: [
                        [['←', '→', '↑', '↓'], 'Move'],
                        [['Enter'], 'Open the garment'],
                        [['Space'], 'Select'],
                        [['Shift', 'Click'], 'Select a range'],
                        [['Ctrl', 'A'], 'Select the slot'],
                        [['Shift', 'F10'], 'What can be done, as a right click'],
                        [['J'], 'Next garment'],
                        [['K'], 'Previous garment'],
                        [['R'], 'Replace with reserved places'],
                        [['Del'], 'Delete, to the trash'],
                        [['Alt', '↑', '↓'], 'Move a texture'],
                    ],
                },
            ],
        } as {
            title: string;
            groups: { title: string; keys: [string[], string][] }[];
        },
        help: {
            title: 'Help',
            open: 'Help',
            openAbout: 'How a clothing resource works, and its keyboard shortcuts · ?',
            parts: 'Part of the help',
            views: { guide: 'How it works', keys: 'Keyboard shortcuts' },
            go: (where: string) => `Open ${where}`,
            docs: 'Open the documentation',
            topics: [
                {
                    title: 'Packs, slots and numbers',
                    about: 'A resource holds packs. Each pack lays its garments out by gender and slot, each at a number. A slot holds up to its limit, shown beside it: recent FiveM servers read 255, older ones and other platforms stop at 128.',
                    tab: 'garments',
                },
                {
                    title: 'Reserved places',
                    about: 'A reserved place holds a number with no garment, so the garments after it keep theirs, and what points at them still finds them. Once players wear a garment, replace it with a reserved place rather than delete it.',
                    tab: null,
                },
                {
                    title: 'Set aside',
                    about: 'Garments past the limit of their slot, or put back after their pack was full or gone, wait outside every pack. The build leaves them out until you move them into one.',
                    tab: null,
                },
                {
                    title: 'Findings',
                    about: 'What each build checks. An error stops the latest changes from reaching the server; a warning does not. Each finding names its garments, and many fix in one go. A check can be turned off in the resource’s settings, except the errors.',
                    tab: 'findings',
                },
                {
                    title: 'Changes and the next start',
                    about: 'Every change makes a version, and Undo takes it back. Observer builds it, then swaps it into the server folder before FXServer next starts, keeping the one it replaces. If FXServer reports it in error, the previous version comes back at the next start.',
                    tab: 'changes',
                },
                {
                    title: 'History and trash',
                    about: 'Every version is kept with its files: compare two, or restore one as a new version. Deleted garments wait in the trash until someone puts them back, for the days set in Settings › Clothing.',
                    tab: 'history',
                },
                {
                    title: 'FiveM Enhanced',
                    about: 'FiveM for GTAV Enhanced draws a garment only with a Gen9 model, its own or carried beside its Legacy one. The resource counts them, and the Without Gen9 filter shows the others.',
                    tab: 'garments',
                },
                {
                    title: 'What your scripts read',
                    about: 'A built resource carries observer_clothing.lua: its exports GetHiddenIndexes, GetDump and GetCollections tell your other resources what it streams, read from the resource itself. They change at its next start, never while it runs.',
                    tab: 'docs',
                },
                {
                    title: 'The editor',
                    about: 'The whole window, laid out as Vestium is: the garments by slot, the garment picked, and its preview, on the freemode ped once its files are sent. The same project and history as these pages.',
                    tab: null,
                },
            ],
        } as {
            title: string;
            open: string;
            openAbout: string;
            parts: string;
            views: { guide: string; keys: string };
            go: (where: string) => string;
            docs: string;
            /** Where each topic leads: a part of the resource, the contract's clothing section, or nowhere. */
            topics: { title: string; about: string; tab: ClothingTab | 'docs' | null }[];
        },
        settings: {
            detailsTitle: 'Resource',
            description: 'Description',
            save: 'Save',
            freezeTitle: 'Freeze the numbers',
            frozen: 'Frozen',
            freezeAbout:
                'Not frozen: deleting or moving a garment changes the numbers of those after it, and so what shops and saved outfits point at.',
            frozenAbout:
                'Frozen: a garment keeps its number for good. Deleting one leaves a reserved place, and nothing is reordered or moved to another slot or pack.',
            freeze: 'Freeze',
            unfreeze: 'Unfreeze',
            freezeConfirmTitle: (resource: string) => `Freeze ${resource}?`,
            freezeConfirmLead:
                'Once frozen, a garment keeps its number for good, so that shops, the outfits players saved and your scripts keep pointing at the same garment.',
            freezePoints: [
                {
                    title: 'Deleting a garment leaves a reserved place.',
                    text: 'The garments after it keep their numbers.',
                },
                {
                    title: 'New garments take reserved places first,',
                    text: 'then go after the last one, or into another pack once a slot is full.',
                },
                {
                    title: 'Moving and reordering are off.',
                    text: 'You can unfreeze at any time.',
                },
            ],
            buildTitle: 'How the build treats places',
            switches: {
                replaceDeletedWithDummy: {
                    title: 'A deleted garment leaves a reserved place',
                    about: 'The garments after it keep their numbers.',
                },
                replaceDummiesOnAdd: {
                    title: 'New garments take reserved places first',
                    about: 'Before they go after the last garment of their slot.',
                },
                extendedSlots: {
                    title: '255 garments a slot',
                    about: 'Recent FiveM servers read 255; older ones and other platforms stop at 128.',
                },
                skipCreatureMeta: {
                    title: 'No creature metadata',
                    about: 'One YMT file less a gender, but no high heels and no hat hair squash.',
                },
                skipAlternateVariations: {
                    title: 'No pedalternatevariations.meta',
                    about: 'Hair under masks and hoods stays as the game draws it.',
                },
            } satisfies Record<string, { title: string; about: string }>,
            gamebuild: 'Game build of the server',
            gamebuildNone: 'Not set',
            gamebuildOption: (build: number, free: number, approximate: boolean) =>
                `${build} · ${approximate ? 'about ' : ''}${formatNumber('en', free)} YMT files free a gender`,
            gamebuildAbout:
                'The room for addon packs, as Vestium measured it for each build. Not set, the YMT budget is not counted.',
            packsTitle: 'Packs',
            packsAbout:
                'Each pack is a collection of the game. An addon adds its own; a replacement takes the place of a Rockstar collection and costs no YMT file.',
            autoSplit: 'Split past the slot limit',
            locks: (value: string) => `${value} places locked by the game`,
            removePack: (pack: string) => `Remove the pack ${pack}`,
            removeFirst: 'Move or delete its garments first',
            newPack: 'New pack',
            packMode: 'Kind of pack',
            modes: { addon: 'Addon', replace: 'Replaces a Rockstar collection' } satisfies Record<
                PackMode,
                string
            >,
            packName: 'Name',
            packNameHint: 'The collection’s name: lower-case letters, digits and _.',
            packNameReplace: 'A name to tell it apart in the panel.',
            replaceTarget: 'Collection replaced',
            pickCollection: 'Pick a collection',
            replaceAbout:
                'Only one pack can replace a collection. On a recent game build, places Rockstar keeps for consoles are locked.',
            addPack: 'Add the pack',
            deleteTitle: 'Stop managing this resource',
            deleteAbout:
                'Its project leaves Observer, into a trash; the resource in the server folder stays as it is, and nothing builds it any more.',
            delete: 'Stop managing it',
            deleteConfirmTitle: (resource: string) => `Stop managing ${resource}?`,
            deleteConfirm:
                'The panel has no way to bring the project back. The server keeps the resource as it was last deployed.',
            typeName: (resource: string) => `Type ${resource} to confirm`,
        },
        genders: { male: 'Male', female: 'Female' } satisfies Record<ClothingGender, string>,
        panel: {
            eyebrow: (slot: string, code: string, position: string, gender: string) =>
                `${slot} · ${code} · ${position} · ${gender}`,
            rename: 'Name of the garment',
            place: 'Place',
            slot: 'Slot',
            components: 'Components',
            props: 'Props',
            gender: 'Gender',
            frozenPlace:
                'The numbers are frozen: unfreeze them in Settings to change the slot or the gender.',
            sound: 'Sound',
            soundNone: 'Game default',
            soundFamilies: { upper: 'Tops', lower: 'Bottoms', shoe: 'Shoes' } satisfies Record<
                AudioFamily,
                string
            >,
            creator: 'Creator',
            creatorName: 'Name',
            creatorNameHint: 'Who made it',
            creatorUrl: 'Link',
            wear: 'Texture worn by the preview',
            wearLetter: (letter: string) => `Wear texture ${letter}`,
            previous: 'Previous garment · K',
            next: 'Next garment · J',
            close: 'Close · Esc',
            textures: 'Textures',
            textureCount: (value: number) => `${formatNumber('en', value)} of 26`,
            model: 'Model',
            skin: 'Skin tone',
            skins: { u: 'Universal', r: 'Skin tone' },
            firstPerson: 'First person',
            physics: 'Physics',
            none: 'None',
            linkedAdd: 'Add…',
            linkedReplace: 'Replace…',
            linkedRemove: (file: string) => `Take off the ${file.toLowerCase()} file`,
            linkedAbout: {
                firstPerson:
                    'A .ydd laid out for Legacy, the _1 model drawn in first-person view and under a mask.',
                physics: 'A .yld, the cloth physics.',
            },
            heels: 'Heel height',
            hair: 'Hair under it',
            hairSwitches: { keep: 'Keep', partial: 'Partly', full: 'Take off' },
            hairScale: 'Hair squash',
            hairScales: { none: 'None', partly: 'Partly', fully: 'Fully' },
            alpha: 'Drawn with transparency',
            lods: 'Levels of detail',
            lodNames: ['High', 'Medium', 'Low', 'Very low'],
            lodNone: (level: string) => `${level}: none`,
            lodTriangles: (level: string, triangles: number, vertices: number | null) =>
                `${level}: ${count(triangles, { one: 'triangle', other: 'triangles' })}${vertices === null ? '' : `, ${count(vertices, { one: 'vertex', other: 'vertices' })}`}`,
            skinned: 'Follows the ped',
            skinnedYes: 'Yes, it binds bones',
            skinnedNo: 'No bone bound',
            shaders: 'Shaders',
            embedded: 'Embedded textures',
            vestfile: 'Export .vestfile',
            vestfileAbout: 'The garment as one Vestium file: its model, textures and settings.',
            flags: 'Flags',
            flagCount: (on: number) => `${formatNumber('en', on)} on`,
            shops: 'In clothing shops',
            shopsOn: 'Shops offer it.',
            shopsOff: 'Shops skip it: it is listed with the reserved places.',
            tags: 'Tags',
            addTag: 'Add a tag',
            removeTag: (tag: string) => `Remove the tag ${tag}`,
            copyTo: (gender: string) => `Copy to ${gender}`,
            move: 'Move',
            moveTo: (pack: string) => `Move to ${pack}`,
            reserve: 'Reserve',
            reserveAbout: 'Replace with a reserved place: the garments after it keep their numbers.',
            delete: 'Delete, to the trash',
        },
        textureList: {
            letter: (letter: string) => `Texture ${letter}:`,
            dummy: 'Held letter, no file',
            remove: (letter: string) => `Remove texture ${letter}`,
            drop: 'Drop .ytd files or images here to add textures, or',
            duplicate: 'Duplicate',
            browse: 'browse',
            hint: 'Drag to reorder, or Alt with the arrows: the letters follow the list.',
            more: (letter: string) => `More for texture ${letter}`,
            download: 'Download as PNG',
            saveFile: 'Download the .ytd',
            replace: 'Replace with a file…',
            sending: 'Sending the files…',
            copyTo: 'Copy to a garment…',
            moveTo: 'Move to a garment…',
            hold: 'Hold a letter',
            holdAbout: 'An empty texture at the end, kept for a letter to come.',
            sort: 'Order by original letters',
            sortAbout: 'Back to the letters the files came with.',
            sortFrozen: 'The numbers are frozen: unfreeze them in Settings to reorder the letters.',
        },
        growth: {
            title: 'Garments over time',
            span: (from: number, to: number, since: string, versions: number) =>
                `From ${formatNumber('en', from)} to ${formatNumber('en', to)} garments since ${since}, over the ${formatNumber('en', versions)} versions kept.`,
            label: (from: number, to: number) =>
                `Garments of each version kept, from ${formatNumber('en', from)} to ${formatNumber('en', to)}`,
        },
        compare: {
            title: 'Compare two versions',
            about: 'What changed between them, garment by garment.',
            from: 'From',
            to: 'To',
            version: (number: number, at: string, cause: string) =>
                `v${formatNumber('en', number, { useGrouping: false })} · ${at} · ${cause}`,
            same: 'No garment differs between these two versions.',
            summary: (added: number, changed: number, removed: number) =>
                `${formatNumber('en', added)} added, ${formatNumber('en', changed)} changed, ${formatNumber('en', removed)} taken out.`,
            kinds: { added: 'Added', changed: 'Changed', removed: 'Taken out' },
            fields: {
                label: 'Name',
                slot: 'Slot',
                gender: 'Gender',
                place: 'Number',
                pack: 'Pack',
                model: 'Model',
                textures: 'Textures',
                skin: 'Skin tone',
                sound: 'Sound',
                flags: 'Flags',
                shops: 'Shops',
                tags: 'Tags',
                creator: 'Creator',
                gen9: 'Gen9 model',
            } satisfies Record<ComparedField, string>,
            empty: 'none',
            more: (value: number) => `${formatNumber('en', value)} more garments changed.`,
        },
        journal: {
            title: 'History',
            none: 'No version kept changes this garment.',
            by: (by: string | null, at: string) => (by === null ? `Observer · ${at}` : `${by} · ${at}`),
            more: (value: number) => `${formatNumber('en', value)} older versions in the History tab.`,
        },
        everySearch: {
            title: 'Find a garment in every resource',
            placeholder: 'Find a garment in every resource: name, number, file or tag',
            results: 'Garments found',
            none: (query: string) => `No garment of any resource answers “${query}”.`,
            where: (resource: string, slot: string, position: string, gender: string) =>
                `${resource} · ${slot} ${position} · ${gender}`,
            truncated: 'More garments match: type more to narrow them.',
        },
        batch: {
            tags: 'Tags',
            on: (holding: number, of: number) => `${formatNumber('en', holding)}/${formatNumber('en', of)}`,
            addTag: 'Add a tag to each',
            removeTag: (tag: string) => `Take the tag ${tag} off each`,
            shops: 'Shops',
            shopChoices: { offered: 'Offered', hidden: 'Hidden' },
            setCreator: 'Set for each',
        },
        features: {
            title: 'Tools',
            about: 'Turned on or off in this browser only.',
            names: {
                search: {
                    title: 'Find a garment in every resource',
                    about: 'A search above the resources, through every garment of each.',
                },
                journal: {
                    title: 'Each garment’s history',
                    about: 'In a garment’s panel, the versions that changed it: who, when and how.',
                },
                ped: {
                    title: 'Draw garments on the ped',
                    about: 'Each preview starts on the freemode ped, once its files are sent in Settings › Clothing.',
                },
                gen9: {
                    title: 'Show Gen9 coverage for Legacy resources too',
                    about: 'How many garments have their FiveM Enhanced files, before a resource streams to it. Resources that stream to Enhanced always show it.',
                },
                batch: {
                    title: 'Change several garments at once',
                    about: 'Tags, shops, sound, flags and creator for a selection in the editor.',
                },
            } satisfies Record<ClothingFeature, { title: string; about: string }>,
        },
        modelTools: {
            lods: 'LOD distances…',
            lodsTitle: 'Distances of the levels of detail',
            lodsAbout: 'How far, in metres, each level of detail is drawn before the next takes over.',
            embedded: 'Embedded textures',
            replace: (name: string) => `Replace ${name} from an image…`,
            rename: (name: string) => `Rename ${name}…`,
            remove: (name: string) => `Take ${name} out`,
            add: 'Add an embedded texture…',
            addTitle: 'Add an embedded texture',
            renameTitle: (name: string) => `Rename ${name}`,
            name: 'Name',
            nameHint: 'Letters, digits and underscores, as the shaders name it.',
            pickImage: 'Image for the embedded texture',
            apply: 'Apply',
            working: 'Remaking the model…',
            done: (before: string, after: string) =>
                `Model remade: ${before} before, ${after} now. Undo takes it back.`,
            keyedAlike:
                'This model’s embedded textures share a code, and its file does not say which one each shader binds: Observer leaves the model as it is.',
        },
        levels: {
            open: 'Levels of detail…',
            title: (garments: number) =>
                `Levels of detail of ${count(garments, { one: 'garment', other: 'garments' })}`,
            about: 'Made from the high level, as Vestium makes them, so the game draws fewer triangles further away. Nothing changes until you apply: the table shows what each level would come to.',
            mode: 'What to make',
            modes: { missing: 'The missing levels', again: 'One level again' },
            missingAbout:
                'Each level a drawable lacks, or that only copies its high level, at 50, 25 and 10 % of its triangles. A level never draws more than the one above it: where that one is lighter than the cut can go, the level copies it.',
            level: 'Level',
            keep: 'Triangles kept',
            keepValue: (percent: number) => `${formatNumber('en', percent)} %`,
            reading: 'Working out each level…',
            garment: 'Garment',
            drawable: (index: number) => `Drawable ${formatNumber('en', index)}`,
            triangles: 'Triangles',
            from: (high: number, made: number) => `${formatNumber('en', high)} → ${formatNumber('en', made)}`,
            error: 'Moves at most',
            metres: (value: number) => `${formatNumber('en', value * 1000, { maximumFractionDigits: 1 })} mm`,
            copied: (level: string) => `Copies the ${level} level, which is lighter`,
            skipped: 'Not made',
            nothing: 'No level to make: each drawable has its levels already.',
            more: (rows: number) => `And ${count(rows, { one: 'level', other: 'levels' })} more`,
            apply: (levels: number) => `Make ${count(levels, { one: 'level', other: 'levels' })}`,
            done: (levels: number, models: number) =>
                `${count(levels, { one: 'level', other: 'levels' })} made in ${count(models, { one: 'model', other: 'models' })}, as one version: Undo takes it all back.`,
            failed: (models: number) =>
                `${count(models, { one: 'model was', other: 'models were' })} left as they were:`,
            sizes: (before: string, after: string) => `The models: ${before} before, ${after} now.`,
        },
        optimise: {
            title: (garments: number) =>
                `Optimise the textures of ${count(garments, { one: 'garment', other: 'garments' })}`,
            titleTextures: (textures: number) =>
                `Optimise ${count(textures, { one: 'texture', other: 'textures' })}`,
            about: 'Each texture is remade lighter for the game: its sides capped and rounded to a power of two, then compressed with its mipmaps.',
            compression: 'Compression',
            compressions: {
                automatic: 'Automatic',
                keep: 'Keep',
                bc1: 'BC1',
                bc3: 'BC3',
            } satisfies Record<TextureCompression, string>,
            maxSize: 'Longest side',
            noCap: 'As it is',
            side: (size: number) => `${formatNumber('en', size, { useGrouping: false })} px at most`,
            switches: {
                powerOfTwo: {
                    title: 'Round to a power of two',
                    about: 'Sides the game streams best: 256, 512, 1024…',
                },
                mipmaps: { title: 'Make the mipmaps', about: 'Smaller copies the game draws at a distance.' },
                halve: {
                    title: 'Halve both sides',
                    about: 'A quarter of the memory, for textures bigger than they look.',
                },
            },
            run: 'Optimise',
            done: (textures: number, before: string, after: string) =>
                `${count(textures, { one: 'texture', other: 'textures' })} optimised: ${before} before, ${after} now.`,
            failed: (textures: number) =>
                `${count(textures, { one: 'texture', other: 'textures' })} could not be remade:`,
            undo: 'Undo takes it back, as any change.',
            open: 'Optimise…',
            openTexture: 'Optimise this texture…',
        },
        unchanged: {
            unreadable: 'OpenRage does not read the file',
            unwritable: 'OpenRage does not write the model again',
            nothingToDo: 'Nothing to change',
            noTexture: 'No embedded texture of that name',
            noLevel: 'No level of detail could be made',
            keyedAlike: 'Its embedded textures share a code, and which one each shader binds is not known',
            empty: 'The dictionary holds no texture',
            enhanced: 'The dictionary is laid out for Enhanced',
            resize: 'The image could not be resized',
            store: 'Observer could not read or keep the file',
        } satisfies Record<UnchangedCause, string>,
        rules: {
            title: 'Checks left out',
            about: 'A check turned off, or let pass for some garments, no longer shows among the findings. Errors are never left out: the game breaks on them.',
            none: 'Every check runs.',
            off: 'Turned off for the whole resource',
            turnOn: 'Turn back on',
            waived: (garments: string[]) =>
                `Let pass for ${list(garments.slice(0, 6))}${garments.length > 6 ? ` and ${formatNumber('en', garments.length - 6)} more` : ''}`,
            checkAgain: 'Check again',
        },
        packTools: {
            compact: 'Compact the packs…',
            rebalance: 'Rebalance the props…',
            about: 'Each previewed before anything moves, and undone with Ctrl Z.',
            frozen: 'The numbers are frozen: unfreeze them above to compact the packs or move props.',
            compactTitle: 'Compact the packs',
            compactWarning:
                'Garments may take other numbers: whatever keys on a garment’s number, saved outfits, shops or scripts, must be made again after it.',
            options: {
                removeDummies: {
                    title: 'Remove the reserved places between garments',
                    about: 'The garments after each one close up.',
                },
                removeTrailingDummies: {
                    title: 'Remove the reserved places after the last garment',
                    about: 'They only make the YMT longer.',
                },
                placeSetAside: {
                    title: 'Place the garments set aside',
                    about: 'Each goes where room is left.',
                },
                consolidatePacks: {
                    title: 'Deal the garments back into the addon packs',
                    about: 'Each pack is filled before the next.',
                },
                includeReplacePacks: {
                    title: 'Sweep the replacement packs too',
                    about: 'Their reserved places mirror Rockstar’s collection; their garments stay in them.',
                },
            } satisfies Record<keyof CompactionOptions, { title: string; about: string }>,
            preview: 'What it would do',
            nothing: 'Nothing to compact: every pack is as tight as these choices allow.',
            removedDummies: (value: number) =>
                `${count(value, { one: 'reserved place', other: 'reserved places' })} removed`,
            movedGarments: (value: number) =>
                `${count(value, { one: 'garment changes', other: 'garments change' })} pack`,
            placedSetAside: (value: number) =>
                `${count(value, { one: 'garment set aside', other: 'garments set aside' })} placed`,
            stillSetAside: (value: number) =>
                `${count(value, { one: 'garment stays', other: 'garments stay' })} set aside: no room is left`,
            shifted: (value: number) =>
                `${count(value, { one: 'garment takes', other: 'garments take' })} another number or pack`,
            reclaimed: (value: number) =>
                `${count(value, { one: 'YMT entry', other: 'YMT entries' })} the build stops writing`,
            paddedBack: (value: number) =>
                `${count(value, { one: 'place', other: 'places' })} Rockstar keeps, which the build writes back anyway`,
            emptied: (packs: string[]) => `Left empty: ${list(packs)}`,
            skippedLocked: (packs: string[]) =>
                `Kept as they are, for the places Rockstar keeps: ${list(packs)}`,
            consolidationSkipped:
                'The packs are too full to deal again without passing a limit: only the reserved places and the garments set aside are handled.',
            compactConfirm: 'Compact',
            merge: 'Merge the addon packs…',
            mergeTitle: (pack: string) => `Merge the addon packs into ${pack}`,
            mergeWarning:
                'Every garment moved takes another number: shops, saved outfits and scripts that name one must be made again. Undo takes it back.',
            mergeLine: (from: string, into: string, garments: number, reserved: number) =>
                `${from}: ${count(garments, { one: 'garment goes', other: 'garments go' })} after those of ${into}${reserved > 0 ? `, ${count(reserved, { one: 'reserved place', other: 'reserved places' })} dropped` : ''}`,
            mergeConfirm: (garments: number) =>
                `Move ${count(garments, { one: 'garment', other: 'garments' })}`,
            rebalanceTitle: 'Rebalance the props',
            rebalanceAbout:
                'A pack’s YMT holds 255 props of a gender at most. The highest props past that go to the packs with room.',
            noProps: 'No YMT holds more than 255 props: nothing to move.',
            moved: (value: number) =>
                `${count(value, { one: 'prop goes', other: 'props go' })} to a pack with room`,
            left: (pack: string, gender: string, value: number) =>
                `${pack}, ${gender}: ${count(value, { one: 'prop stays', other: 'props stay' })} past 255, no pack has room`,
            rebalanceConfirm: (value: number) => `Move ${count(value, { one: 'prop', other: 'props' })}`,
        },
        enhancedFiles: {
            title: 'Gen9 files (Enhanced)',
            none: 'None yet. FiveM for GTAV Enhanced needs this garment’s Gen9 model: its textures can be converted from the Legacy ones, its model cannot.',
            model: 'Model',
            noModel: 'None: the Legacy model stands in',
            firstPerson: 'First person',
            alternates: 'Alternates',
            textures: 'Textures',
            own: (letter: string) => `Texture ${letter}: its own Gen9 file`,
            converted: (letter: string) => `Texture ${letter}: converted from the Legacy one`,
            attach: 'Add the Gen9 files…',
            replace: 'Replace the Gen9 files…',
            remove: 'Take them off',
        },
        duplicates: {
            about: 'Garments that wear the same model. A copy for the other gender, or the same model under other textures, is often on purpose: keep those, and their finding goes. Otherwise keep the first and delete the others, or reserve their places.',
            none: 'No two garments wear the same model.',
            noneLeft: 'Every model worn more than once is kept on purpose.',
            group: (value: number) =>
                `The same model, ${count(value, { one: 'garment', other: 'garments' })}`,
            keepAll: 'Keep them all',
            keepAllAbout:
                'They are meant to share it: the finding goes, until someone checks the group again.',
            keepFirst: (others: number) =>
                others === 1
                    ? 'Keep the first, delete the other'
                    : `Keep the first, delete the ${formatNumber('en', others)} others`,
            keptTitle: 'Kept on purpose',
            checkAgain: 'Check again',
            first: 'first',
            noPack: 'Set aside',
            where: (pack: string, slot: string, position: string | null, gender: string, textures: number) =>
                [
                    pack,
                    position === null ? slot : `${slot} ${position}`,
                    gender,
                    count(textures, { one: 'texture', other: 'textures' }),
                ].join(' · '),
            reserve: (label: string) => `Replace ${label} with a reserved place`,
            delete: (label: string) => `Delete ${label}, to the trash`,
            showAll: (value: number) => `Show all ${formatNumber('en', value)}`,
            moreGroups: (value: number) =>
                value === 1 ? 'Show one more group' : `Show ${formatNumber('en', value)} more groups`,
        },
        setAside: {
            title: 'Set aside',
            count: (value: number) => count(value, { one: 'garment', other: 'garments' }),
            about: 'These garments wait outside every pack: the build leaves them out until you move them into one.',
            frozen: 'These garments wait outside every pack. The numbers are frozen: unfreeze them in Settings to move them into one.',
            moveAll: 'Move them all',
            moveOne: (label: string) => `Move ${label} to a pack`,
            delete: (label: string) => `Delete ${label}, to the trash`,
            detail: (slot: string, code: string, gender: string, textures: number) =>
                `${slot} (${code}) · ${gender} · ${count(textures, { one: 'texture', other: 'textures' })}`,
            reasons: {
                'slot-overflow':
                    'Past the limit of their slot, or put back after their pack was full or gone',
                'gen9-locked':
                    'On a place Rockstar keeps for the consoles in the collection the pack replaces',
                'duplicate-position': 'On a place another garment already holds',
                'collection-conflict': "From a collection that is already another pack's",
                packGone: 'In a pack that no longer exists',
            } satisfies Record<SetAsideReason | 'packGone', string>,
        },
        outfit: {
            title: 'Worn with',
            add: 'Wear with…',
            clear: 'Take all off',
            remove: (garment: string) => `Take off ${garment}`,
            pickTitle: 'Wear a garment with this one',
            pickAbout:
                'The preview draws it with each garment of this gender you open, one per slot. Nothing in the resource changes.',
        },
        picker: {
            search: 'Name, number or file',
            list: 'Garments to pick from',
            none: 'No garment matches.',
            more: (value: number) => `${formatNumber('en', value)} more: type to narrow the list.`,
            detail: (slot: string, position: string, gender: string, textures: number) =>
                `${slot} · ${position} · ${gender} · ${count(textures, { one: 'texture', other: 'textures' })}`,
            copyTitle: (letter: string) => `Copy texture ${letter} to a garment`,
            copyAbout: 'The copy goes after the last texture of the garment picked.',
            moveTitle: (letter: string) => `Move texture ${letter} to a garment`,
            moveAbout:
                'It goes after the last texture of the garment picked; its letter stays held here, so the letters after it keep their place.',
        },
    },
    permissionAreas: {
        dashboard: 'Dashboard',
        console: 'Console',
        server: 'Server',
        schedule: 'Restarts',
        artifacts: 'FXServer builds',
        users: 'Users',
        audit: 'Audit log',
        settings: 'Settings',
        logs: 'Logs',
        diagnostics: 'Diagnostics',
        files: 'Files',
        players: 'Players',
        drops: 'Player drops',
        changes: 'File changes',
        backups: 'Backups',
        entities: 'Entities',
        clothing: 'Clothing',
    } satisfies Record<PermissionArea, string>,
    danger: {
        sensitive: 'Sensitive',
        critical: 'Critical',
    },
    validation: {
        required: 'Fill this in.',
        passwords_differ: 'The two passwords differ.',
    },
    errors: {
        unauthenticated: 'Your session has ended. Sign in again.',
        invalid_credentials: 'Wrong username or password.',
        temporary_password_expired:
            'This temporary password has expired. Ask whoever manages users for a new one.',
        too_many_attempts: (params) =>
            `Too many attempts. Try again in ${formatDuration('en', numberParam(params, 'retryAfter'))}.`,
        busy: (params) =>
            `Observer is busy checking other passwords. Try again in ${formatDuration('en', numberParam(params, 'retryAfter'))}.`,
        too_many_sockets:
            'Too many tabs of the panel are open in this browser. Close a few, then reload this one.',
        password_change_required: 'Choose a new password before you go on.',
        reauth_required: 'This needs your password again.',
        wrong_password: 'Wrong password.',
        forbidden: (params) => {
            const key = stringParam(params, 'permission');
            return isPermissionKey(key)
                ? `Your account does not hold the permission this needs: ${permissions[key].name}.`
                : 'Your account does not hold the permission this needs.';
        },
        owner_only: 'Only the owner can do this.',
        self_edit: 'Your own account changes from My account, not from here.',
        owner_protected: 'Nobody else can change the owner account.',
        escalation: (params) =>
            `You can only grant permissions you hold yourself, not ${permissionNames(stringParam(params, 'permissions'))}.`,
        limited_observer_permissions: (params) =>
            `Permissions limited to some servers cannot include ${permissionNames(stringParam(params, 'permissions'))}: they are Observer’s own, not a server’s.`,
        hierarchy: 'You can only do this to accounts whose every permission you hold.',
        conflict: 'This account changed since you opened it. Check it again, then retry.',
        not_found: 'This no longer exists. Someone may have deleted it.',
        server_not_found: 'This server no longer exists. Someone may have removed it.',
        invalid_server_id: (params) =>
            `A server's id is ${numberParam(params, 'max')} characters at most: lowercase letters, digits and hyphens, not first or last.`,
        invalid_server_name: (params) =>
            `A server's name is ${numberParam(params, 'max')} characters at most, without spaces around it.`,
        server_id_taken: 'Another server already has this id.',
        server_name_taken: 'Another server already has this name.',
        endpoint_taken: (params) =>
            `The cfg adds the ${stringParam(params, 'protocol') === 'udp' ? 'UDP' : 'TCP'} endpoint ${stringParam(params, 'address')}, which the server ${stringParam(params, 'server')} adds too. Give this server another port in its cfg, then save.`,
        default_server_kept:
            'The first server keeps everything Observer had before there were others: it cannot be removed.',
        name_taken: 'This username is taken.',
        invalid_username: 'Use 3 to 32 letters, digits, dots, dashes or underscores.',
        password_too_short: (params) =>
            `Use at least ${formatNumber('en', numberParam(params, 'min'))} characters.`,
        password_too_long: (params) =>
            `This password is too long: ${formatNumber('en', numberParam(params, 'max'))} bytes at most.`,
        password_unchanged: 'Choose a password different from the current one.',
        unknown_permissions: 'This Observer does not know some of these permissions. Reload the page.',
        invalid_role_name: 'Use 1 to 32 characters, with no space at either end.',
        unknown_roles: 'Some of these roles no longer exist. Reload the page.',
        discord_not_configured: 'Signing in with Discord is not set up.',
        invalid_discord_settings: (params) => {
            switch (stringParam(params, 'field')) {
                case 'clientId':
                    return 'The application ID is a number of up to 20 digits.';
                case 'guildId':
                    return 'The server ID is a number of up to 20 digits.';
                case 'panelAddress':
                    return 'Give the panel’s address as https:// and a name listed in observer.toml, or http:// on this host.';
                case 'clientSecret':
                    return 'Paste the client secret, as Discord shows it.';
                case 'botToken':
                    return 'Paste the bot’s token, as Discord shows it.';
                default:
                    return 'Check the Discord settings.';
            }
        },
        discord_unavailable: (params) => {
            switch (stringParam(params, 'reason')) {
                case 'clientSecret':
                    return 'Discord refused the application’s ID or client secret.';
                case 'botToken':
                    return 'Discord refused the bot’s token.';
                case 'guild':
                    return 'The bot cannot see the Discord server: add it to the server, or check the server ID.';
                case 'rateLimited':
                    return 'Discord asked Observer to slow down. Try again in a moment.';
                case 'unreachable':
                    return 'Discord could not be reached. Try again in a moment.';
                default:
                    return 'Discord did not answer as expected. Try again in a moment.';
            }
        },
        discord_flow_expired: 'This Discord sign-in expired or was started in another browser. Start again.',
        discord_cancelled: 'The sign-in was cancelled on Discord.',
        discord_no_role: 'Your Discord roles do not give access to this panel.',
        discord_wrong_address: (params) =>
            `Discord sign-in works at the panel’s own address: ${stringParam(params, 'address')}.`,
        discord_account: 'This account signs in with Discord and has no password here.',
        two_factor_required: 'Enter the code from your authenticator app.',
        invalid_two_factor_code:
            'That code is not right, or was already used. Enter the code your app shows now, or an unused recovery code.',
        two_factor_setup_required: 'Set up two-factor authentication before you go on.',
        two_factor_already_enabled: 'Two-factor authentication is already on for your account.',
        two_factor_not_enabled: 'Two-factor authentication is not on for your account.',
        two_factor_enforced:
            'The server owner asks every account with a password for two-factor authentication: it stays on.',
        discord_other_account: 'That Discord account is not the one this account belongs to.',
        invalid_discord_links: 'Some of these are not Discord role ids.',
        invalid_launch_settings: 'Some settings need fixing. Each one says why below its field.',
        launch_not_configured:
            'FXServer has no launch settings yet. The owner saves them in the server setup.',
        launch_failed: (params) => {
            const reason = stringParam(params, 'reason');
            return isSpawnFailure(reason)
                ? `FXServer could not start: ${spawnFailures[reason]}`
                : 'FXServer could not start. The console says why.';
        },
        server_running: 'FXServer is already running.',
        server_not_running: 'FXServer is not running.',
        server_stopping: 'FXServer is stopping. Start it again once it has stopped.',
        server_not_starting: 'FXServer is no longer starting.',
        stop_not_held: 'No resource holds the stop any more.',
        cfg_not_editable: 'The cfg is not edited from the panel.',
        cfg_changed: 'The cfg changed on disk since it was read.',
        invalid_licence_key:
            'This is not a key Cfx.re gives. Copy it whole from the portal: it starts with cfxk_.',
        invalid_cfg_text: (params) => {
            const reason = stringParam(params, 'reason');
            if (reason === 'unknownMark') {
                return 'The text holds a mark that stands for no secret of the file. Only the marks the file came with, written <<secret-1>>, are put back.';
            }
            return reason === 'tooLarge'
                ? 'The text is over 512 KiB.'
                : 'The text holds a character no cfg can hold.';
        },
        cfg_version_not_found: 'That version is no longer kept.',
        shutting_down: 'Observer is stopping, and FXServer with it.',
        command_refused: (params) => {
            const reason = stringParam(params, 'reason');
            return isCommandRefusal(reason) ? commandRefusals[reason] : 'FXServer was not sent this command.';
        },
        too_many_commands: (params) =>
            `Too many commands. Send the next one in ${formatDuration('en', numberParam(params, 'retryAfter'))}.`,
        already_set_up: 'Observer is already set up. Sign in instead.',
        invalid_setup_token:
            'This setup link has expired or was already used. Run observer setup-link on the host for a new one.',
        origin_mismatch: 'Observer refused a request from another address. Reload the page.',
        unknown_host:
            'Observer does not answer to this name. Open it by its address, or add the name to http.hosts in observer.toml.',
        json_required: 'Observer refused a malformed request. Reload the page.',
        invalid_request: 'Observer refused a malformed request. Reload the page.',
        internal: 'Observer hit an internal error. Its log has the details.',
        invalid_schedule: 'Some settings need fixing. Each one says why next to its field.',
        nothing_to_skip: 'The schedule has no restart ahead to skip.',
        already_skipped:
            'A restart of the schedule is skipped already: restore it first, one can be skipped at a time.',
        nothing_to_restore: 'No skipped restart is still ahead.',
        nothing_to_delay:
            'Only a restart of the schedule can be delayed, and the next one is a single restart.',
        delay_too_long: (params) => {
            const minutes = numberParam(params, 'maxMinutes');
            return minutes > 0
                ? `It can move ${formatDuration('en', minutes * 60)} later at most: no more than 12 hours past its time, and before the next one.`
                : 'It cannot move any later: no more than 12 hours past its time, and before the next one.';
        },
        no_one_off: 'No single restart is planned.',
        job_running: 'An install or an import is running already. Wait for it to end, or cancel it.',
        no_job: 'No install or import is running.',
        job_committing: 'The build is being installed: it can no longer be cancelled.',
        catalog_unavailable:
            'Cfx.re could not be reached or answered with an error, and Observer has no list of builds from the last day. Try again later.',
        catalog_unreadable:
            'Cfx.re changed the pages Observer reads its builds from, and this version of Observer cannot read them. Import a folder of yours meanwhile.',
        build_not_listed: 'Cfx.re does not list this build, even after a refresh.',
        not_downloadable: (params) =>
            stringParam(params, 'reason') === 'noArchive'
                ? 'Cfx.re has no archive of this build for this system.'
                : stringParam(params, 'reason') === 'packed'
                  ? 'Cfx.re offers this build as a 7z only, which Observer installs from its build archive alone. Keep it there first.'
                  : 'This build cannot be downloaded: only the support policy names it.',
        already_installed: 'This build is installed already.',
        end_of_life:
            'This build is past its end of life: players cannot join a server running it. Allow it to go on anyway.',
        build_not_installed: 'This build is not installed. Reload the page.',
        build_broken: (params) =>
            params.reason === 'archiveChanged'
                ? 'This build came from an archive other than the one first installed for it, so it is not trusted.'
                : 'This build is broken: delete it, then install it again.',
        kvp_rollback: (params) =>
            `Build ${formatNumber('en', numberParam(params, 'highestRun'), { useGrouping: false })} ran here: going below build 6449 may delete the server's KVP data. Type 6449 to confirm.`,
        no_scheduled_restart: 'No scheduled restart is ahead: apply the build at the next start instead.',
        already_selected: 'This build starts next already.',
        no_pending: 'No build waits for the next scheduled restart.',
        build_protected: 'This build is in use: it cannot be deleted.',
        build_in_use: 'A process still runs from this build. Stop it, then delete the build.',
        invalid_artifact_settings: 'Some settings need fixing. Each one says why next to its field.',
        archived_build_not_found: 'The build archive no longer keeps this build. Reload the page.',
        already_kept: 'The build archive keeps this build already.',
        archive_busy: 'The build archive is keeping this build right now. Wait for it to end.',
        archived_build_protected: (params) => {
            const reasons = Array.isArray(params.reasons) ? params.reasons : [];
            if (reasons.includes('pinned')) return 'This build is pinned. Unpin it first.';
            if (reasons.includes('installing'))
                return 'A server is installing this build from the archive right now.';
            return 'Cfx.re no longer offers this build: this copy is the last one. Confirm to remove it for good.';
        },
        invalid_archive_settings: 'Some settings need fixing. Each one says why next to its field.',
        invalid_import_folder: 'This folder cannot hold a build FXServer runs: the field says why.',
        no_build_selected: 'No build is selected yet. Install or import one on the FXServer builds page.',
        crash_not_found: 'This crash is no longer recorded.',
        crash_file_not_found: 'This file is no longer on the host.',
        crash_file_too_large: (params) =>
            `This file is over ${formatBytes('en', numberParam(params, 'maxBytes'))}: it stays on the host, in Observer's data folder.`,
        setup_blocked: (params) => {
            if (typeof params.folder === 'string') {
                return 'The server folder no longer passes its check, so nothing was saved: the check below says why.';
            }
            if (typeof params.cfg === 'string') {
                return 'The cfg can no longer be read, so nothing was saved: the check below says why.';
            }
            return Array.isArray(params.findings)
                ? 'The cfg now keeps FXServer from starting under Observer, so nothing was saved: the check below says what blocks.'
                : 'The server folder or its cfg keeps FXServer from starting under Observer. Check them again, fix what blocks, then save.';
        },
        new_server_refused: (params) => {
            if (typeof params.folder === 'string') {
                return 'Observer does not write a new server in this folder: the field says why.';
            }
            if (typeof params.port === 'string') {
                return 'Players cannot connect on this port: the field says why.';
            }
            return 'A server takes 1 to 2,048 players.';
        },
        invalid_rule: (params) =>
            typeof params.index === 'number'
                ? `Rule ${params.index + 1} needs fixing: check its ${String(params.field ?? 'fields')}.`
                : 'A rule needs fixing.',
        invalid_public_key: (params) => {
            if (params.reason === 'certificate') {
                return 'Certificates are not accepted: paste the public key itself.';
            }
            if (params.reason === 'algorithm') {
                return 'Only Ed25519 and ECDSA (P-256, P-384) keys are accepted. Make one with ssh-keygen -t ed25519.';
            }
            return 'This is not an OpenSSH public key line. Paste the whole line of the .pub file.';
        },
        key_in_use: 'This key is already registered.',
        invalid_access: (params) =>
            params.field === 'name'
                ? 'A pipeline name is 1 to 32 lowercase letters, digits and dashes.'
                : params.field === 'networks'
                  ? 'Each network is an address or a block such as 192.0.2.0/24.'
                  : params.field === 'rate'
                    ? 'A rate is at least 1 byte per second, or none.'
                    : params.field === 'budget'
                      ? 'A daily budget is at least 1 byte, or none.'
                      : 'A pipeline key lasts 1 to 365 days.',
        invalid_file_settings: (params) =>
            params.field === 'maxRate'
                ? 'The shared upload rate is at least 1 byte per second and 10 GB/s at most, or none.'
                : params.field === 'maxPending'
                  ? `Connections not logged in yet: 1 to ${String(params.max)}.`
                  : `Per network: 1 to ${String(params.max)}, no more than in all.`,
        too_many_keys: (params) =>
            typeof params.max === 'number' ? `An access holds ${params.max} keys at most.` : 'Too many keys.',
        player_not_found: 'This player is no longer recorded: they were forgotten, or their profile expired.',
        address_search: 'A search never takes an address. Search by a name, a licence or another identifier.',
        invalid_search:
            'What follows this prefix is not a valid identifier of its kind. Check it, or search by a name.',
        ban_not_found: 'No ban has this ID.',
        ban_not_active: 'This ban already ended or was lifted.',
        invalid_ban: (params) => {
            const field = stringParam(params, 'field');
            return field === 'reason'
                ? 'Give a reason of 200 characters at most: the player reads it.'
                : field === 'minutes'
                  ? 'A ban lasts from one minute to ten years, or for good.'
                  : 'Give at least one valid identifier, 64 at most. Addresses are never banned.';
        },
        invalid_map_image: (params) => {
            const problem = stringParam(params, 'problem');
            return problem === 'missing'
                ? 'Nothing is at this path on the host.'
                : problem === 'tooLarge'
                  ? 'This image is over 64 MB, or over 16,384 px a side.'
                  : problem === 'notLocal'
                    ? 'Give the full path of a file on this host, not a network share or a relative path.'
                    : problem === 'unreadable'
                      ? 'Observer cannot read this file: check its permissions.'
                      : 'This file is not a PNG, JPEG or WebP image.';
        },
        no_map_image: 'No map image is set.',
        invalid_map_settings:
            'Some settings are out of range: the thresholds must be ordered, the cadence 1, 2 or 5 seconds, and the edges must enclose an area.',
        entities_not_listed:
            'The server has not listed its entities yet: wait for the list, then try again. Nothing was deleted.',
        entities_changed:
            'The server restarted since this list was read: its net IDs name other entities now. Nothing was deleted.',
        entities_out_of_date: 'This list is out of date: the server stopped answering. Nothing was deleted.',
        entities_deleting: 'Another deletion is still under way: try again in a few seconds.',
        too_many_entities: (params) =>
            typeof params.max === 'number'
                ? `One deletion takes ${formatNumber('en', params.max)} entities at most.`
                : 'One deletion cannot take that many entities.',
        invalid_entities_settings: 'The server lists its entities every 5, 10, 15, 30 or 60 seconds.',
        invalid_log_query:
            'A channel is lowercase letters, digits, - and _, a player is a licence, and a search 200 characters at most.',
        invalid_logs_settings:
            "Lines are kept from 3 days to 2 years, only the resources' channels can be made private, a channel names roles that exist, and an alert rule has a name and narrows to a channel, words or a level.",
        invalid_log_search:
            'A saved search has a name of 64 characters at most, and the filters of the Logs page.',
        log_searches_full: (params) =>
            typeof params.max === 'number'
                ? `An account keeps ${formatNumber('en', params.max)} searches at most: delete one first.`
                : 'This account keeps as many searches as it may: delete one first.',
        invalid_bans_settings: (params) =>
            typeof params.maxMessage === 'number' &&
            typeof params.maxTokens === 'number' &&
            typeof params.maxTemplates === 'number'
                ? `Write a refusal message of ${formatNumber('en', params.maxMessage)} characters at most, ask for 0 to ${formatNumber('en', params.maxTokens)} tokens, and keep to ${formatNumber('en', params.maxTemplates)} templates, each with a reason and a length a ban can take.`
                : 'These settings are out of range.',
        player_not_connected: 'This player is no longer connected.',
        too_many_views: (params) =>
            typeof params.max === 'number'
                ? `The staff already watch ${count(params.max, { one: 'player', other: 'players' })}, as many as Observer lets at once. Close one of those views first.`
                : 'The staff already watch as many players as Observer lets at once.',
        too_many_viewers: (params) =>
            typeof params.max === 'number'
                ? `${count(params.max, { one: 'member', other: 'members' })} of the staff already watch this player, as many as Observer lets.`
                : 'As many members of the staff as Observer lets already watch this player.',
        views_not_started:
            "FXServer was started before the player views were turned on: they work from its next start. RedM's servers have none.",
        invalid_kick: (params) =>
            typeof params.max === 'number'
                ? `Give a reason of ${formatNumber('en', params.max)} characters at most: the player reads it.`
                : 'Give a reason: the player reads it.',
        invalid_kick_settings: (params) =>
            typeof params.maxMessage === 'number'
                ? `Write a kick message of ${formatNumber('en', params.maxMessage)} characters at most.`
                : 'Write a kick message.',
        invalid_message: (params) =>
            typeof params.max === 'number'
                ? `Write a text of ${formatNumber('en', params.max)} characters at most.`
                : 'Write a text.',
        allowlist_request_not_found: 'No request waits under this ID: someone answered it already.',
        approval_not_found: 'This approval is gone: someone took it back already.',
        already_approved: 'This licence is approved already.',
        invalid_approval: licenceOrNote,
        invalid_allowlist_settings: (params) =>
            typeof params.maxMessage === 'number'
                ? `Write a refusal message of ${formatNumber('en', params.maxMessage)} characters at most.`
                : 'Write a refusal message.',
        pass_not_found: 'This player is off the maintenance list already.',
        pass_exists: 'This licence is on the maintenance list already.',
        invalid_pass: licenceOrNote,
        too_many_passes: (params) =>
            typeof params.max === 'number'
                ? `The maintenance list holds ${formatNumber('en', params.max)} players at most: remove one first.`
                : 'The maintenance list is full: remove a player first.',
        invalid_maintenance_settings: (params) =>
            typeof params.maxMessage === 'number' && typeof params.maxName === 'number'
                ? `Write a maintenance message of ${formatNumber('en', params.maxMessage)} characters at most, and a name for the server list of ${formatNumber('en', params.maxName)} at most.`
                : 'Write a maintenance message, and a shorter name for the server list.',
        invalid_players_settings:
            'Some retentions are out of range. Each one says its range below its field.',
        invalid_players_file: (params) => {
            const problem = stringParam(params, 'problem');
            return isPlayersFileProblem(problem)
                ? playersFileProblems[problem]
                : "This file cannot be imported as txAdmin's players database.";
        },
        invalid_drops_settings: (params) =>
            typeof params.min === 'number' && typeof params.max === 'number'
                ? `Keep sessions between ${params.min} and ${params.max} days.`
                : 'This retention is out of range.',
        changes_unavailable: 'The history of changes cannot be read right now. Try again in a moment.',
        start_not_found: 'This start is no longer in the history.',
        content_hidden: 'The contents of this file are never shown.',
        content_not_kept: 'The contents of this version are no longer kept.',
        diff_too_large: (params) =>
            typeof params.lines === 'number'
                ? `This file changed in ${count(params.lines, { one: 'line', other: 'lines' })}, more than a diff shows.`
                : 'This file changed in more lines than a diff shows.',
        check_running: 'A check of the files is already running. Wait for it to end.',
        check_too_soon: (params) =>
            `The files were checked moments ago. Try again in ${formatDuration('en', numberParam(params, 'retryAfter'))}.`,
        invalid_glob: (params) =>
            typeof params.index === 'number'
                ? `Pattern ${params.index + 1} cannot be used: use * and ? as wildcards, / between folders, and no .. or drive letter.`
                : 'A pattern cannot be used.',
        plan_changed:
            'The duplicates changed since this report, so nothing was applied. Check the new report, then fix again.',
        server_not_stopped: 'Stop FXServer first: the tools change files only while it is stopped.',
        tool_not_available: 'This tool works on GTA V servers only: this server runs RedM.',
        textures_not_measured:
            'Observer does not rewrite the textures of FiveM for GTAV Enhanced yet: their layout is not measured.',
        feature_disabled: (params) => {
            const key = stringParam(params, 'feature');
            const name = isFeature(key) ? features[key] : 'This part of Observer';
            switch (stringParam(params, 'held')) {
                case 'host':
                    return `${name} is turned off in observer.toml on the host.`;
                case 'notConfigured':
                    return `${name} waits for its address, which the owner gives in Settings, under File access.`;
                case 'portRefused':
                    return `${name} does not listen: its port did not open. The owner changes its address in Settings, under File access.`;
                case 'requires':
                    return `${name} needs another part of Observer that does not run.`;
                default:
                    return `${name} does not run on this Observer.`;
            }
        },
        feature_locked: (params) => {
            const key = stringParam(params, 'feature');
            const name = isFeature(key) ? features[key] : 'This part of Observer';
            return `${name} is turned off in observer.toml on the host: only a change there turns it back on.`;
        },
        sftp_listen_pinned:
            'observer.toml names where SFTP listens: it is changed in that file, on the host.',
        invalid_sftp_listen: (params) =>
            stringParam(params, 'reason') === 'port'
                ? 'The port is a number from 1 to 65535.'
                : 'That is not an IP address with a port, such as 0.0.0.0:40126. A name cannot be listened on.',
        backup_running: 'A backup is already under way. Wait for it to end, or cancel it.',
        invalid_backup_settings: 'Some settings need fixing. Each one says why next to its field.',
        invalid_backup_destination: 'This destination needs fixing. Each field says why.',
        backup_not_configured: 'Add a destination first: a backup needs somewhere to go.',
        backup_copy_unavailable: 'This copy is no longer stored there.',
        restore_running: 'A restore of the database is under way. Wait for it to end, or cancel it.',
        restore_needs_stop: 'Stop FXServer first: a restore writes over the database it uses.',
        restore_not_confirmed: 'The name typed is not the name of the database the restore writes over.',
        restore_unavailable: (params) => {
            const key = stringParam(params, 'error');
            const problems: Record<string, string> = backupProblems;
            return `The database cannot be restored now. ${problems[key] ?? ''}`.trim();
        },
        update_not_available: 'This release is no longer the one Observer found. Check for updates again.',
        update_running: 'An update is already under way. Wait for it to end, or cancel it.',
        no_update: 'No update is under way.',
        update_restarting:
            'Observer is already restarting into the new release: it can no longer be cancelled.',
        update_blocked: (params) => {
            const key = stringParam(params, 'reason');
            return isUpdateBlock(key) ? updateBlocks[key] : 'This Observer cannot install a release.';
        },
        resources_not_listed: 'FXServer has not listed its resources yet. It does once its cfg has run.',
        resource_not_found: 'FXServer knows no resource of that name in this run.',
        resource_name_refused:
            'Observer puts a resource in a console command only by letters, digits, _, . and -. Start and stop this one from the console.',
        resource_busy: 'FXServer has not answered the last order on this resource yet.',
        resource_changed:
            'The resource was started or stopped since: it is no longer as this order needs it.',
        edition_in_setup_only:
            'The edition changes only in the server setup, which reads the server folder and its cfg for it.',
        clothing_edit_refused: (params) => {
            const refusal = params.refusal as Record<string, unknown> | undefined;
            const why: Record<string, string> = {
                notFound: 'a garment, texture or pack it names is no longer there',
                frozen: 'the numbers are frozen, and it would move garments',
                noChange: 'it changes nothing',
                tooManyTextures: 'a garment would pass 26 textures',
                slotFull: 'a slot of a pack would hold more than the game reads',
                packNotEmpty: 'the pack still holds garments',
                invalidName: 'the name holds letters a resource cannot',
                packTaken: 'another pack already has this name or replaces this collection',
                formatInvalid: 'the format does not render, or its output is not valid',
            };
            const reason = typeof refusal?.reason === 'string' ? why[refusal.reason] : undefined;
            return reason === undefined
                ? 'This change was refused: the project is left as it was.'
                : `This change was refused, as ${reason}. The project is left as it was.`;
        },
        clothing_revision_moved:
            'Someone changed this project meanwhile. It was read again: check it and try again.',
        clothing_resource_unreadable:
            'This resource could not be taken over: it streams no clothing of the freemode peds Observer can read.',
        clothing_upload_refused: (params) =>
            ({
                notEnhanced:
                    'These files are laid out for Legacy: a garment’s Gen9 files come from FiveM for GTAV Enhanced, converted with a tool such as Alchemist.',
                notTextures: 'These files hold no image or texture dictionary Observer reads.',
                notAPackage:
                    'These files are not Vestium .vestfile or DurtyClothTool .dctpackage files Observer reads.',
                notAPed:
                    'These files are not the freemode ped: its .yft, whose skeleton must read, comes with its body parts.',
                notClips: 'These files hold no .ycd clip dictionary Observer reads.',
                notLinked:
                    'Send one file: a .ydd laid out for Legacy for the first-person model, or a .yld for the physics.',
            })[stringParam(params, 'reason')] ??
            'These files were refused: a file is 64 MB at most, and a zip must hold no path outside it.',
        clothing_nothing_to_roll_back: 'No resource is kept from before the latest deployment.',
        clothing_ped_unavailable:
            'The garments are not drawn on the ped: turn it on in the clothing settings, and send the files of the ped from your game.',
        clothing_not_exportable:
            'Nothing to download: the resource is not built yet, or downloads are turned off.',
        invalid_clothing_settings: (params) =>
            stringParam(params, 'field') === 'dropFolder'
                ? 'The drop folder must be a new or empty folder of the server, outside resources and cache.'
                : 'Keep between 5 and 10,000 versions, and the trash between 1 and 3,650 days.',
        invalid_crash_note: (params) =>
            ({
                title: 'Give it a title of one line, 120 characters at most.',
                text: 'Write a cause or a fix, 4,000 characters at most each.',
                link: 'Links are plain http or https addresses, 8 at most.',
                signature: 'This is not a signature Observer writes.',
                signatureAlone: 'A whole signature matches alone: leave the other parts empty.',
                noPart: 'Say which crashes it explains: a signature, or at least one part.',
                part: 'A code name, module, resource or code holds letters, digits, _, . and - only.',
                offset: 'Offsets are hex, and the range must not end before it starts.',
                author: 'The author’s name is missing or too long.',
                key: 'This entry’s key is not one Observer writes.',
                shape: 'This entry is not shaped as one.',
            })[stringParam(params, 'problem')] ?? 'This explanation was refused.',
        crash_note_not_found: 'This explanation no longer exists.',
        crash_note_changed:
            'Someone changed this explanation meanwhile. It was read again: check it and save again.',
        too_many_crash_notes: 'The base holds as many explanations as it may: 5,000.',
        invalid_knowledge_file: (params) =>
            ({
                tooLarge: 'This file is over 1 MB.',
                unreadable: 'This file is not a crash knowledge file Observer reads.',
                format: 'This file is of another format, or a newer version than this Observer reads.',
                tooManyEntries: 'This file holds more than 1,000 entries.',
            })[stringParam(params, 'problem')] ?? 'This file was refused.',
        node_not_found: 'This node no longer exists. Someone may have removed it.',
        invalid_node_id: (params) =>
            `A node's id is ${numberParam(params, 'max')} characters at most: lowercase letters, digits and hyphens, not first or last.`,
        invalid_node_name: (params) =>
            `A node's name is ${numberParam(params, 'max')} characters at most, without spaces around it.`,
        node_id_taken: 'Another node already has this id.',
        node_name_taken: 'Another node already has this name.',
        node_offline: 'This node is not connected to the hub. Its last known values are shown.',
        node_outdated: (params) =>
            `This node runs Observer ${stringParam(params, 'version')} and the hub ${stringParam(params, 'expected')}: update one of them.`,
        node_timeout: 'The node did not answer in time.',
        node_capped: "The node's owner keeps from the hub what runs code on the node's host.",
        node_relay_too_large: 'This is more than the hub passes on to a node.',
        invalid_pairing: 'This is not a pairing string. Copy it again, whole, from the hub.',
        pairing_refused:
            'The hub refused this pairing string: it expired, was used already, or the node was removed. Ask the hub for another one.',
        hub_unreachable: 'The hub could not be reached. Check its address and that its port is open.',
        hub_identity_mismatch:
            'The hub did not prove it is the one the pairing string names. Nothing was paired.',
        node_already_paired: 'This Observer is paired with a hub already. Forget it first.',
        node_not_paired: 'This Observer is not paired with a hub.',
        node_up_to_date: (params) =>
            `This node runs Observer ${stringParam(params, 'version')}, the hub's version or a newer one: there is nothing to ask it.`,
        ban_from_hub: 'This ban came from the hub: lift or change it there.',
    } satisfies Record<ErrorCode, ErrorMessage>,
    failure: {
        unknown: 'Something went wrong. Try again.',
        network: 'Observer cannot be reached. Check that it is running, then try again.',
        code: 'This page could not be loaded, and stays so until the panel is loaded again. Reload it once Observer answers.',
    },
};

export type Messages = typeof en;
