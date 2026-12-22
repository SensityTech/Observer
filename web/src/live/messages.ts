import type { ActorKind } from '../api/generated/ActorKind';
import type { AdmissionStatus } from '../api/generated/AdmissionStatus';
import type { AlertKind } from '../api/generated/AlertKind';
import type { AlertList } from '../api/generated/AlertList';
import type { AnalysisState } from '../api/generated/AnalysisState';
import type { ArtifactsStatus } from '../api/generated/ArtifactsStatus';
import type { AuditAction } from '../api/generated/AuditAction';
import type { AuditEntry } from '../api/generated/AuditEntry';
import type { BrokenReason } from '../api/generated/BrokenReason';
import type { ChangeCounts } from '../api/generated/ChangeCounts';
import type { ChangesLive } from '../api/generated/ChangesLive';
import type { ConsoleLine } from '../api/generated/ConsoleLine';
import type { Crash } from '../api/generated/Crash';
import type { CrashFileKind } from '../api/generated/CrashFileKind';
import type { CrashFolder } from '../api/generated/CrashFolder';
import type { CrashKind } from '../api/generated/CrashKind';
import type { Destination } from '../api/generated/Destination';
import type { DiagnosticsEvent } from '../api/generated/DiagnosticsEvent';
import type { DiagnosticsSnapshot } from '../api/generated/DiagnosticsSnapshot';
import type { EnvironmentFact } from '../api/generated/EnvironmentFact';
import type { HangCause } from '../api/generated/HangCause';
import type { HealthProblem } from '../api/generated/HealthProblem';
import type { JobKind } from '../api/generated/JobKind';
import type { JobState } from '../api/generated/JobState';
import type { JobStep } from '../api/generated/JobStep';
import type { JobWarning } from '../api/generated/JobWarning';
import type { LaunchReadiness } from '../api/generated/LaunchReadiness';
import type { LineKind } from '../api/generated/LineKind';
import type { Listener } from '../api/generated/Listener';
import type { ListenerRole } from '../api/generated/ListenerRole';
import type { LiveChangeKind } from '../api/generated/LiveChangeKind';
import type { LiveSample } from '../api/generated/LiveSample';
import type { LogAlert } from '../api/generated/LogAlert';
import type { LogAlerts } from '../api/generated/LogAlerts';
import type { LogBatch } from '../api/generated/LogBatch';
import type { LogField } from '../api/generated/LogField';
import type { LogLevel } from '../api/generated/LogLevel';
import type { LogLine } from '../api/generated/LogLine';
import type { LogPlayer } from '../api/generated/LogPlayer';
import type { ClothingLive } from '../api/generated/clothing/ClothingLive';
import type { LogsLive } from '../api/generated/LogsLive';
import type { MapLive } from '../api/generated/MapLive';
import type { NodeList } from '../api/generated/NodeList';
import type { NodeState } from '../api/generated/NodeState';
import type { NoticeKind } from '../api/generated/NoticeKind';
import type { NoticeReason } from '../api/generated/NoticeReason';
import type { Outcome } from '../api/generated/Outcome';
import type { PartialReason } from '../api/generated/PartialReason';
import type { ProcessKind } from '../api/generated/ProcessKind';
import type { Protocol } from '../api/generated/Protocol';
import type { ResourceOrigin } from '../api/generated/ResourceOrigin';
import type { ResourceRow } from '../api/generated/ResourceRow';
import type { ResourceState } from '../api/generated/ResourceState';
import type { ResourcesStage } from '../api/generated/ResourcesStage';
import type { ResourcesView } from '../api/generated/ResourcesView';
import type { RestartSource } from '../api/generated/RestartSource';
import type { ScheduleMode } from '../api/generated/ScheduleMode';
import type { ScheduleStatus } from '../api/generated/ScheduleStatus';
import type { Scope } from '../api/generated/Scope';
import type { Series } from '../api/generated/Series';
import type { ServerMessage } from '../api/generated/ServerMessage';
import type { SnapshotKind } from '../api/generated/SnapshotKind';
import type { SnapshotState } from '../api/generated/SnapshotState';
import type { SnapshotSummary } from '../api/generated/SnapshotSummary';
import type { StartCause } from '../api/generated/StartCause';
import type { ServerState } from '../api/generated/ServerState';
import type { ServerStatus } from '../api/generated/ServerStatus';
import type { Service } from '../api/generated/Service';
import type { SpawnFailure } from '../api/generated/SpawnFailure';
import type { StateCause } from '../api/generated/StateCause';
import type { SyscallGroup } from '../api/generated/SyscallGroup';
import type { ThreadRun } from '../api/generated/ThreadRun';
import type { EntitiesLive } from '../api/generated/EntitiesLive';
import type { EntitiesUnavailable } from '../api/generated/EntitiesUnavailable';
import type { EntityCounts } from '../api/generated/EntityCounts';
import type { Topic } from '../api/generated/Topic';
import type { TreeProcess } from '../api/generated/TreeProcess';
import type { UnsubscribeReason } from '../api/generated/UnsubscribeReason';

// What arrives on the socket is untrusted JSON until it matches the contract field by field. The
// records below list every value of the generated unions: one the Rust side adds fails the type check
// here until it is listed.

const TOPICS = {
    status: true,
    audit: true,
    'server.status': true,
    console: true,
    'metrics.live': true,
    'server.schedule': true,
    'server.artifacts': true,
    'server.alerts': true,
    'server.diagnostics': true,
    'server.changes': true,
    'server.map': true,
    'server.resources': true,

    'server.entities': true,
    'server.admission': true,
    'server.logs': true,
    'server.logs.private': true,
    'server.logs.alerts': true,
    'server.clothing': true,
    'server.recordings': true,
    nodes: true,
} satisfies Record<Topic, true>;

const UNSUBSCRIBE_REASONS = { forbidden: true, disabled: true, nodeOffline: true } satisfies Record<
    UnsubscribeReason,
    true
>;

