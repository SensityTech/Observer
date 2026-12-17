//! The audit log as the panel reads it: a closed catalog of actions, who did them and how it went.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// Every action the audit log records. Stored by name, so a variant is never renamed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AuditAction {
    SetupCompleted,
    SetupLinkCreated,
    LoginSucceeded,
    /// One entry per username, network and 15-minute window, with the count in `details`.
    LoginFailed,
    Logout,
    SessionRevoked,
    PasswordChanged,
    /// A user picked the language they read the panel in, which `details` names.
    LanguageChanged,
    UserCreated,
    UserDeleted,
    UserPermissionsChanged,
    UserPasswordReset,
    UserUnlocked,
    /// Only for actions whose permission is sensitive or critical.
    PermissionDenied,
    AuditExported,
    /// A signed-in user entered their password again, which unlocks sensitive actions for a while.
    /// A wrong one is a failure, as a wrong current password is for `PasswordChanged`.
    Reauthenticated,
    /// The owner changed how FXServer is launched. `details` holds each changed setting with its
    /// value before and after.
    LaunchSettingsChanged,
    /// Someone started FXServer, or Observer did as it started (`automatic`). A start that failed
    /// is a failure, with the step that failed as its `reason`.
    ServerStarted,
    ServerStopped,
    ServerRestarted,
    /// Someone gave a start more time before Observer takes it for stuck. `details` holds the
    /// `minutes` given.
    ServerStartExtended,
    /// A stop went on without the resources that held it: their limit ran out (`limit`), or
    /// Windows was closing Observer's console and left no time to wait (`consoleClosed`).
    /// `details` holds the `resources` that had not released the stop, the `reason` and the
    /// `waitedSeconds`.
    ServerStopHoldExpired,
    /// Someone had FXServer quit without waiting for the resources that held the stop.
    /// `details` holds the `resources` that had not released it.
    ServerStopHoldSkipped,
    /// The owner saved the launch's cfg from the panel. The target is the file; `details` holds
    /// the lines `added` and `removed`, never their text.
    ServerCfgChanged,
    /// The owner put an earlier version of the cfg back. `details` holds the `version` and the
    /// lines `added` and `removed`.
    ServerCfgRestored,
    /// The owner had Observer write a new server in an empty folder. The target is the folder;
    /// `details` holds the `edition`, the `port` and `maxClients`, never the licence key.
    ServerCreated,
    /// Written before the command reaches FXServer, with the `command` as the console shows it,
    /// secrets masked. `observer_cmd` is denied, with its `refusal`.
    ConsoleCommandSent,
    /// A console log file was downloaded; the target is its name.
    ConsoleLogDownloaded,
    /// FXServer failed too often in a row: Observer stopped restarting it until someone starts it.
    /// `details` holds the `failures` counted.
    ServerCrashLoop,
    /// `details` holds each changed setting with its value before and after, and what the change
    /// `dropped`: a skip or a delay of an occurrence the schedule no longer has.
    ScheduleChanged,
    /// By a user, or by the system when FXServer started shortly before (`recentStart`).
    ScheduledRestartSkipped,
    ScheduledRestartRestored,
    ScheduledRestartDelayed,
    /// A restart that did not happen: its time passed while Observer was held up (`late`), or
    /// FXServer was busy, or its launch settings are refused on this host.
    ScheduledRestartMissed,
    OneOffRestartPlanned,
    /// By a user, or by the system when the run it was planned for ended first.
    OneOffRestartCancelled,
    /// An install or an import began, with the build and its `kind`.
    BuildInstallStarted,
    /// Someone cancelled the job, at the `step` it was at.
    BuildInstallCancelled,
    /// By whoever started the job; a failure when the build was not installed, with the `step`
    /// and the `reason`.
    BuildInstallFinished,
    /// By a user, with how the build `apply`s; by the system for the first build installed or a
    /// build folder adopted at start.
    BuildSelected,
    /// A build waits for the next scheduled restart.
    PendingBuildSet,
    PendingBuildCancelled,
    /// The scheduled restart made the pending build the selected one.
    PendingBuildApplied,
    /// The pending build was deleted or broken by the scheduled restart: it was not applied.
    PendingBuildDropped,
    /// A new build stayed up long enough after it got ready: it is the last healthy one.
    ProbationPassed,
    /// A new build crashed or hung in its probation and FXServer kept it, for the `why` given.
    ProbationFailed,
    /// A new build failed its probation: FXServer went back to the last healthy one.
    BuildRolledBack,
    /// By hand, or by a `cleanup`.
    BuildDeleted,
    /// `details` holds each changed setting with its value before and after.
    ArtifactSettingsChanged,
    /// A build's archive or copy went into the build archive, by the archive itself or by the
    /// owner's import, with its `kind`; a failure when it did not, with the `step` and the `reason`.
    BuildArchived,
    /// The build archive removed a build to stay within its budget.
    BuildArchivePruned,
    /// Someone removed a build from the build archive; `lastCopy` when Cfx.re no longer offered it.
    ArchivedBuildRemoved,
    /// Someone pinned a kept build, or let it go (`pinned`).
    ArchivedBuildPinned,
    /// `details` holds each changed setting with its value before and after.
    BuildArchiveSettingsChanged,
    /// Observer began to stop, and FXServer with it. `details` says where the request came
    /// `from`: someone at the host (its window or its console) or a signal.
    ObserverStopped,
    /// FXServer's tree started a shell or a program it never starts by itself. At most one entry
    /// per program and run every 10 minutes, the starts since the previous one in `repeated`.
    TreeProcessStarted,
    /// Observer pictured a hung server before killing it: a dump, or on Linux a report of its
    /// threads. A failure carries its `reason`.
    HangSnapshotTaken,
    /// The owner downloaded one of a crash's files.
    CrashFileDownloaded,
    /// The owner deleted a crash's files; the analysis stays.
    CrashFilesDeleted,
    /// A run's tree started more programs and command lines than its rows and audit entries keep:
    /// once when it happens, then at the run's end with the starts whose command line was not kept
    /// in `unrecorded`.
    TreeRecordsFull,
    FileSessionOpened,
    /// With its reads counted: files and bytes.
    FileSessionClosed,
    /// One entry per login, network and 15-minute window.
    FileLoginFailed,
    FileWritten,
    FileDeleted,
    FolderCreated,
    FolderRemoved,
    FileRenamed,
    /// A folder moved with everything in it, which `entries` counts.
    FolderRenamed,
    FileRefused,
    /// A session reached its cap of change entries.
    FileRecordsFull,
    FileGroupCreated,
    FileGroupChanged,
    FileGroupDeleted,
    FileAccessChanged,
    ServiceAccessCreated,
    ServiceAccessChanged,
    ServiceAccessDeleted,
    FileKeyAdded,
    FileKeyRemoved,
    FileSessionDisconnected,
    FileSettingsChanged,
    FileHostKeyCreated,
    /// Every trace of a player was erased on request. The target is the licence's keyed
    /// fingerprint, never the licence.
    PlayerForgotten,
    /// txAdmin's players database was taken in. The details hold the file's size and counts only.
    PlayersImported,
    /// The retentions of the players' identities, play time per day and profiles changed.
    PlayersRetentionChanged,
    /// The drop log went out as CSV. The details hold the kinds of its filters, never their
    /// values, and the row count.
    PlayerDropsExported,
    /// A player, or identifiers typed by hand, were banned. The target is the ban's code;
    /// `details` hold the profile's id, the licence, the reason, `minutes` (absent when
    /// permanent), the counts of identifiers and tokens held, and `dropped` when a connected
    /// player was dropped.
    PlayerBanned,
    /// The target is the ban's code; `details` hold the reason given, if any.
    BanLifted,
    /// The bans of txAdmin's players database were taken in, after its players. The target is the
    /// server; `details` hold where they hold and the counts only.
    BansImported,
    /// An active ban's reason or end was changed. The target is the ban's code; `details` hold
    /// `reason` and `endsAt`, whichever changed, each with its value before and after: an end is
    /// null for a permanent ban.
    BanEdited,
    /// `details` hold each changed setting with its value before and after.
    BansSettingsChanged,
    /// The owner added the live map's image, or removed it. `details` hold its size, never the path
    /// it came from, or `removed`.
    MapImageChanged,
    /// `details` hold the live map's settings before and after.
    MapSettingsChanged,
    /// Someone deleted entities of the game. `details` hold how many were asked for and how many
    /// were deleted, the count of each other outcome, and the largest groups deleted, each a
    /// model, a kind and the resource that created them.
    EntitiesDeleted,
    /// `details` hold the entities' settings before and after.
    EntitiesSettingsChanged,
    /// The daily drop rates went out as CSV.
    DropRatesExported,
    /// How long players' sessions and their texts are kept changed.
    DropsRetentionChanged,
    /// A diff or a full file of the server's contents, once an hour per account, file and pair
    /// of starts.
    ChangeContentsViewed,
    ChangeSettingsChanged,
    ChangeContentsPurged,
    ChangeVerifyRequested,
    /// A check of the disk, which reads the server folder at the capped rate.
    ChangeCheckRequested,
    /// The owner changed a tool's settings. The target is the tool; `details` holds each changed
    /// setting with its value before and after.
    ToolSettingsChanged,
    /// A tool's run changed files in the server folder. The target is the tool; `details` holds
    /// the `run`, its `trigger`, the `files` changed (a capped list) and their `count`.
    ToolFilesChanged,
    /// A tool gave files back entries it had taken out, or their original. The target is the
    /// tool; `details` holds the `run`, the `reason` (`heal` or `undo`), the `files` (a capped
    /// list) and their `count`.
    ToolFilesRestored,
    /// The owner staged a tool's fix for the next start of FXServer. The target is the tool;
    /// `details` holds the `fixes` it plans.
    ToolFixStaged,
    /// A staged fix was dropped: by the owner, or by Observer when the scan before the start
    /// planned another fix than the one staged (`planChanged`).
    ToolFixUnstaged,
    /// The owner turned an optional feature on or off. The target is the feature; `details`
    /// holds `enabled` and when it `applies` (`now` or `nextStart`). A refusal by the host's
    /// lock in `observer.toml` is `denied`.
    FeatureChanged,
    /// The owner said where SFTP listens, or took its address back. `details` holds `listen` and
    /// `previous`, each an address or null.
    SftpListenChanged,
    /// The owner said they know why a resource calls a host, which Debug then no longer shows as
    /// new. The target is the resource; `details` holds the `host`.
    DebugHostKnown,
    /// `details` holds each changed setting with its value before and after, and
    /// `passwordChanged` when the manual source's password was replaced, never the password.
    BackupSettingsChanged,
    /// The target is the destination's id; `details` hold its name, kind and fields, never its
    /// secret, and `secretSet` when one was given.
    BackupDestinationCreated,
    /// `details` hold each changed field with its value before and after, and `secretChanged`.
    BackupDestinationChanged,
    /// `details` hold its name, kind, and the copies left where it pointed (`stored`).
    BackupDestinationDeleted,
    /// A run ended, by whoever asked for it or the system. The target is the run; `details` hold
    /// its `trigger`, `outcome`, `database`, `fileBytes`, the copies `stored` and `failed`,
    /// `serverStarted`, and the `error` it failed with.
    BackupFinished,
    /// Someone cancelled the run under way, the target.
    BackupCancelled,
    /// A copy of a backup went out of Observer: the target is the run, `details` hold the `copy` and
    /// its `destination`.
    BackupDownloaded,
    /// The owner deleted a backup's copies everywhere: the target is the run, `details` hold the
    /// copies `deleted` and those that could not be (`failed`).
    BackupDeleted,
    /// A destination's retention let copies go after a run. The target is the destination;
    /// `details` hold the `run` and the copies `deleted`.
    BackupsExpired,
    /// Someone began to write a backup back into the database. The target is the run restored;
    /// `details` hold the `copy`, its `destination` and the `database`.
    BackupRestoreStarted,
    /// A restore ended. The target is the run restored; `details` hold the `outcome`, the
    /// `database`, the `safetyRun` made before, whether the database was `leftPartial`, and the
    /// `error` it failed with.
    BackupRestoreFinished,
    /// Someone said a crash wave the statistics linked to a change is not related to it. The
    /// target is the link's key.
    StatisticsLinkDismissed,
    /// The link was taken back.
    StatisticsLinkRestored,
    /// The owner asked to install a release of Observer, or Observer began one by itself
    /// (`byItself`). The target is its version; `details` hold when it `applies` (`now` or
    /// `scheduledRestart`).
    ObserverUpdateStarted,
    /// The install was cancelled before Observer restarted, at the `step` it was at: by the owner,
    /// as they turned automatic installs off (`autoInstallOff`) or not, or by the system when the
    /// restart it waited for did not come.
    ObserverUpdateCancelled,
    /// How an install ended, by the system. A success once the new version started (`from`,
    /// `to`); a failure when the release could not be downloaded or verified (`reason`), or when
    /// the new version did not finish starting and the previous one came back (`rolledBack`).
    ObserverUpdateFinished,
    /// The owner changed whether newer stable releases install by themselves at the next
    /// scheduled restart; `details` hold `autoInstall`.
    ObserverUpdateSettingsChanged,
    /// The owner chose not to install a release: it no longer installs by itself, and an install
    /// of it that waited stopped, at the `step` it was at.
    ObserverUpdateDeclined,
    /// Someone started a resource from the panel. The target is the resource; `details` hold the
    /// `command` written to FXServer's console.
    ResourceStarted,
    /// Someone stopped a resource. `details` hold the `command` and the `dependants`: the started
    /// resources that depend on it, which FXServer stops with it.
    ResourceStopped,
    /// Someone restarted a resource. `details` hold the `command`, the `dependants` and whether
    /// Observer started those again (`startedAgain`).
    ResourceRestarted,
    /// Someone had FXServer read its resource folders again.
    ResourcesRescanned,
    /// A connected player was kicked. The target is their name, when the server gave one;
    /// `details` hold their `serverId`, their `license` and the `reason`.
    PlayerKicked,
    /// Everyone connected was kicked. `details` hold the `reason` and the `players` Observer
    /// counted as connected.
    EveryoneKicked,
    /// `details` hold each changed setting with its value before and after.
    KickSettingsChanged,
    /// An announcement was raised for the server's resources to show. `details` hold its
    /// `message`.
    AnnouncementSent,
    /// A message to one connected player was raised for the server's resources to show. The
    /// target is the player's name, when the server gave one; `details` hold their `serverId`,
    /// their `license` and the `message`.
    DirectMessageSent,
    /// A refused player's request was approved. The target is the request's code; `details` hold
    /// the licence and the player's name.
    AllowlistRequestApproved,
    /// The target is the request's code; `details` hold the licence and the player's name.
    AllowlistRequestDenied,
    /// Every request last tried at `until` or before was denied; `details` hold how many.
    AllowlistRequestsDenied,
    /// A licence was approved ahead of a first visit. `details` hold the licence and the note.
    AllowlistLicenceApproved,
    /// An approval was taken back. `details` hold the licence, the player's name and the note.
    AllowlistApprovalRemoved,
    /// `details` hold each changed setting with its value before and after.
    AllowlistSettingsChanged,
    /// Maintenance mode was turned on: the server refuses every player but those on its list.
    /// `details` hold how many are on it.
    MaintenanceStarted,
    /// Maintenance mode was turned off. `details` hold since when it was on.
    MaintenanceEnded,
    /// A licence was put on the list of those who get in during maintenance. `details` hold the
    /// licence, the player's name and the note.
    MaintenancePassAdded,
    /// The same `details`, for a licence taken off the list.
    MaintenancePassRemoved,
    /// `details` hold each changed setting with its value before and after.
    MaintenanceSettingsChanged,
    /// The target is the role's name; `details` hold its id and permissions.
    RoleCreated,
    /// The target is the role's name; `details` hold its id, its name before when it changed, the
    /// permissions added and removed, and how many accounts hold it.
    RoleChanged,
    /// The target is the role's name; `details` hold its id, its permissions and the accounts that
    /// held it.
    RoleDeleted,
    /// `details` hold the application's id, the server's id, the panel's address, and whether the
    /// client secret and the bot token changed. Never a secret.
    DiscordSettingsChanged,
    /// Signing in with Discord was turned off. `details` hold the Discord accounts signed out.
    DiscordSettingsRemoved,
    /// The target is the role's name; `details` hold its id and the Discord roles added and removed.
    DiscordLinksChanged,
    /// `details` hold the server's address, the API key, and whether the secret changed. Never a
    /// secret.
    LivekitSettingsChanged,
    /// The LiveKit server was forgotten: no player view can begin until another is set up.
    LivekitSettingsRemoved,
    /// A Discord user was turned away at sign-in. The target is their Discord name; `details` hold
    /// their Discord id and the reason, as an `ErrorCode`.
    DiscordLoginRefused,
    /// Observer read an account's roles on Discord again and they changed. The target is the
    /// account; `details` hold the roles added and removed and, when none is left, how many
    /// sessions ended.
    DiscordRolesSynced,
    /// `details` hold the log channels' settings before and after.
    LogsSettingsChanged,
    /// A capture of FXServer's profiler started. `details` hold the `ticks` asked.
    ProfilerRecorded,
    /// The target is the resource; `details` hold the project's id and category.
    ClothingProjectCreated,
    /// A resource of the server became a clothing project. The target is the resource; `details` hold the project, its packs, garments and the files left unresolved.
    ClothingProjectTakenOver,
    /// The target is the resource; `details` hold the project, the version made and the edits.
    ClothingProjectEdited,
    /// The target is the resource; `details` hold the project, the version made and the garments added.
    ClothingImported,
    /// `details` hold the project and the version now at its head.
    ClothingEditUndone,
    /// `details` hold the project and the version now at its head.
    ClothingEditRedone,
    /// `details` hold the project and the version restored.
    ClothingVersionRestored,
    /// `details` hold the project and the items put back.
    ClothingTrashRestored,
    /// The project went to the trash; the server's resource stays. The target is the resource.
    ClothingProjectDeleted,
    /// A deleted project came back. `details` hold its id.
    ClothingProjectRestored,
    /// A build went in place before a start. The target is the resource; `details` hold the version and the start.
    ClothingDeployed,
    /// FXServer did not start a resource just put in place. The target is the resource; `details` hold the version.
    ClothingDeployFailed,
    /// The resource before the latest deployment goes back at the next start. The target is the resource.
    ClothingRollBackAsked,
    /// The resource before the latest deployment went back. The target is the resource.
    ClothingRolledBack,
    /// The clothing settings changed; `details` hold them before and after.
    ClothingSettingsChanged,
    /// The clothing store was swept; `details` hold what went.
    ClothingPruned,
    /// A project's built resource was downloaded as a zip. The target is the resource.
    ClothingExported,
    /// A version was built, when the clothing settings write builds. The target is the resource;
    /// `details` hold the version, its files and its warnings.
    ClothingBuilt,
    /// The clothing store was checked, and repaired when asked; `details` hold the counts.
    ClothingStoreChecked,
    /// The files of a freemode ped were sent for the preview; `details` hold the gender and the
    /// parts.
    ClothingPedSet,
    /// The `.ycd` files the ped plays were sent; `details` hold their names.
    ClothingPedClipsSet,
    /// A member of the staff began watching a player's view. The target is the player's name,
    /// when the server gave one; `details` hold their `serverId` and their `license`.
    PlayerViewStarted,
    /// A member of the staff stopped watching a player's view. The target is the player's name;
    /// `details` hold their `serverId`, their `license`, the `seconds` watched and the `reason`
    /// the view ended for them, `closed` when they closed it.
    PlayerViewEnded,
    /// A crash knowledge entry was written. The target is its key; `details` hold its title.
    CrashNoteCreated,
    /// An entry was changed. The target is its key; `details` hold its title and version.
    CrashNoteEdited,
    /// An entry was deleted, with what the staff found for it. The target is its key.
    CrashNoteDeleted,
    /// What the staff found of a crash was added to an entry. The target is the entry's key;
    /// `details` hold the player's profile, if one was named.
    CrashFindingAdded,
    CrashFindingDeleted,
    /// A knowledge file was imported; `details` hold the counts.
    CrashKnowledgeImported,
    /// The base was downloaded as a file; `details` hold how many entries.
    CrashKnowledgeExported,
    /// Lines of the log channels were exported. `details` hold the format and the filter.
    LogsExported,
    /// A search of the Logs page was kept or changed. The target is its name; `details` hold its
    /// id and whether everyone sees it.
    LogSearchSaved,
    /// The target is the search's name; `details` hold its id and whose it was.
    LogSearchDeleted,
    /// The owner added a game server; `target` is its id, `details` hold its name.
    ServerAdded,
    /// The owner renamed a server; `details` hold the name before and after.
    ServerRenamed,
    /// The owner removed a server and everything Observer kept for it but its folder, set aside.
    ServerRemoved,
    /// The owner put the servers in another order; `details` hold the ids in their new order.
    ServersReordered,
    /// The owner of a hub added a node; `target` is its id, `details` hold its name.
    NodeAdded,
    /// A pairing string was shown for a node, the target; the one before no longer works.
    NodePairingIssued,
    /// A node used its pairing string; `details` hold its key's fingerprint.
    NodePaired,
    /// The owner of a hub removed a node, which forgets its key: the node can no longer connect.
    NodeRemoved,
    /// A connection claimed to be a node and did not prove it; the target is the node it named.
    NodeSignatureRefused,
    /// This Observer paired with a hub; `target` is the hub's address, `details` the key's fingerprint.
    HubPaired,
    /// This Observer forgot its hub and its own key.
    HubUnpaired,
    /// The hub did not prove the identity this Observer paired with; the target is its address.
    HubSignatureRefused,
    /// The owner of a node changed what its hub may do; `details` hold the settings before and after.
    NodeSettingsChanged,
    /// The owner of a hub asked a node, the target, to run the hub's version; `details` hold it.
    NodeUpdateRequested,
    /// The hub asked this Observer to run its version, the target, and it did not; `details` hold
    /// `updateRefusal`: `hostCode`, `updatesOff`, `blocked` (with `block`), `notAvailable` (with
    /// `latest`) or `failed` (with `code`).
    NodeUpdateRefused,
    /// This Observer took the bans its hub holds on every server; `details` count those added,
    /// changed and lifted.
    HubBansReceived,
    /// A user turned on two-factor authentication for their account.
    TwoFactorEnabled,
    /// A user turned it off with their password; a wrong password is a failure.
    TwoFactorDisabled,
    /// Someone at the host turned it off for an account, the target, whose sessions all ended.
    TwoFactorReset,
    /// A user had new recovery codes made, which replace the old ones; a wrong password is a
    /// failure.
    RecoveryCodesRegenerated,
    /// A user signed in or confirmed who they are with a recovery code; `details` hold how many
    /// are `left`.
    RecoveryCodeUsed,
    /// The owner changed whether accounts with a password must set up two-factor authentication;
    /// `details` hold `required`.
    TwoFactorRequirementChanged,
    /// The owner changed how long the password entered again keeps sensitive actions open;
    /// `details` hold the `window`, `before` and `after`.
    ReauthWindowChanged,
    /// Observer kept the recording of a death. The target is the victim's name; `details` hold
    /// its `id`, the `victim` and `killer` licences and the `parts` it received.
    RecordingMade,
    /// A member of the staff played a part of a recording. The target is the recording's id;
    /// `details` hold the `role`.
    RecordingViewed,
    /// A recording was kept from the retention, or given back to it. The target is its id;
    /// `details` hold `kept`.
    RecordingKept,
    /// A recording was deleted, by hand or by the retention (`details` hold `retention`). The
    /// target is its id.
    RecordingDeleted,
    /// A player was marked, or their mark's note changed. The target is their licence; `details`
    /// hold the `note`.
    RecordingMarkSet,
    /// A player's mark was taken off. The target is their licence.
    RecordingMarkRemoved,
    /// The recordings' settings changed; `details` hold them before and after.
    RecordingsSettingsChanged,
}