export const SERIES = {
    players: true,
    slots: true,
    pingAvg: true,
    pingP95: true,
    pingMax: true,
    joins: true,
    leaves: true,
    mainTick: true,
    networkTick: true,
    syncTick: true,
    mainOverBudget: true,
    networkOverBudget: true,
    syncOverBudget: true,
    hitchesMain: true,
    hitchesNetwork: true,
    hitchesSync: true,
    barks: true,
    hitchMax: true,
    resources: true,
    jsHeapUsed: true,
    jsHeapTotal: true,
    fxsCpu: true,
    fxsWorkingSet: true,
    fxsPrivate: true,
    fxsThreads: true,
    fxsHandles: true,
    fxsRead: true,
    fxsWrite: true,
    children: true,
    childrenCpu: true,
    childrenWorkingSet: true,
    childrenPrivate: true,
    hostCpu: true,
    hostMemoryUsed: true,
    hostMemoryTotal: true,
    hostDiskFree: true,
    hostDiskTotal: true,
    hostReceive: true,
    hostSend: true,
    observerCpu: true,
    observerWorkingSet: true,
    observerPrivate: true,
    stateDatabase: true,
    metricsDatabase: true,
    dashboardClients: true,
    sampleTime: true,
    fxsKernel: true,
    fxsFaults: true,
    fxsHardFaults: true,
    fxsWorkingSetPeak: true,
    mainThreadCpu: true,
    networkThreadCpu: true,
    syncThreadCpu: true,
    jsThreadsCpu: true,
    monoThreadsCpu: true,
    otherThreadsCpu: true,
    treeCpu: true,
    treeStarted: true,
    treePrivatePeak: true,
    hostClock: true,
    hostClockMax: true,
    hostClockLimit: true,
    hostDiskLatency: true,
    hostDiskTransfers: true,
    hostSteal: true,
    hostPressureCpu: true,
    hostPressureMemory: true,
    hostPressureIo: true,
    degraded: true,
    mainThreadStalled: true,
    heartbeatLate: true,
    watchdogBark: true,
    httpLate: true,
} satisfies Record<Series, true>;

const ACTOR_KINDS = {
    user: true,
    local: true,
    cli: true,
    system: true,
    anonymous: true,
    service: true,
    hub: true,
} satisfies Record<ActorKind, true>;

const AUDIT_ACTIONS = {
    setup_completed: true,
    setup_link_created: true,
    login_succeeded: true,
    login_failed: true,
    logout: true,
    session_revoked: true,
    password_changed: true,
    language_changed: true,
    user_created: true,
    user_deleted: true,
    user_permissions_changed: true,
    user_password_reset: true,
    user_unlocked: true,
    permission_denied: true,
    audit_exported: true,
    reauthenticated: true,
    launch_settings_changed: true,
    server_started: true,
    server_stopped: true,
    server_restarted: true,
    server_start_extended: true,
    server_stop_hold_expired: true,
    server_stop_hold_skipped: true,
    server_cfg_changed: true,
    server_cfg_restored: true,
    server_created: true,
    tool_fix_staged: true,
    tool_fix_unstaged: true,
    console_command_sent: true,
    console_log_downloaded: true,
    server_crash_loop: true,
    schedule_changed: true,
    scheduled_restart_skipped: true,
    scheduled_restart_restored: true,
    scheduled_restart_delayed: true,
    scheduled_restart_missed: true,
    one_off_restart_planned: true,
    one_off_restart_cancelled: true,
    build_install_started: true,
    build_install_cancelled: true,
    build_install_finished: true,
    build_selected: true,
    pending_build_set: true,
    pending_build_cancelled: true,
    pending_build_applied: true,
    pending_build_dropped: true,
    probation_passed: true,
    probation_failed: true,
    build_rolled_back: true,
    build_deleted: true,
    artifact_settings_changed: true,
    build_archived: true,
    build_archive_pruned: true,
    archived_build_removed: true,
    archived_build_pinned: true,
    build_archive_settings_changed: true,
    observer_stopped: true,
    tree_process_started: true,
    hang_snapshot_taken: true,
    crash_file_downloaded: true,
    crash_files_deleted: true,
    tree_records_full: true,
    file_session_opened: true,
    file_session_closed: true,
    file_login_failed: true,
    file_written: true,
    file_deleted: true,
    folder_created: true,
    folder_removed: true,
    file_renamed: true,
    folder_renamed: true,
    file_refused: true,
    file_records_full: true,
    file_group_created: true,
    file_group_changed: true,
    file_group_deleted: true,
    file_access_changed: true,
    service_access_created: true,
    service_access_changed: true,
    service_access_deleted: true,
    file_key_added: true,
    file_key_removed: true,
    file_session_disconnected: true,
    file_settings_changed: true,
    file_host_key_created: true,
    player_forgotten: true,
    players_imported: true,
    bans_imported: true,
    players_retention_changed: true,
    player_banned: true,
    ban_lifted: true,
    ban_edited: true,
    bans_settings_changed: true,
    map_image_changed: true,
    map_settings_changed: true,
    entities_deleted: true,
    entities_settings_changed: true,
    player_drops_exported: true,
    drop_rates_exported: true,
    drops_retention_changed: true,
    change_contents_viewed: true,
    change_settings_changed: true,
    change_contents_purged: true,
    change_verify_requested: true,
    change_check_requested: true,
    tool_settings_changed: true,
    tool_files_changed: true,
    tool_files_restored: true,
    feature_changed: true,
    sftp_listen_changed: true,
    debug_host_known: true,
    backup_settings_changed: true,
    backup_destination_created: true,
    backup_destination_changed: true,
    backup_destination_deleted: true,
    backup_finished: true,
    backup_cancelled: true,
    backup_downloaded: true,
    backup_deleted: true,
    backups_expired: true,
    statistics_link_dismissed: true,
    statistics_link_restored: true,
    observer_update_started: true,
    observer_update_cancelled: true,
    observer_update_finished: true,
    observer_update_settings_changed: true,
    observer_update_declined: true,
    resource_started: true,
    resource_stopped: true,
    resource_restarted: true,
    resources_rescanned: true,
    player_kicked: true,
    everyone_kicked: true,
    kick_settings_changed: true,
    announcement_sent: true,
    direct_message_sent: true,
    allowlist_request_approved: true,
    allowlist_request_denied: true,
    allowlist_requests_denied: true,
    allowlist_licence_approved: true,
    allowlist_approval_removed: true,
    allowlist_settings_changed: true,
    maintenance_started: true,
    maintenance_ended: true,
    maintenance_pass_added: true,
    maintenance_pass_removed: true,
    maintenance_settings_changed: true,
    role_created: true,
    role_changed: true,
    role_deleted: true,
    discord_settings_changed: true,
    discord_settings_removed: true,
    discord_links_changed: true,
    livekit_settings_changed: true,
    livekit_settings_removed: true,
    discord_login_refused: true,
    discord_roles_synced: true,
    logs_settings_changed: true,
    profiler_recorded: true,
    clothing_project_created: true,
    clothing_project_taken_over: true,
    clothing_project_edited: true,
    clothing_imported: true,
    clothing_edit_undone: true,
    clothing_edit_redone: true,
    clothing_version_restored: true,
    clothing_trash_restored: true,
    clothing_project_deleted: true,
    clothing_project_restored: true,
    clothing_deployed: true,
    clothing_deploy_failed: true,
    clothing_roll_back_asked: true,
    clothing_rolled_back: true,
    clothing_settings_changed: true,
    clothing_pruned: true,
    clothing_exported: true,
    clothing_built: true,
    clothing_store_checked: true,
    clothing_ped_set: true,
    clothing_ped_clips_set: true,
    player_view_started: true,
    player_view_ended: true,
    backup_restore_started: true,
    backup_restore_finished: true,
    crash_note_created: true,
    crash_note_edited: true,
    crash_note_deleted: true,
    crash_finding_added: true,
    crash_finding_deleted: true,
    crash_knowledge_imported: true,
    crash_knowledge_exported: true,
    logs_exported: true,
    log_search_saved: true,
    log_search_deleted: true,
    server_added: true,
    server_renamed: true,
    server_removed: true,
    servers_reordered: true,
    node_added: true,
    node_pairing_issued: true,
    node_paired: true,
    node_removed: true,
    node_signature_refused: true,
    hub_paired: true,
    hub_unpaired: true,
    hub_signature_refused: true,
    node_settings_changed: true,
    node_update_requested: true,
    node_update_refused: true,
    hub_bans_received: true,
    two_factor_enabled: true,
    two_factor_disabled: true,
    two_factor_reset: true,
    recovery_codes_regenerated: true,
    recovery_code_used: true,
    two_factor_requirement_changed: true,
    reauth_window_changed: true,
    recording_made: true,
    recording_viewed: true,
    recording_kept: true,
    recording_deleted: true,
    recording_mark_set: true,
    recording_mark_removed: true,
    recordings_settings_changed: true,
} satisfies Record<AuditAction, true>;

const OUTCOMES = { success: true, failure: true, denied: true } satisfies Record<Outcome, true>;

const SERVER_STATES = {
    stopped: true,
    starting: true,
    online: true,
    degraded: true,
    hung: true,
    stopping: true,
    crashed: true,
    crashLoop: true,
} satisfies Record<ServerState, true>;

const PROBLEMS = {
    httpLate: true,
    heartbeatLate: true,
    mainThreadStalled: true,
    probeUnauthorized: true,
    watchdogBark: true,
} satisfies Record<HealthProblem, true>;

const HANG_CAUSES = { noHeartbeat: true, noHttp: true } satisfies Record<HangCause, true>;

const SPAWN_FAILURES = {
    notConfigured: true,
    invalidSettings: true,
    notABuild: true,
    missingData: true,
    cfgUnreadable: true,
    bridge: true,
    spawn: true,
} satisfies Record<SpawnFailure, true>;

const READINESS = {
    ready: true,
    notConfigured: true,
    invalid: true,
    noBuild: true,
} satisfies Record<LaunchReadiness, true>;

const LINE_KINDS = { stdout: true, stderr: true, command: true, observer: true } satisfies Record<
    LineKind,
    true
>;

const SCHEDULE_MODES = { fixedTimes: true, interval: true } satisfies Record<ScheduleMode, true>;

const RESTART_SOURCES = { schedule: true, oneOff: true } satisfies Record<RestartSource, true>;

const BROKEN_REASONS = {
    noManifest: true,
    badManifest: true,
    link: true,
    layout: true,
    archiveChanged: true,
    unmeasured: true,
} satisfies Record<BrokenReason, true>;

const NOTICE_KINDS = { rolledBack: true, probationFailed: true, pendingDropped: true } satisfies Record<
    NoticeKind,
    true
>;

const NOTICE_REASONS = {
    crashed: true,
    hung: true,
    disabled: true,
    noHealthyBuild: true,
    broken: true,
    kvp: true,
    notInstalled: true,
    replaced: true,
} satisfies Record<NoticeReason, true>;

const JOB_KINDS = { install: true, import: true, fromArchive: true } satisfies Record<JobKind, true>;

const JOB_STEPS = {
    preCheck: true,
    download: true,
    verify: true,
    extract: true,
    copy: true,
    validate: true,
    commit: true,
} satisfies Record<JobStep, true>;

const JOB_STATES = { running: true, installed: true, failed: true, cancelled: true } satisfies Record<
    JobState,
    true
>;

const JOB_WARNINGS = { longPath: true, freeSpaceUnknown: true } satisfies Record<JobWarning, true>;

type Shape = 'text' | 'count' | 'problems' | 'hang' | 'spawnFailure';

/** What each kind of cause carries besides its kind. */
const CAUSE_FIELDS = {
    requested: { by: 'text' },
    restart: { by: 'text' },
    recovery: {},
    scheduled: { by: 'text' },
    ready: {},
    recovered: {},
    unhealthy: { problems: 'problems' },
    hang: { cause: 'hang' },
    exited: { description: 'text' },
    fatalError: { message: 'text' },
    bindError: { address: 'text' },
    licenceRejected: { message: 'text' },
    consoleQuit: { by: 'text' },
    shutdown: {},
    crashLoop: { failures: 'count' },
    spawnFailed: { reason: 'spawnFailure' },
} satisfies Record<StateCause['kind'], Record<string, Shape>>;

type Json = Record<string, unknown>;

const isRecord = (value: unknown): value is Json =>
    typeof value === 'object' && value !== null && !Array.isArray(value);

const isId = (value: unknown): value is number => Number.isSafeInteger(value);

const isText = (value: unknown): value is string => typeof value === 'string';

const isTimestamp = (value: unknown): value is string => isText(value) && !Number.isNaN(Date.parse(value));

const isFiniteNumber = (value: unknown): value is number =>
    typeof value === 'number' && Number.isFinite(value);

const orNull =
    <T>(check: (value: unknown) => value is T) =>
    (value: unknown): value is T | null =>
        value === null || check(value);

const oneOf =
    <T extends string>(values: Record<T, true>) =>
    (value: unknown): value is T =>
        isText(value) && Object.hasOwn(values, value);

const isTopic = oneOf<Topic>(TOPICS);

const NODE_STATES = {
    pairing: true,
    expired: true,
    online: true,
    offline: true,
    outdated: true,
} satisfies Record<NodeState, true>;

const isUnsubscribeReason = oneOf<UnsubscribeReason>(UNSUBSCRIBE_REASONS);

const isCount = (value: unknown): value is number => isId(value) && value >= 0;

const isProblems = (value: unknown): value is HealthProblem[] =>
    Array.isArray(value) && value.every(oneOf<HealthProblem>(PROBLEMS));

const isCauseKind = (value: unknown): value is StateCause['kind'] =>
    isText(value) && Object.hasOwn(CAUSE_FIELDS, value);

const isCause = (value: unknown): value is StateCause => {
    if (!isRecord(value) || !isCauseKind(value.kind)) {
        return false;
    }
    const fields: Record<string, Shape> = CAUSE_FIELDS[value.kind];
    return Object.entries(fields).every(([name, shape]) => {
        const field = value[name];
        switch (shape) {
            case 'text':
                return isText(field);
            case 'count':
                return isCount(field);
            case 'problems':
                return isProblems(field);
            case 'hang':
                return oneOf<HangCause>(HANG_CAUSES)(field);
            case 'spawnFailure':
                return oneOf<SpawnFailure>(SPAWN_FAILURES)(field);
        }
    });
};