impl AuditAction {
    pub const ALL: [Self; 224] = [
        Self::SetupCompleted,
        Self::SetupLinkCreated,
        Self::LoginSucceeded,
        Self::LoginFailed,
        Self::Logout,
        Self::SessionRevoked,
        Self::PasswordChanged,
        Self::LanguageChanged,
        Self::UserCreated,
        Self::UserDeleted,
        Self::UserPermissionsChanged,
        Self::UserPasswordReset,
        Self::UserUnlocked,
        Self::PermissionDenied,
        Self::AuditExported,
        Self::Reauthenticated,
        Self::LaunchSettingsChanged,
        Self::ServerStarted,
        Self::ServerStopped,
        Self::ServerRestarted,
        Self::ServerStartExtended,
        Self::ServerStopHoldExpired,
        Self::ServerStopHoldSkipped,
        Self::ServerCfgChanged,
        Self::ServerCfgRestored,
        Self::ServerCreated,
        Self::ConsoleCommandSent,
        Self::ConsoleLogDownloaded,
        Self::ServerCrashLoop,
        Self::ScheduleChanged,
        Self::ScheduledRestartSkipped,
        Self::ScheduledRestartRestored,
        Self::ScheduledRestartDelayed,
        Self::ScheduledRestartMissed,
        Self::OneOffRestartPlanned,
        Self::OneOffRestartCancelled,
        Self::BuildInstallStarted,
        Self::BuildInstallCancelled,
        Self::BuildInstallFinished,
        Self::BuildSelected,
        Self::PendingBuildSet,
        Self::PendingBuildCancelled,
        Self::PendingBuildApplied,
        Self::PendingBuildDropped,
        Self::ProbationPassed,
        Self::ProbationFailed,
        Self::BuildRolledBack,
        Self::BuildDeleted,
        Self::ArtifactSettingsChanged,
        Self::BuildArchived,
        Self::BuildArchivePruned,
        Self::ArchivedBuildRemoved,
        Self::ArchivedBuildPinned,
        Self::BuildArchiveSettingsChanged,
        Self::ObserverStopped,
        Self::TreeProcessStarted,
        Self::HangSnapshotTaken,
        Self::CrashFileDownloaded,
        Self::CrashFilesDeleted,
        Self::TreeRecordsFull,
        Self::FileSessionOpened,
        Self::FileSessionClosed,
        Self::FileLoginFailed,
        Self::FileWritten,
        Self::FileDeleted,
        Self::FolderCreated,
        Self::FolderRemoved,
        Self::FileRenamed,
        Self::FolderRenamed,
        Self::FileRefused,
        Self::FileRecordsFull,
        Self::FileGroupCreated,
        Self::FileGroupChanged,
        Self::FileGroupDeleted,
        Self::FileAccessChanged,
        Self::ServiceAccessCreated,
        Self::ServiceAccessChanged,
        Self::ServiceAccessDeleted,
        Self::FileKeyAdded,
        Self::FileKeyRemoved,
        Self::FileSessionDisconnected,
        Self::FileSettingsChanged,
        Self::FileHostKeyCreated,
        Self::PlayerForgotten,
        Self::PlayersImported,
        Self::PlayersRetentionChanged,
        Self::PlayerDropsExported,
        Self::PlayerBanned,
        Self::BanLifted,
        Self::BansImported,
        Self::BanEdited,
        Self::BansSettingsChanged,
        Self::MapImageChanged,
        Self::MapSettingsChanged,
        Self::EntitiesDeleted,
        Self::EntitiesSettingsChanged,
        Self::DropRatesExported,
        Self::DropsRetentionChanged,
        Self::ChangeContentsViewed,
        Self::ChangeSettingsChanged,
        Self::ChangeContentsPurged,
        Self::ChangeVerifyRequested,
        Self::ChangeCheckRequested,
        Self::ToolSettingsChanged,
        Self::ToolFilesChanged,
        Self::ToolFilesRestored,
        Self::ToolFixStaged,
        Self::ToolFixUnstaged,
        Self::FeatureChanged,
        Self::SftpListenChanged,
        Self::DebugHostKnown,
        Self::BackupSettingsChanged,
        Self::BackupDestinationCreated,
        Self::BackupDestinationChanged,
        Self::BackupDestinationDeleted,
        Self::BackupFinished,
        Self::BackupCancelled,
        Self::BackupDownloaded,
        Self::BackupDeleted,
        Self::BackupsExpired,
        Self::StatisticsLinkDismissed,
        Self::StatisticsLinkRestored,
        Self::ObserverUpdateStarted,
        Self::ObserverUpdateCancelled,
        Self::ObserverUpdateFinished,
        Self::ObserverUpdateSettingsChanged,
        Self::ObserverUpdateDeclined,
        Self::ResourceStarted,
        Self::ResourceStopped,
        Self::ResourceRestarted,
        Self::ResourcesRescanned,
        Self::PlayerKicked,
        Self::EveryoneKicked,
        Self::KickSettingsChanged,
        Self::AnnouncementSent,
        Self::DirectMessageSent,
        Self::AllowlistRequestApproved,
        Self::AllowlistRequestDenied,
        Self::AllowlistRequestsDenied,
        Self::AllowlistLicenceApproved,
        Self::AllowlistApprovalRemoved,
        Self::AllowlistSettingsChanged,
        Self::MaintenanceStarted,
        Self::MaintenanceEnded,
        Self::MaintenancePassAdded,
        Self::MaintenancePassRemoved,
        Self::MaintenanceSettingsChanged,
        Self::RoleCreated,
        Self::RoleChanged,
        Self::RoleDeleted,
        Self::DiscordSettingsChanged,
        Self::DiscordSettingsRemoved,
        Self::DiscordLinksChanged,
        Self::LivekitSettingsChanged,
        Self::LivekitSettingsRemoved,
        Self::DiscordLoginRefused,
        Self::DiscordRolesSynced,
        Self::LogsSettingsChanged,
        Self::ProfilerRecorded,
        Self::ClothingProjectCreated,
        Self::ClothingProjectTakenOver,
        Self::ClothingProjectEdited,
        Self::ClothingImported,
        Self::ClothingEditUndone,
        Self::ClothingEditRedone,
        Self::ClothingVersionRestored,
        Self::ClothingTrashRestored,
        Self::ClothingProjectDeleted,
        Self::ClothingProjectRestored,
        Self::ClothingDeployed,
        Self::ClothingDeployFailed,
        Self::ClothingRollBackAsked,
        Self::ClothingRolledBack,
        Self::ClothingSettingsChanged,
        Self::ClothingPruned,
        Self::ClothingExported,
        Self::ClothingBuilt,
        Self::ClothingStoreChecked,
        Self::ClothingPedSet,
        Self::ClothingPedClipsSet,
        Self::PlayerViewStarted,
        Self::PlayerViewEnded,
        Self::BackupRestoreStarted,
        Self::BackupRestoreFinished,
        Self::CrashNoteCreated,
        Self::CrashNoteEdited,
        Self::CrashNoteDeleted,
        Self::CrashFindingAdded,
        Self::CrashFindingDeleted,
        Self::CrashKnowledgeImported,
        Self::CrashKnowledgeExported,
        Self::LogsExported,
        Self::LogSearchSaved,
        Self::LogSearchDeleted,
        Self::ServerAdded,
        Self::ServerRenamed,
        Self::ServerRemoved,
        Self::ServersReordered,
        Self::NodeAdded,
        Self::NodePairingIssued,
        Self::NodePaired,
        Self::NodeRemoved,
        Self::NodeSignatureRefused,
        Self::HubPaired,
        Self::HubUnpaired,
        Self::HubSignatureRefused,
        Self::NodeSettingsChanged,
        Self::NodeUpdateRequested,
        Self::NodeUpdateRefused,
        Self::HubBansReceived,
        Self::TwoFactorEnabled,
        Self::TwoFactorDisabled,
        Self::TwoFactorReset,
        Self::RecoveryCodesRegenerated,
        Self::RecoveryCodeUsed,
        Self::TwoFactorRequirementChanged,
        Self::ReauthWindowChanged,
        Self::RecordingMade,
        Self::RecordingViewed,
        Self::RecordingKept,
        Self::RecordingDeleted,
        Self::RecordingMarkSet,
        Self::RecordingMarkRemoved,
        Self::RecordingsSettingsChanged,
    ];