const isPlayers = (value: unknown) => isRecord(value) && isCount(value.online) && orNull(isCount)(value.max);

const isStartProgress = (value: unknown) =>
    isRecord(value) &&
    isCount(value.started) &&
    isCount(value.failed) &&
    orNull(isCount)(value.found) &&
    orNull(isCount)(value.planned) &&
    (value.last === null ||
        (isRecord(value.last) &&
            isText(value.last.name) &&
            isTimestamp(value.last.at) &&
            isCount(value.last.warnings))) &&
    (value.at === null ||
        (isRecord(value.at) &&
            isText(value.at.file) &&
            isCount(value.at.line) &&
            isText(value.at.target) &&
            isTimestamp(value.at.since) &&
            isCount(value.at.done) &&
            isCount(value.at.of) &&
            orNull(isText)(value.at.resource))) &&
    Array.isArray(value.slowest) &&
    value.slowest.every((slow) => isRecord(slow) && isText(slow.name) && isCount(slow.ms)) &&
    orNull(isTimestamp)(value.stuckAt) &&
    isCount(value.extensionMinutes);

const isTexts = (value: unknown): value is string[] => Array.isArray(value) && value.every(isText);

const isStopProgress = (value: unknown) =>
    isRecord(value) &&
    isTimestamp(value.since) &&
    isTimestamp(value.limitAt) &&
    isTexts(value.holding) &&
    Array.isArray(value.released) &&
    value.released.every(
        (released) => isRecord(released) && isText(released.resource) && isCount(released.afterMs),
    );

export const isServerStatus = (value: unknown): value is ServerStatus =>
    isRecord(value) &&
    oneOf<ServerState>(SERVER_STATES)(value.state) &&
    orNull(isCause)(value.cause) &&
    isTimestamp(value.since) &&
    orNull(isTimestamp)(value.startedAt) &&
    isCount(value.generation) &&
    isProblems(value.problems) &&
    orNull(isCount)(value.build) &&
    (value.players === null || isPlayers(value.players)) &&
    orNull(isTimestamp)(value.restartAt) &&
    oneOf<LaunchReadiness>(READINESS)(value.launch) &&
    (value.start === null || isStartProgress(value.start)) &&
    isTexts(value.stopHolders) &&
    (value.stop === null || isStopProgress(value.stop));

const isCounts = (value: unknown): value is number[] => Array.isArray(value) && value.every(isCount);

const isScheduleSettings = (value: unknown) =>
    isRecord(value) &&
    typeof value.enabled === 'boolean' &&
    oneOf<ScheduleMode>(SCHEDULE_MODES)(value.mode) &&
    Array.isArray(value.times) &&
    value.times.every(isText) &&
    isCount(value.intervalMinutes) &&
    orNull(isText)(value.timeZone) &&
    isCounts(value.warnings) &&
    isCount(value.skipAfterStart) &&
    typeof value.skipWhenEmpty === 'boolean' &&
    isCount(value.memoryLimitMb);

const isMemoryRestart = (value: unknown) =>
    value === null || (isRecord(value) && isCount(value.bytes) && isCount(value.limitMb));

const isSkipped = (value: unknown) =>
    value === null ||
    (isRecord(value) &&
        ((value.kind === 'manual' && isText(value.by)) ||
            (value.kind === 'recentStart' && isTimestamp(value.startedAt))));

const isOccurrence = (value: unknown) =>
    isRecord(value) &&
    isTimestamp(value.at) &&
    orNull(isText)(value.time) &&
    isSkipped(value.skipped) &&
    (value.delayed === null ||
        (isRecord(value.delayed) && isTimestamp(value.delayed.to) && isText(value.delayed.by)));

const isNextRestart = (value: unknown) =>
    isRecord(value) &&
    isTimestamp(value.at) &&
    oneOf<RestartSource>(RESTART_SOURCES)(value.source) &&
    orNull(isText)(value.by) &&
    orNull(isTimestamp)(value.delayedFrom);

export const isScheduleStatus = (value: unknown): value is ScheduleStatus =>
    isRecord(value) &&
    isScheduleSettings(value.settings) &&
    orNull(isId)(value.version) &&
    isText(value.zone) &&
    (value.next === null || isNextRestart(value.next)) &&
    Array.isArray(value.upcoming) &&
    value.upcoming.every(isOccurrence) &&
    (value.oneOff === null ||
        (isRecord(value.oneOff) &&
            isTimestamp(value.oneOff.at) &&
            isText(value.oneOff.by) &&
            isMemoryRestart(value.oneOff.memory) &&
            orNull(isTimestamp)(value.oneOff.replaces) &&
            orNull(isText)(value.oneOff.message)));

export const isConsoleLine = (value: unknown): value is ConsoleLine =>
    Array.isArray(value) &&
    value.length === 7 &&
    isCount(value[0]) &&
    isId(value[1]) &&
    isCount(value[2]) &&
    oneOf<LineKind>(LINE_KINDS)(value[3]) &&
    orNull(isText)(value[4]) &&
    isText(value[5]) &&
    isCount(value[6]);

const isLines = (value: unknown): value is ConsoleLine[] =>
    Array.isArray(value) && value.every(isConsoleLine);

export const isAuditEntry = (value: unknown): value is AuditEntry =>
    isRecord(value) &&
    isId(value.id) &&
    isTimestamp(value.at) &&
    oneOf<ActorKind>(ACTOR_KINDS)(value.actorKind) &&
    orNull(isId)(value.actorId) &&
    orNull(isText)(value.actorName) &&
    orNull(isText)(value.ip) &&
    orNull(isText)(value.userAgent) &&
    oneOf<AuditAction>(AUDIT_ACTIONS)(value.action) &&
    orNull(isText)(value.target) &&
    oneOf<Outcome>(OUTCOMES)(value.outcome) &&
    isRecord(value.details);

/** Every key a known series, every value a finite number. */
const isSeriesValues = (value: unknown) =>
    isRecord(value) &&
    Object.entries(value).every(
        ([series, measured]) => Object.hasOwn(SERIES, series) && isFiniteNumber(measured),
    );

const isChildProcess = (value: unknown) =>
    isRecord(value) &&
    isCount(value.pid) &&
    isText(value.name) &&
    orNull(isFiniteNumber)(value.cpu) &&
    isCount(value.workingSet) &&
    isCount(value.private);

export const isLiveSample = (value: unknown): value is LiveSample =>
    isRecord(value) &&
    isId(value.ts) &&
    oneOf<ServerState>(SERVER_STATES)(value.state) &&
    isSeriesValues(value.values) &&
    Array.isArray(value.children) &&
    value.children.every(isChildProcess) &&
    (value.cores === null || (isCount(value.cores) && value.cores > 0));

/** cfx-server counts its builds from its own start: build 182 on 2026-12-06. */
const isBuild = (value: unknown): value is number => isCount(value) && value >= 1;

const isInstalledBuild = (value: unknown) =>
    isRecord(value) &&
    isBuild(value.build) &&
    (value.origin === null || value.origin === 'download' || value.origin === 'import') &&
    orNull(isText)(value.commit) &&
    orNull(isText)(value.branch) &&
    orNull(isTimestamp)(value.installedAt) &&
    orNull(isText)(value.installedBy) &&
    isCount(value.bytes) &&
    orNull(isCount)(value.files) &&
    isRecord(value.health) &&
    (value.health.kind === 'valid' ||
        (value.health.kind === 'broken' && oneOf<BrokenReason>(BROKEN_REASONS)(value.health.reason)));

const isJob = (value: unknown): value is Record<string, unknown> =>
    isRecord(value) &&
    isCount(value.id) &&
    oneOf<JobKind>(JOB_KINDS)(value.kind) &&
    isBuild(value.build) &&
    oneOf<JobStep>(JOB_STEPS)(value.step) &&
    oneOf<JobState>(JOB_STATES)(value.state) &&
    isText(value.startedBy) &&
    isTimestamp(value.startedAt) &&
    orNull(isTimestamp)(value.finishedAt) &&
    (value.download === null ||
        (isRecord(value.download) &&
            isCount(value.download.received) &&
            isCount(value.download.total) &&
            isCount(value.download.rate))) &&
    (value.entries === null ||
        (isRecord(value.entries) && isCount(value.entries.done) && orNull(isCount)(value.entries.total))) &&
    typeof value.cancelRequested === 'boolean' &&
    (value.failure === null || (isRecord(value.failure) && isText(value.failure.code))) &&
    Array.isArray(value.warnings) &&
    value.warnings.every(oneOf<JobWarning>(JOB_WARNINGS));

export const isArtifactsStatus = (value: unknown): value is ArtifactsStatus =>
    isRecord(value) &&
    (value.program === 'fxServer' || value.program === 'cfxServer') &&
    (value.platform === 'windows' || value.platform === 'linux') &&
    Array.isArray(value.installed) &&
    value.installed.every(isInstalledBuild) &&
    orNull(isBuild)(value.selected) &&
    (value.pending === null ||
        (isRecord(value.pending) &&
            isBuild(value.pending.build) &&
            isText(value.pending.by) &&
            isTimestamp(value.pending.at))) &&
    orNull(isBuild)(value.running) &&
    (value.lastHealthy === null ||
        (isRecord(value.lastHealthy) &&
            isBuild(value.lastHealthy.build) &&
            isTimestamp(value.lastHealthy.since))) &&
    (value.probation === null ||
        (isRecord(value.probation) &&
            isBuild(value.probation.build) &&
            orNull(isBuild)(value.probation.from) &&
            orNull(isTimestamp)(value.probation.readyAt) &&
            orNull(isTimestamp)(value.probation.passesAt))) &&
    orNull(isBuild)(value.highestRun) &&
    (value.notice === null ||
        (isRecord(value.notice) &&
            oneOf<NoticeKind>(NOTICE_KINDS)(value.notice.kind) &&
            isBuild(value.notice.build) &&
            orNull(isBuild)(value.notice.other) &&
            oneOf<NoticeReason>(NOTICE_REASONS)(value.notice.reason) &&
            isTimestamp(value.notice.at))) &&
    orNull(isJob)(value.job) &&
    isRecord(value.settings) &&
    isCount(value.settings.keepBuilds) &&
    typeof value.settings.autoRollback === 'boolean' &&
    typeof value.settings.followLatest === 'boolean' &&
    Array.isArray(value.settings.branches) &&
    value.settings.branches.every(isText) &&
    orNull(isCount)(value.version) &&
    typeof value.legacyFolder === 'boolean' &&
    orNull(isCount)(value.longPath) &&
    (value.disk === null || (isRecord(value.disk) && isCount(value.disk.free) && isCount(value.disk.total)));

const PROCESS_KINDS = {
    dumpServer: true,
    consoleHost: true,
    node: true,
    shell: true,
    other: true,
} satisfies Record<ProcessKind, true>;

const PROTOCOLS = { tcp: true, udp: true } satisfies Record<Protocol, true>;

const SCOPES = { loopback: true, private: true, public: true } satisfies Record<Scope, true>;

const SERVICES = {
    mysql: true,
    postgresql: true,
    redis: true,
    mongodb: true,
    https: true,
    http: true,
    dns: true,
} satisfies Record<Service, true>;

const LISTENER_ROLES = { game: true } satisfies Record<ListenerRole, true>;

const CRASH_KINDS = { crash: true, hang: true, found: true } satisfies Record<CrashKind, true>;

const ANALYSIS_STATES = {
    pending: true,
    done: true,
    noDump: true,
    unreadable: true,
} satisfies Record<AnalysisState, true>;

const CRASH_FILE_KINDS = {
    minidump: true,
    fullDump: true,
    liveDump: true,
    hangDump: true,
    hangReport: true,
    other: true,
} satisfies Record<CrashFileKind, true>;

const THREAD_RUNS = {
    running: true,
    sleeping: true,
    diskWait: true,
    stopped: true,
    zombie: true,
    other: true,
} satisfies Record<ThreadRun, true>;

const SYSCALL_GROUPS = { lock: true, io: true, wait: true, sleep: true } satisfies Record<SyscallGroup, true>;

const ALERT_KINDS = { shell: true, crash: true, hang: true, notListed: true } satisfies Record<
    AlertKind,
    true
>;

const isFlag = (value: unknown): value is boolean => typeof value === 'boolean';

const isListOf =
    <T>(check: (value: unknown) => value is T) =>
    (value: unknown): value is T[] =>
        Array.isArray(value) && value.every(check);

const isTreeProcess = (value: unknown): value is TreeProcess =>
    isRecord(value) &&
    isId(value.id) &&
    isTimestamp(value.runStarted) &&
    isCount(value.generation) &&
    isCount(value.pid) &&
    (value.parent === null ||
        (isRecord(value.parent) && isCount(value.parent.pid) && orNull(isText)(value.parent.name))) &&
    orNull(isText)(value.image) &&
    orNull(isText)(value.name) &&
    orNull(isText)(value.commandLine) &&
    isFlag(value.truncated) &&
    oneOf<ProcessKind>(PROCESS_KINDS)(value.kind) &&
    isTimestamp(value.startedAt) &&
    isTimestamp(value.lastStartedAt) &&
    orNull(isTimestamp)(value.endedAt) &&
    isCount(value.count);