    #[expect(clippy::too_many_lines, reason = "one arm per action, read best as one list")]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SetupCompleted => "setup_completed",
            Self::SetupLinkCreated => "setup_link_created",
            Self::LoginSucceeded => "login_succeeded",
            Self::LoginFailed => "login_failed",
            Self::Logout => "logout",
            Self::SessionRevoked => "session_revoked",
            Self::PasswordChanged => "password_changed",
            Self::LanguageChanged => "language_changed",
            Self::UserCreated => "user_created",
            Self::UserDeleted => "user_deleted",
            Self::UserPermissionsChanged => "user_permissions_changed",
            Self::UserPasswordReset => "user_password_reset",
            Self::UserUnlocked => "user_unlocked",
            Self::PermissionDenied => "permission_denied",
            Self::AuditExported => "audit_exported",
            Self::Reauthenticated => "reauthenticated",
            Self::LaunchSettingsChanged => "launch_settings_changed",
            Self::ServerStarted => "server_started",
            Self::ServerStopped => "server_stopped",
            Self::ServerRestarted => "server_restarted",
            Self::ServerStartExtended => "server_start_extended",
            Self::ServerStopHoldExpired => "server_stop_hold_expired",
            Self::ServerStopHoldSkipped => "server_stop_hold_skipped",
            Self::ServerCfgChanged => "server_cfg_changed",
            Self::ServerCfgRestored => "server_cfg_restored",
            Self::ServerCreated => "server_created",
            Self::ConsoleCommandSent => "console_command_sent",
            Self::ConsoleLogDownloaded => "console_log_downloaded",
            Self::ServerCrashLoop => "server_crash_loop",
            Self::ScheduleChanged => "schedule_changed",
            Self::ScheduledRestartSkipped => "scheduled_restart_skipped",
            Self::ScheduledRestartRestored => "scheduled_restart_restored",
            Self::ScheduledRestartDelayed => "scheduled_restart_delayed",
            Self::ScheduledRestartMissed => "scheduled_restart_missed",
            Self::OneOffRestartPlanned => "one_off_restart_planned",
            Self::OneOffRestartCancelled => "one_off_restart_cancelled",
            Self::BuildInstallStarted => "build_install_started",
            Self::BuildInstallCancelled => "build_install_cancelled",
            Self::BuildInstallFinished => "build_install_finished",
            Self::BuildSelected => "build_selected",
            Self::PendingBuildSet => "pending_build_set",
            Self::PendingBuildCancelled => "pending_build_cancelled",
            Self::PendingBuildApplied => "pending_build_applied",
            Self::PendingBuildDropped => "pending_build_dropped",
            Self::ProbationPassed => "probation_passed",
            Self::ProbationFailed => "probation_failed",
            Self::BuildRolledBack => "build_rolled_back",
            Self::BuildDeleted => "build_deleted",
            Self::ArtifactSettingsChanged => "artifact_settings_changed",
            Self::BuildArchived => "build_archived",
            Self::BuildArchivePruned => "build_archive_pruned",
            Self::ArchivedBuildRemoved => "archived_build_removed",
            Self::ArchivedBuildPinned => "archived_build_pinned",
            Self::BuildArchiveSettingsChanged => "build_archive_settings_changed",
            Self::ObserverStopped => "observer_stopped",
            Self::TreeProcessStarted => "tree_process_started",
            Self::HangSnapshotTaken => "hang_snapshot_taken",
            Self::CrashFileDownloaded => "crash_file_downloaded",
            Self::CrashFilesDeleted => "crash_files_deleted",
            Self::TreeRecordsFull => "tree_records_full",
            Self::FileSessionOpened => "file_session_opened",
            Self::FileSessionClosed => "file_session_closed",
            Self::FileLoginFailed => "file_login_failed",
            Self::FileWritten => "file_written",
            Self::FileDeleted => "file_deleted",
            Self::FolderCreated => "folder_created",
            Self::FolderRemoved => "folder_removed",
            Self::FileRenamed => "file_renamed",
            Self::FolderRenamed => "folder_renamed",
            Self::FileRefused => "file_refused",
            Self::FileRecordsFull => "file_records_full",
            Self::FileGroupCreated => "file_group_created",
            Self::FileGroupChanged => "file_group_changed",
            Self::FileGroupDeleted => "file_group_deleted",
            Self::FileAccessChanged => "file_access_changed",
            Self::ServiceAccessCreated => "service_access_created",
            Self::ServiceAccessChanged => "service_access_changed",
            Self::ServiceAccessDeleted => "service_access_deleted",
            Self::FileKeyAdded => "file_key_added",
            Self::FileKeyRemoved => "file_key_removed",
            Self::FileSessionDisconnected => "file_session_disconnected",
            Self::FileSettingsChanged => "file_settings_changed",
            Self::FileHostKeyCreated => "file_host_key_created",
            Self::PlayerForgotten => "player_forgotten",
            Self::PlayersImported => "players_imported",
            Self::PlayersRetentionChanged => "players_retention_changed",
            Self::PlayerDropsExported => "player_drops_exported",
            Self::PlayerBanned => "player_banned",
            Self::BanLifted => "ban_lifted",
            Self::BansImported => "bans_imported",
            Self::BanEdited => "ban_edited",
            Self::BansSettingsChanged => "bans_settings_changed",
            Self::MapImageChanged => "map_image_changed",
            Self::MapSettingsChanged => "map_settings_changed",
            Self::EntitiesDeleted => "entities_deleted",
            Self::EntitiesSettingsChanged => "entities_settings_changed",
            Self::DropRatesExported => "drop_rates_exported",
            Self::DropsRetentionChanged => "drops_retention_changed",
            Self::ChangeContentsViewed => "change_contents_viewed",
            Self::ChangeSettingsChanged => "change_settings_changed",
            Self::ChangeContentsPurged => "change_contents_purged",
            Self::ChangeVerifyRequested => "change_verify_requested",
            Self::ChangeCheckRequested => "change_check_requested",
            Self::ToolSettingsChanged => "tool_settings_changed",
            Self::ToolFilesChanged => "tool_files_changed",
            Self::ToolFilesRestored => "tool_files_restored",
            Self::ToolFixStaged => "tool_fix_staged",
            Self::ToolFixUnstaged => "tool_fix_unstaged",
            Self::FeatureChanged => "feature_changed",
            Self::SftpListenChanged => "sftp_listen_changed",
            Self::DebugHostKnown => "debug_host_known",
            Self::BackupSettingsChanged => "backup_settings_changed",
            Self::BackupDestinationCreated => "backup_destination_created",
            Self::BackupDestinationChanged => "backup_destination_changed",
            Self::BackupDestinationDeleted => "backup_destination_deleted",
            Self::BackupFinished => "backup_finished",
            Self::BackupCancelled => "backup_cancelled",
            Self::BackupDownloaded => "backup_downloaded",
            Self::BackupDeleted => "backup_deleted",
            Self::BackupsExpired => "backups_expired",
            Self::StatisticsLinkDismissed => "statistics_link_dismissed",
            Self::StatisticsLinkRestored => "statistics_link_restored",
            Self::ObserverUpdateStarted => "observer_update_started",
            Self::ObserverUpdateCancelled => "observer_update_cancelled",
            Self::ObserverUpdateFinished => "observer_update_finished",
            Self::ObserverUpdateSettingsChanged => "observer_update_settings_changed",
            Self::ObserverUpdateDeclined => "observer_update_declined",
            Self::ResourceStarted => "resource_started",
            Self::ResourceStopped => "resource_stopped",
            Self::ResourceRestarted => "resource_restarted",
            Self::ResourcesRescanned => "resources_rescanned",
            Self::PlayerKicked => "player_kicked",
            Self::EveryoneKicked => "everyone_kicked",
            Self::KickSettingsChanged => "kick_settings_changed",
            Self::AnnouncementSent => "announcement_sent",
            Self::DirectMessageSent => "direct_message_sent",
            Self::AllowlistRequestApproved => "allowlist_request_approved",
            Self::AllowlistRequestDenied => "allowlist_request_denied",
            Self::AllowlistRequestsDenied => "allowlist_requests_denied",
            Self::AllowlistLicenceApproved => "allowlist_licence_approved",
            Self::AllowlistApprovalRemoved => "allowlist_approval_removed",
            Self::AllowlistSettingsChanged => "allowlist_settings_changed",
            Self::MaintenanceStarted => "maintenance_started",
            Self::MaintenanceEnded => "maintenance_ended",
            Self::MaintenancePassAdded => "maintenance_pass_added",
            Self::MaintenancePassRemoved => "maintenance_pass_removed",
            Self::MaintenanceSettingsChanged => "maintenance_settings_changed",
            Self::RoleCreated => "role_created",
            Self::RoleChanged => "role_changed",
            Self::RoleDeleted => "role_deleted",
            Self::DiscordSettingsChanged => "discord_settings_changed",
            Self::DiscordSettingsRemoved => "discord_settings_removed",
            Self::DiscordLinksChanged => "discord_links_changed",
            Self::LivekitSettingsChanged => "livekit_settings_changed",
            Self::LivekitSettingsRemoved => "livekit_settings_removed",
            Self::DiscordLoginRefused => "discord_login_refused",
            Self::DiscordRolesSynced => "discord_roles_synced",
            Self::LogsSettingsChanged => "logs_settings_changed",
            Self::ProfilerRecorded => "profiler_recorded",
            Self::ClothingProjectCreated => "clothing_project_created",
            Self::ClothingProjectTakenOver => "clothing_project_taken_over",
            Self::ClothingProjectEdited => "clothing_project_edited",
            Self::ClothingImported => "clothing_imported",
            Self::ClothingEditUndone => "clothing_edit_undone",
            Self::ClothingEditRedone => "clothing_edit_redone",
            Self::ClothingVersionRestored => "clothing_version_restored",
            Self::ClothingTrashRestored => "clothing_trash_restored",
            Self::ClothingProjectDeleted => "clothing_project_deleted",
            Self::ClothingProjectRestored => "clothing_project_restored",
            Self::ClothingDeployed => "clothing_deployed",
            Self::ClothingDeployFailed => "clothing_deploy_failed",
            Self::ClothingRollBackAsked => "clothing_roll_back_asked",
            Self::ClothingRolledBack => "clothing_rolled_back",
            Self::ClothingSettingsChanged => "clothing_settings_changed",
            Self::ClothingPruned => "clothing_pruned",
            Self::ClothingExported => "clothing_exported",
            Self::ClothingBuilt => "clothing_built",
            Self::ClothingStoreChecked => "clothing_store_checked",
            Self::ClothingPedSet => "clothing_ped_set",
            Self::ClothingPedClipsSet => "clothing_ped_clips_set",
            Self::PlayerViewStarted => "player_view_started",
            Self::PlayerViewEnded => "player_view_ended",
            Self::BackupRestoreStarted => "backup_restore_started",
            Self::BackupRestoreFinished => "backup_restore_finished",
            Self::CrashNoteCreated => "crash_note_created",
            Self::CrashNoteEdited => "crash_note_edited",
            Self::CrashNoteDeleted => "crash_note_deleted",
            Self::CrashFindingAdded => "crash_finding_added",
            Self::CrashFindingDeleted => "crash_finding_deleted",
            Self::CrashKnowledgeImported => "crash_knowledge_imported",
            Self::CrashKnowledgeExported => "crash_knowledge_exported",
            Self::LogsExported => "logs_exported",
            Self::LogSearchSaved => "log_search_saved",
            Self::LogSearchDeleted => "log_search_deleted",
            Self::ServerAdded => "server_added",
            Self::ServerRenamed => "server_renamed",
            Self::ServerRemoved => "server_removed",
            Self::ServersReordered => "servers_reordered",
            Self::NodeAdded => "node_added",
            Self::NodePairingIssued => "node_pairing_issued",
            Self::NodePaired => "node_paired",
            Self::NodeRemoved => "node_removed",
            Self::NodeSignatureRefused => "node_signature_refused",
            Self::HubPaired => "hub_paired",
            Self::HubUnpaired => "hub_unpaired",
            Self::HubSignatureRefused => "hub_signature_refused",
            Self::NodeSettingsChanged => "node_settings_changed",
            Self::NodeUpdateRequested => "node_update_requested",
            Self::NodeUpdateRefused => "node_update_refused",
            Self::HubBansReceived => "hub_bans_received",
            Self::TwoFactorEnabled => "two_factor_enabled",
            Self::TwoFactorDisabled => "two_factor_disabled",
            Self::TwoFactorReset => "two_factor_reset",
            Self::RecoveryCodesRegenerated => "recovery_codes_regenerated",
            Self::RecoveryCodeUsed => "recovery_code_used",
            Self::TwoFactorRequirementChanged => "two_factor_requirement_changed",
            Self::ReauthWindowChanged => "reauth_window_changed",
            Self::RecordingMade => "recording_made",
            Self::RecordingViewed => "recording_viewed",
            Self::RecordingKept => "recording_kept",
            Self::RecordingDeleted => "recording_deleted",
            Self::RecordingMarkSet => "recording_mark_set",
            Self::RecordingMarkRemoved => "recording_mark_removed",
            Self::RecordingsSettingsChanged => "recordings_settings_changed",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|action| action.as_str() == name)
    }
}