const isDestination = (value: unknown): value is Destination =>
    isRecord(value) &&
    oneOf<Protocol>(PROTOCOLS)(value.protocol) &&
    isText(value.address) &&
    isCount(value.port) &&
    isText(value.process) &&
    oneOf<Scope>(SCOPES)(value.scope) &&
    orNull(oneOf<Service>(SERVICES))(value.service) &&
    isCount(value.open) &&
    isCount(value.peak) &&
    isTimestamp(value.firstSeen) &&
    isTimestamp(value.lastSeen);

const isListener = (value: unknown): value is Listener =>
    isRecord(value) &&
    oneOf<Protocol>(PROTOCOLS)(value.protocol) &&
    isText(value.address) &&
    isCount(value.port) &&
    isText(value.process) &&
    orNull(oneOf<ListenerRole>(LISTENER_ROLES))(value.role) &&
    isCount(value.inbound);

const isThreadState = (value: unknown) =>
    isRecord(value) &&
    isCount(value.tid) &&
    isText(value.name) &&
    oneOf<ThreadRun>(THREAD_RUNS)(value.state) &&
    orNull(isFiniteNumber)(value.cpu) &&
    orNull(isText)(value.syscall) &&
    orNull(oneOf<SyscallGroup>(SYSCALL_GROUPS))(value.syscallGroup);

const isFrame = (value: unknown) =>
    isRecord(value) && orNull(isText)(value.module) && isText(value.offset) && isFlag(value.scanned);

const isAnalysis = (value: unknown) =>
    isRecord(value) &&
    (value.exception === null ||
        (isRecord(value.exception) &&
            isText(value.exception.code) &&
            isText(value.exception.name) &&
            orNull(isText)(value.exception.address))) &&
    (value.thread === null ||
        (isRecord(value.thread) && isCount(value.thread.id) && orNull(isText)(value.thread.name))) &&
    Array.isArray(value.frames) &&
    value.frames.every(isFrame) &&
    orNull(isText)(value.module) &&
    Array.isArray(value.threads) &&
    value.threads.every(isThreadState) &&
    orNull(isFlag)(value.syscallsReadable);

const isCrashFile = (value: unknown) =>
    isRecord(value) &&
    isText(value.name) &&
    isCount(value.bytes) &&
    oneOf<CrashFileKind>(CRASH_FILE_KINDS)(value.kind) &&
    isFlag(value.kept);

const isCrash = (value: unknown): value is Crash =>
    isRecord(value) &&
    isId(value.id) &&
    isTimestamp(value.at) &&
    oneOf<CrashKind>(CRASH_KINDS)(value.kind) &&
    orNull(isTimestamp)(value.runStarted) &&
    orNull(isCount)(value.generation) &&
    orNull(isCount)(value.build) &&
    orNull(isText)(value.exit) &&
    orNull(isText)(value.exitCode) &&
    orNull(isId)(value.signal) &&
    orNull(oneOf<HangCause>(HANG_CAUSES))(value.hangCause) &&
    orNull(isText)(value.signature) &&
    oneOf<AnalysisState>(ANALYSIS_STATES)(value.analysisState) &&
    (value.analysis === null || isAnalysis(value.analysis)) &&
    orNull(isText)(value.watchdogStack) &&
    Array.isArray(value.files) &&
    value.files.every(isCrashFile) &&
    isFlag(value.console) &&
    (value.group === null ||
        (isRecord(value.group) && isCount(value.group.count) && isTimestamp(value.group.firstAt))) &&
    isTimestamp(value.updatedAt);

const isCrashFolder = (value: unknown): value is CrashFolder =>
    isRecord(value) &&
    isCount(value.files) &&
    isCount(value.bytes) &&
    isCount(value.maxFiles) &&
    isCount(value.maxBytes) &&
    orNull(isCount)(value.free);

export const isDiagnosticsSnapshot = (value: unknown): value is DiagnosticsSnapshot =>
    isRecord(value) &&
    isListOf(isTreeProcess)(value.processes) &&
    isListOf(isDestination)(value.destinations) &&
    isListOf(isListener)(value.listeners) &&
    isListOf(isCrash)(value.crashes) &&
    isCrashFolder(value.crashFolder);

export const isDiagnosticsEvent = (value: unknown): value is DiagnosticsEvent => {
    if (!isRecord(value)) {
        return false;
    }
    switch (value.kind) {
        case 'process':
            return isTreeProcess(value.process);
        case 'connections':
            return isListOf(isDestination)(value.destinations) && isListOf(isListener)(value.listeners);
        case 'crash':
            return isCrash(value.crash);
        case 'crashFolder':
            return isCrashFolder(value.folder);
        default:
            return false;
    }
};

const isAlertCrash = (value: unknown) =>
    isRecord(value) &&
    (value.exception === null ||
        (isRecord(value.exception) && isText(value.exception.code) && isText(value.exception.name))) &&
    orNull(isText)(value.module) &&
    orNull(isText)(value.thread) &&
    orNull(isText)(value.exitCode) &&
    orNull(isId)(value.signal) &&
    isFlag(value.busy) &&
    orNull(isText)(value.waitingIn) &&
    isFlag(value.snapshot) &&
    isCount(value.groupCount);

const isAlert = (value: unknown) =>
    isRecord(value) &&
    isText(value.key) &&
    oneOf<AlertKind>(ALERT_KINDS)(value.kind) &&
    isTimestamp(value.at) &&
    isTimestamp(value.lastAt) &&
    isCount(value.count) &&
    orNull(isText)(value.name) &&
    orNull(isText)(value.parent) &&
    (value.crash === null || isAlertCrash(value.crash));

export const isAlertList = (value: unknown): value is AlertList =>
    isRecord(value) && Array.isArray(value.alerts) && value.alerts.every(isAlert) && isTimestamp(value.since);

const SNAPSHOT_KINDS = { start: true, check: true } satisfies Record<SnapshotKind, true>;
const SNAPSHOT_STATES = {
    listing: true,
    hashing: true,
    complete: true,
    partial: true,
    failed: true,
} satisfies Record<SnapshotState, true>;
const PARTIAL_REASONS = {
    limit: true,
    cancelled: true,
    diskFloor: true,
    unreadable: true,
} satisfies Record<PartialReason, true>;
const START_CAUSES = {
    requested: true,
    restart: true,
    scheduled: true,
    recovery: true,
} satisfies Record<StartCause, true>;
const ENVIRONMENT_FACTS = {
    build: true,
    gameBuild: true,
    launch: true,
    cfg: true,
} satisfies Record<EnvironmentFact, true>;

const isChangeCounts = (value: unknown): value is ChangeCounts =>
    isRecord(value) &&
    isCount(value.added) &&
    isCount(value.removed) &&
    isCount(value.updated) &&
    isCount(value.sameVersion) &&
    isCount(value.renamed) &&
    isCount(value.moved) &&
    isCount(value.didNotStart) &&
    isCount(value.checking) &&
    isCount(value.unchanged) &&
    isCount(value.files) &&
    isListOf(oneOf<EnvironmentFact>(ENVIRONMENT_FACTS))(value.environment);

export const isSnapshotSummary = (value: unknown): value is SnapshotSummary =>
    isRecord(value) &&
    isId(value.id) &&
    oneOf<SnapshotKind>(SNAPSHOT_KINDS)(value.kind) &&
    isTimestamp(value.takenAt) &&
    orNull(oneOf<StartCause>(START_CAUSES))(value.cause) &&
    orNull(isText)(value.by) &&
    oneOf<SnapshotState>(SNAPSHOT_STATES)(value.state) &&
    orNull(oneOf<PartialReason>(PARTIAL_REASONS))(value.partialReason) &&
    isFlag(value.baseline) &&
    orNull(isCount)(value.build) &&
    orNull(isCount)(value.gameBuild) &&
    orNull(isCount)(value.files) &&
    orNull(isCount)(value.bytes) &&
    orNull(isChangeCounts)(value.counts) &&
    isFlag(value.crashed) &&
    orNull(isTimestamp)(value.runStarted) &&
    orNull(isCount)(value.generation);

export const isChangesLive = (value: unknown): value is ChangesLive =>
    isRecord(value) && orNull(isSnapshotSummary)(value.latest) && orNull(isSnapshotSummary)(value.check);

const isMapPlayer = (value: unknown) =>
    isRecord(value) &&
    isCount(value.netId) &&
    orNull(isId)(value.player) &&
    orNull(isText)(value.name) &&
    (value.label === null || isRecord(value.label)) &&
    orNull(isFiniteNumber)(value.totalMs) &&
    isFiniteNumber(value.x) &&
    isFiniteNumber(value.y) &&
    isFiniteNumber(value.z) &&
    isFiniteNumber(value.heading);

export const isMapLive = (value: unknown): value is MapLive =>
    isRecord(value) &&
    Array.isArray(value.players) &&
    value.players.every(isMapPlayer) &&
    orNull(isTimestamp)(value.at) &&
    isCount(value.waiting) &&
    isFlag(value.onesync);

const RESOURCES_STAGES = {
    stopped: true,
    starting: true,
    listed: true,
    unreported: true,
} satisfies Record<ResourcesStage, true>;
const RESOURCE_ORIGINS = { server: true, build: true } satisfies Record<ResourceOrigin, true>;
const RESOURCE_STATES = {
    started: true,
    starting: true,
    stopped: true,
    stopping: true,
    unknown: true,
} satisfies Record<ResourceState, true>;
const LIVE_CHANGE_KINDS = {
    started: true,
    stopped: true,
    restarted: true,
} satisfies Record<LiveChangeKind, true>;

const isResourceWarnings = (value: unknown) =>
    isRecord(value) &&
    isCount(value.count) &&
    isCount(value.heavy) &&
    isCount(value.oversized) &&
    isCount(value.missing);

const isResourceTurn = (value: unknown) =>
    isRecord(value) &&
    isTimestamp(value.at) &&
    oneOf<LiveChangeKind>(LIVE_CHANGE_KINDS)(value.kind) &&
    orNull(isText)(value.by) &&
    orNull(isText)(value.with);

const isResourceAsked = (value: unknown) =>
    isRecord(value) && oneOf<LiveChangeKind>(LIVE_CHANGE_KINDS)(value.kind) && isText(value.by);

const isResourceRow = (value: unknown): value is ResourceRow =>
    isRecord(value) &&
    isText(value.name) &&
    isText(value.folder) &&
    oneOf<ResourceOrigin>(RESOURCE_ORIGINS)(value.origin) &&
    orNull(isText)(value.version) &&
    oneOf<ResourceState>(RESOURCE_STATES)(value.state) &&
    orNull(isTimestamp)(value.failedAt) &&
    (value.warnings === null || isResourceWarnings(value.warnings)) &&
    isListOf(isText)(value.dependants) &&
    isFlag(value.controllable) &&
    (value.last === null || isResourceTurn(value.last)) &&
    (value.asked === null || isResourceAsked(value.asked));

const isResourcesRescan = (value: unknown) =>
    isRecord(value) &&
    isTimestamp(value.at) &&
    orNull(isText)(value.by) &&
    isListOf(isText)(value.added) &&
    isCount(value.addedCount) &&
    orNull(isCount)(value.changed);

export const isResourcesView = (value: unknown): value is ResourcesView =>
    isRecord(value) &&
    oneOf<ResourcesStage>(RESOURCES_STAGES)(value.stage) &&
    isCount(value.generation) &&
    isListOf(isResourceRow)(value.resources) &&
    isFlag(value.truncated) &&
    (value.rescan === null || isResourcesRescan(value.rescan)) &&
    isFlag(value.rescanning);

const UNAVAILABLE = { onesync: true, game: true } satisfies Record<EntitiesUnavailable, true>;

const isEntityCounts = (value: unknown): value is EntityCounts =>
    isRecord(value) &&
    orNull(isCount)(value.vehicles) &&
    orNull(isCount)(value.peds) &&
    orNull(isCount)(value.objects) &&
    isCount(value.playerPeds);

export const isEntitiesLive = (value: unknown): value is EntitiesLive =>
    isRecord(value) &&
    orNull(isText)(value.run) &&
    isCount(value.sweep) &&
    orNull(isTimestamp)(value.at) &&
    orNull(oneOf<EntitiesUnavailable>(UNAVAILABLE))(value.unavailable) &&
    orNull(isEntityCounts)(value.counts) &&
    isCount(value.listed) &&
    isFlag(value.truncated) &&
    isCount(value.everyMs) &&
    isFlag(value.spaced) &&
    orNull(isCount)(value.workUs) &&
    orNull(isCount)(value.listUs) &&
    orNull(isCount)(value.frames);

export const isAdmissionStatus = (value: unknown): value is AdmissionStatus =>
    isRecord(value) &&
    isRecord(value.allowlist) &&
    isFlag(value.allowlist.enabled) &&
    isCount(value.allowlist.waiting) &&
    isCount(value.allowlist.approved) &&
    isRecord(value.maintenance) &&
    isFlag(value.maintenance.on) &&
    orNull(isTimestamp)(value.maintenance.since) &&
    orNull(isText)(value.maintenance.by) &&
    isCount(value.maintenance.passes);

const isLogsLive = (value: unknown): value is LogsLive => isRecord(value) && orNull(isId)(value.latestId);