/// Who acted: a signed-in user, someone at the host's own window, the command line, Observer
/// itself, an anonymous client such as a failed login, a pipeline's file access, or a user of
/// this Observer's hub.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ActorKind {
    User,
    Local,
    Cli,
    System,
    Anonymous,
    Service,
    /// A user of the hub this Observer paired with, through it.
    Hub,
}

impl ActorKind {
    pub const ALL: [Self; 7] = [
        Self::User,
        Self::Local,
        Self::Cli,
        Self::System,
        Self::Anonymous,
        Self::Service,
        Self::Hub,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Local => "local",
            Self::Cli => "cli",
            Self::System => "system",
            Self::Anonymous => "anonymous",
            Self::Service => "service",
            Self::Hub => "hub",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == name)
    }
}

/// Where the request to stop Observer came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum StopSource {
    /// Quit, in the status window on the host.
    Window,
    /// Ctrl+C or a closed console window, on the host.
    Console,
    /// A signal from a service manager or a closed terminal session.
    Signal,
    /// An install of a new release, which restarts Observer.
    Update,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Outcome {
    Success,
    Failure,
    /// Refused for lack of permission.
    Denied,
}

impl Outcome {
    pub const ALL: [Self; 3] = [Self::Success, Self::Failure, Self::Denied];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Failure => "failure",
            Self::Denied => "denied",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|outcome| outcome.as_str() == name)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AuditEntry {
    pub id: i64,
    #[ts(as = "String")]
    pub at: Timestamp,
    pub actor_kind: ActorKind,
    /// The user's id when the actor was a user, or the file access's id for a service. It outlives
    /// the account, unlike a foreign key.
    pub actor_id: Option<i64>,
    pub actor_name: Option<String>,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub action: AuditAction,
    pub target: Option<String>,
    pub outcome: Outcome,
    #[ts(type = "Record<string, unknown>")]
    pub details: Value,
    /// The id of the server the entry is about, as it was then; null for Observer itself and for
    /// the entries written before servers were told apart.
    pub server: Option<String>,
}

/// `GET /api/audit`: newest first.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct AuditPage {
    pub entries: Vec<AuditEntry>,
    /// The `before` of the next page, or null on the last one.
    pub next: Option<i64>,
}

/// The query of `GET /api/audit` and `GET /api/audit/export.csv`. `from` is inclusive, `to`
/// exclusive; `before` and `limit` only apply to the page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct AuditFilter {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<AuditAction>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcome: Option<Outcome>,
    /// The entries about this server only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>")]
    pub from: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>")]
    pub to: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_names_match_the_wire_names() {
        for action in AuditAction::ALL {
            assert_eq!(serde_json::to_value(action).unwrap(), action.as_str());
            assert_eq!(AuditAction::from_name(action.as_str()), Some(action));
        }
        for kind in ActorKind::ALL {
            assert_eq!(serde_json::to_value(kind).unwrap(), kind.as_str());
            assert_eq!(ActorKind::from_name(kind.as_str()), Some(kind));
        }
        for outcome in Outcome::ALL {
            assert_eq!(serde_json::to_value(outcome).unwrap(), outcome.as_str());
            assert_eq!(Outcome::from_name(outcome.as_str()), Some(outcome));
        }
        assert_eq!(AuditAction::from_name("user_renamed"), None);
    }
}