const isClothingLive = (value: unknown): value is ClothingLive =>
    isRecord(value) &&
    Array.isArray(value.projects) &&
    value.projects.every(
        (project) =>
            isRecord(project) &&
            isText(project.id) &&
            isCount(project.revision) &&
            isRecord(project.state) &&
            isText(project.state.state),
    );

const isLogField = (value: unknown): value is LogField =>
    isRecord(value) && isText(value.key) && isText(value.value);

const isLogPlayer = (value: unknown): value is LogPlayer =>
    isRecord(value) &&
    orNull(isText)(value.license) &&
    orNull(isText)(value.name) &&
    orNull(isCount)(value.serverId) &&
    orNull(isId)(value.profile) &&
    orNull(isText)(value.label);

const LOG_LEVELS = { info: true, success: true, warning: true, error: true } satisfies Record<LogLevel, true>;

const isLogLevel = (value: unknown): value is LogLevel => isText(value) && Object.hasOwn(LOG_LEVELS, value);

export const isLogLine = (value: unknown): value is LogLine =>
    isRecord(value) &&
    isId(value.id) &&
    isTimestamp(value.at) &&
    isText(value.channel) &&
    (value.event === null || (isRecord(value.event) && isText(value.event.kind))) &&
    isText(value.text) &&
    isListOf(isLogField)(value.fields) &&
    isLogLevel(value.level) &&
    orNull(isLogPlayer)(value.player) &&
    orNull(isLogPlayer)(value.target) &&
    orNull(isText)(value.actor) &&
    orNull(isText)(value.resource) &&
    isFlag(value.private);

const isLogBatch = (value: unknown): value is LogBatch => isRecord(value) && isListOf(isLogLine)(value.lines);

const isLogAlert = (value: unknown): value is LogAlert =>
    isRecord(value) &&
    isCount(value.rule) &&
    isText(value.name) &&
    isText(value.search) &&
    orNull(isLogLevel)(value.level) &&
    isCount(value.count) &&
    isLogLine(value.line);

const isLogAlerts = (value: unknown): value is LogAlerts =>
    isRecord(value) && isListOf(isLogAlert)(value.alerts);

const isNodeList = (value: unknown): value is NodeList =>
    isRecord(value) &&
    Array.isArray(value.nodes) &&
    value.nodes.every(
        (node) =>
            isRecord(node) &&
            isText(node.id) &&
            isText(node.name) &&
            oneOf<NodeState>(NODE_STATES)(node.state) &&
            orNull(isTimestamp)(node.since) &&
            orNull(isText)(node.version) &&
            Array.isArray(node.servers) &&
            node.servers.every(
                (server) =>
                    isRecord(server) &&
                    isText(server.id) &&
                    isText(server.name) &&
                    orNull(oneOf<ServerState>(SERVER_STATES))(server.state) &&
                    isText(server.permissions),
            ) &&
            orNull(isText)(node.key) &&
            orNull(isTimestamp)(node.pairingExpiresAt) &&
            isTimestamp(node.createdAt) &&
            isText(node.permissions) &&
            orNull(isTimestamp)(node.updateRequestedAt) &&
            orNull(isText)(node.updateTo),
    );

const isSnapshotData = (topic: Topic, data: unknown) => {
    if (!isRecord(data)) {
        return false;
    }
    switch (topic) {
        case 'status':
            return isText(data.version) && isTimestamp(data.startedAt);
        case 'audit':
            return orNull(isId)(data.latestId);
        case 'server.status':
            return isServerStatus(data);
        case 'console':
            return (
                isLines(data.lines) &&
                typeof data.gap === 'boolean' &&
                typeof data.restarted === 'boolean' &&
                isCount(data.last)
            );
        case 'metrics.live':
            return orNull(isLiveSample)(data.latest);
        case 'server.schedule':
            return isScheduleStatus(data);
        case 'server.artifacts':
            return isArtifactsStatus(data);
        case 'server.alerts':
            return isAlertList(data);
        case 'server.diagnostics':
            return isDiagnosticsSnapshot(data);
        case 'server.changes':
            return isChangesLive(data);
        case 'server.map':
            return isMapLive(data);
        case 'server.resources':
            return isResourcesView(data);

        case 'server.entities':
            return isEntitiesLive(data);
        case 'server.admission':
            return isAdmissionStatus(data);
        case 'server.logs':
        case 'server.logs.private':
            return isLogsLive(data);
        case 'server.logs.alerts':
            return isLogAlerts(data);
        case 'server.clothing':
            return isClothingLive(data);
        case 'server.recordings':
            return isCount(data.revision);
        case 'nodes':
            return isNodeList(data);
    }
};

const isEventData = (topic: Topic, data: unknown) => {
    switch (topic) {
        case 'status':
            return false;
        case 'audit':
            return isAuditEntry(data);
        case 'server.status':
            return isServerStatus(data);
        case 'console':
            return isRecord(data) && isLines(data.lines);
        case 'metrics.live':
            return isLiveSample(data);
        case 'server.schedule':
            return isScheduleStatus(data);
        case 'server.artifacts':
            return isArtifactsStatus(data);
        case 'server.alerts':
            return isAlertList(data);
        case 'server.diagnostics':
            return isDiagnosticsEvent(data);
        case 'server.changes':
            return isChangesLive(data);
        case 'server.map':
            return isMapLive(data);
        case 'server.resources':
            return isResourcesView(data);

        case 'server.entities':
            return isEntitiesLive(data);
        case 'server.admission':
            return isAdmissionStatus(data);
        case 'server.logs':
        case 'server.logs.private':
            return isLogBatch(data);
        case 'server.logs.alerts':
            return isLogAlerts(data);
        case 'server.clothing':
            return isClothingLive(data);
        case 'server.recordings':
            return isRecord(data) && isCount(data.revision);
        case 'nodes':
            return isNodeList(data);
    }
};

/** A message from Observer, or null when it is not one the contract knows. */
export const parseServerMessage = (text: string): ServerMessage | null => {
    let message: unknown;
    try {
        message = JSON.parse(text);
    } catch {
        return null;
    }
    if (!isRecord(message)) {
        return null;
    }
    const valid = (() => {
        switch (message.type) {
            case 'hello':
                return isId(message.connectionId) && isId(message.contract);
            case 'snapshot':
                return isTopic(message.topic) && isSnapshotData(message.topic, message.data);
            case 'event':
                return isTopic(message.topic) && isEventData(message.topic, message.data);
            case 'resync':
                return isTopic(message.topic);
            case 'unsubscribed':
                return isTopic(message.topic) && isUnsubscribeReason(message.reason);
            case 'pong':
                return true;
            // The panel does not act on these; a code it does not know reads as any other.
            case 'error':
                return isText(message.code);
            default:
                return false;
        }
    })();
    return valid ? (message as ServerMessage) : null;
};
