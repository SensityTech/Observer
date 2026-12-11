//! Observer's optional features: what each one runs and reaches while it is on, and the view of
//! their switches. Supervision, the console and its logs, accounts, the audit log, the restart
//! schedule and FXServer's builds are always there; any of these can be turned off, and then none
//! of its code runs: no port, no task, no route.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::live::Topic;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Feature {
    /// File access over SFTP, on the address the owner gives in the panel or `observer.toml` pins.
    Sftp,
    /// What changed in the server folder from one start of FXServer to the next.
    Changes,
    /// The server tools, such as the duplicate archetypes fix, run by hand or at every start.
    Tools,
    /// The processes, connections, crashes and hangs of FXServer's tree.
    Diagnostics,
    /// The statistics: a sample every five seconds, and the charts drawn from them.
    Metrics,
    /// Players' sessions, play time and identifiers.
    Players,
    /// The statistics of player drops, drawn from the players' sessions.
    Drops,
    /// Checks GitHub for a newer release of Observer, which the owner installs from the panel.
    Updates,
    /// What the server's resources send and receive, counted by the resources themselves: events,
    /// state bag writes and outgoing HTTP requests. Off until the owner turns it on, since it adds
    /// two lines to the build's Lua scheduler.
    Debug,
    /// The server's vehicles, peds and objects, listed while a panel looks at them, found on the
    /// live map, and deleted on request.
    Entities,
    /// The log channels: what the server's resources write through the bridge and what Observer
    /// writes itself, kept, followed live and searched.
    Logs,
    /// Clothing projects for the freemode peds: built after every change into a resource of the
    /// server folder, which goes in place before the next start of FXServer.
    Clothing,
    /// A live view of a player's game, which the staff open from the panel: a resource of
    /// Observer's in every start has the watched player's game encode its view and upload it to
    /// FXServer, which Observer relays. Off until the owner turns it on: it records players'
    /// screens.
    Views,
    /// Puts a backup of the game database back from the Backups page, while FXServer is stopped,
    /// after a backup of the database as it is. Off until the owner turns it on, since it writes
    /// over every table the backup holds.
    Restore,
    /// What the staff found out about crash signatures, kept here and shared as a file with other
    /// servers. Off until the owner turns it on: it shows text the staff and other communities
    /// wrote. Runs no task; its entries live in Observer's state, and which crashes they explain
    /// is read from the drops while those run.
    CrashKnowledge,
    /// More than one game server in this Observer, each with its folder, its FXServer and its
    /// records. Off until the owner turns it on: off, the default server alone runs.
    Servers,
    /// The servers of other Observers, the nodes, in this panel: they connect to a port of their
    /// own, which `[hub]` in `observer.toml` names, and run what the panel asks of them. Off until
    /// the owner turns it on.
    Hub,
    /// Lets the hub this Observer paired with use its servers' API, over a link this Observer
    /// opens itself. Off until the owner turns it on.
    Node,
    /// The deaths of the players the staff mark: their game keeps the last minutes of their view,
    /// and a death where one of them is the victim or the killer leaves a recording of it. Off
    /// until the owner turns it on: it records players' screens.
    Recordings,
}

/// When a change of a switch takes effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Applies {
    Now,
    /// Its routes at once, its work from the next start of FXServer, which is when it runs.
    NextServerStart,
    /// At the next start of Observer, which also restarts FXServer.
    ObserverRestart,
}

/// Why a feature does not run although the owner left it on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FeatureHold {
    /// `observer.toml` turns it off, which the panel cannot undo.
    Host,
    /// It needs a setting nobody gave: the address SFTP listens on.
    NotConfigured,
    /// Its port did not open: another program holds it, or the host refuses the address.
    PortRefused,
    /// It works on what a feature in `requires` collects, which does not run.
    Requires,
}

/// What a feature does in the background, for the panel to name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FeatureTask {
    /// Accepts SFTP connections on its port.
    SftpServer,
    /// Audits closed windows of failed SFTP logins.
    SftpUpkeep,
    /// Removes the temporary uploads a crash left in the server folder.
    UploadsSweep,
    /// Lists and hashes the server folder; a check does it on request too.
    Snapshots,
    /// The retention and the budget of the stored texts.
    ChangesUpkeep,
    /// What the tools' settings ask for before a start: a report or a fix.
    ToolsAtStart,
    /// While a fix of the tools is still applied: puts back what it took out once the copy it
    /// kept is gone.
    ToolsHeal,
    /// The processes FXServer's tree starts and ends.
    ProcessRecords,
    /// Where the tree's processes connect and listen.
    Connections,
    /// Reads the dumps of a crash.
    CrashAnalysis,
    /// Writes a dump of a hung server before it is killed.
    HangSnapshot,
    /// The retention of the records.
    DiagnosticsUpkeep,
    /// The process, host and FXServer measures.
    Sampler,
    /// Rolls the samples up and applies their retention.
    MetricsUpkeep,
    /// Players' sessions from the bridge and `/players.json`, and their retention.
    PlayersFollower,
    /// The drop statistics, from the sessions that ended.
    DropsWorker,
    /// Asks GitHub for the newest release of Observer.
    UpdateCheck,
    /// After an install, settles whether the new version started, or puts the previous one back.
    UpdateProbation,
    /// The two lines in the build's Lua scheduler: put in while Debug is on, taken out while it
    /// is off.
    HookLines,
    /// Reads and totals what the resources count.
    HookCounts,
    /// Has the server list its entities while a panel looks at them, and keeps the list in
    /// memory until nobody does.
    EntityList,
    /// Writes the lines of the channels as they come, and sends them to the panels that follow.
    LogWriter,
    /// The retention of the lines.
    LogsUpkeep,
    /// Builds each clothing project's latest version and prepares it beside the server's resource.
    ClothingBuilds,
    /// Puts the prepared builds in place before a spawn, and follows whether FXServer starts them.
    ClothingDeploy,
    /// Writes the view's resource into the build, under a name drawn for each start.
    ViewResource,
    /// Accepts the nodes' connections on the hub's own port.
    NodesPort,
    /// Keeps the link to the hub open, and opens it again when it drops.
    HubLink,
    /// While someone watches a player, asks FXServer for what the player's game uploaded and
    /// sends it to the panels that watch.
    ViewRelay,
    /// While a marked player plays, has their game keep its view, and keeps what a death sends.
    RecordingBuffers,
}

/// When a task of a feature runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum Cadence {
    Every {
        seconds: u32,
    },
    /// All along, waiting for what comes: a connection, an event of the server.
    Continuous,
    ObserverStart,
    /// At every start of FXServer.
    ServerStart,
    /// After a crash of FXServer.
    Crash,
    /// When FXServer hangs.
    Hang,
}

/// A task of a feature and when it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FeatureTaskRun {
    pub task: FeatureTask,
    pub cadence: Cadence,
}

/// What a feature does with the server folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ServerFolder {
    Untouched,
    Reads,
    Writes,
}

impl Feature {
    pub const ALL: [Self; 19] = [
        Self::Sftp,
        Self::Changes,
        Self::Tools,
        Self::Diagnostics,
        Self::Metrics,
        Self::Players,
        Self::Drops,
        Self::Updates,
        Self::Debug,
        Self::Entities,
        Self::Logs,
        Self::Clothing,
        Self::Views,
        Self::Restore,
        Self::CrashKnowledge,
        Self::Servers,
        Self::Hub,
        Self::Node,
        Self::Recordings,
    ];

    /// The name on the wire, in the store and in `observer.toml`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sftp => "sftp",
            Self::Changes => "changes",
            Self::Tools => "tools",
            Self::Diagnostics => "diagnostics",
            Self::Metrics => "metrics",
            Self::Players => "players",
            Self::Drops => "drops",
            Self::Updates => "updates",
            Self::Debug => "debug",
            Self::Entities => "entities",
            Self::Logs => "logs",
            Self::Clothing => "clothing",
            Self::Views => "views",
            Self::Restore => "restore",
            Self::CrashKnowledge => "crashKnowledge",
            Self::Servers => "servers",
            Self::Hub => "hub",
            Self::Node => "node",
            Self::Recordings => "recordings",
        }
    }

    /// Whether it is on until the owner says otherwise. Debug waits to be asked for, since it
    /// changes a file of the build, and so do the player views, which record players' screens,
    /// the restores, which write over the game database, the crash knowledge, since it shows what
    /// others wrote, the servers, while running several is new, the hub and the node, which let
    /// another host run this one's servers, and the recordings, which keep players' screens.
    pub const fn on_by_default(self) -> bool {
        !matches!(
            self,
            Self::Debug
                | Self::Views
                | Self::Restore
                | Self::CrashKnowledge
                | Self::Servers
                | Self::Hub
                | Self::Node
                | Self::Recordings
        )
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|feature| feature.as_str() == name)
    }

    /// The features whose records this one works on, which must run for this one to: the drops
    /// are drawn from the players' sessions and from the runs the statistics record.
    pub const fn requires(self) -> &'static [Self] {
        match self {
            Self::Drops => &[Self::Players, Self::Metrics],
            // A view is of a connected player, whom the players' sessions name and see leave.
            Self::Views => &[Self::Players],
            // The view's resource keeps the marked players' views.
            Self::Recordings => &[Self::Views],
            _ => &[],
        }
    }

    /// When turning it on takes effect. SFTP's port opens and closes while Observer runs, restores
    /// run on request only and the servers start as they are added; the tools' hook reads the
    /// switch before every start; the others follow FXServer from Observer's start.
    pub const fn turn_on(self) -> Applies {
        match self {
            // The crash knowledge runs nothing: its routes are all it has.
            Self::Sftp | Self::Restore | Self::CrashKnowledge | Self::Servers => Applies::Now,
            Self::Tools | Self::Debug | Self::Views | Self::Recordings => Applies::NextServerStart,
            _ => Applies::ObserverRestart,
        }
    }

    /// When turning it off takes effect: at once, but for the servers, which keep running until
    /// Observer starts again rather than stop under their players.
    pub const fn turn_off(self) -> Applies {
        match self {
            Self::Servers => Applies::ObserverRestart,
            _ => Applies::Now,
        }
    }

    pub const fn tasks(self) -> &'static [FeatureTaskRun] {
        use Cadence as C;
        use FeatureTask as T;
        const fn run(task: FeatureTask, cadence: Cadence) -> FeatureTaskRun {
            FeatureTaskRun { task, cadence }
        }
        const HOURLY: Cadence = C::Every { seconds: 3600 };
        const EACH_MINUTE: Cadence = C::Every { seconds: 60 };
        const SFTP: &[FeatureTaskRun] = &[
            run(T::SftpServer, C::Continuous),
            run(T::SftpUpkeep, EACH_MINUTE),
            run(T::UploadsSweep, C::ObserverStart),
        ];
        const CHANGES: &[FeatureTaskRun] =
            &[run(T::Snapshots, C::ServerStart), run(T::ChangesUpkeep, HOURLY)];
        const TOOLS: &[FeatureTaskRun] = &[
            run(T::ToolsAtStart, C::ServerStart),
            run(T::ToolsHeal, C::ServerStart),
        ];
        const DIAGNOSTICS: &[FeatureTaskRun] = &[
            run(T::ProcessRecords, C::Continuous),
            run(T::Connections, C::Every { seconds: 2 }),
            run(T::CrashAnalysis, C::Crash),
            run(T::HangSnapshot, C::Hang),
            run(T::DiagnosticsUpkeep, HOURLY),
        ];
        const METRICS: &[FeatureTaskRun] = &[
            run(T::Sampler, C::Every { seconds: 5 }),
            run(T::MetricsUpkeep, EACH_MINUTE),
        ];
        const PLAYERS: &[FeatureTaskRun] = &[run(T::PlayersFollower, C::Continuous)];
        const DROPS: &[FeatureTaskRun] = &[run(T::DropsWorker, EACH_MINUTE)];
        const UPDATES: &[FeatureTaskRun] = &[
            run(T::UpdateCheck, C::Every { seconds: 6 * 3600 }),
            run(T::UpdateProbation, C::ObserverStart),
        ];
        const DEBUG: &[FeatureTaskRun] = &[
            run(T::HookLines, C::ServerStart),
            run(T::HookCounts, C::Continuous),
        ];
        const ENTITIES: &[FeatureTaskRun] = &[run(T::EntityList, C::Continuous)];
        const LOGS: &[FeatureTaskRun] = &[run(T::LogWriter, C::Continuous), run(T::LogsUpkeep, HOURLY)];
        const CLOTHING: &[FeatureTaskRun] = &[
            run(T::ClothingBuilds, C::Continuous),
            run(T::ClothingDeploy, C::ServerStart),
        ];
        const VIEWS: &[FeatureTaskRun] = &[
            run(T::ViewResource, C::ServerStart),
            run(T::ViewRelay, C::Continuous),
        ];
        const RECORDINGS: &[FeatureTaskRun] = &[run(T::RecordingBuffers, C::Continuous)];
        const HUB: &[FeatureTaskRun] = &[run(T::NodesPort, C::Continuous)];
        const NODE: &[FeatureTaskRun] = &[run(T::HubLink, C::Continuous)];
        match self {
            Self::Sftp => SFTP,
            Self::Changes => CHANGES,
            Self::Tools => TOOLS,
            Self::Diagnostics => DIAGNOSTICS,
            Self::Metrics => METRICS,
            Self::Players => PLAYERS,
            Self::Drops => DROPS,
            Self::Updates => UPDATES,
            Self::Debug => DEBUG,
            Self::Entities => ENTITIES,
            Self::Logs => LOGS,
            Self::Clothing => CLOTHING,
            Self::Views => VIEWS,
            Self::Recordings => RECORDINGS,
            Self::Hub => HUB,
            Self::Node => NODE,
            Self::Restore | Self::CrashKnowledge | Self::Servers => &[],
        }
    }

    /// What goes on while the feature is off, and only while it has something to finish.
    pub const fn while_off(self) -> &'static [FeatureTaskRun] {
        match self {
            // Failed logins SFTP counted still reach the audit log, and the uploads a crash cut
            // short still leave the server folder.
            Self::Sftp => &[
                FeatureTaskRun {
                    task: FeatureTask::SftpUpkeep,
                    cadence: Cadence::Every { seconds: 60 },
                },
                FeatureTaskRun {
                    task: FeatureTask::UploadsSweep,
                    cadence: Cadence::ObserverStart,
                },
            ],
            // A fix took entries out of a file because another copy kept them; once that copy
            // is gone, the entries must come back or the game misses them.
            Self::Tools => &[FeatureTaskRun {
                task: FeatureTask::ToolsHeal,
                cadence: Cadence::ServerStart,
            }],
            // An install restarted Observer: the new version is kept or the previous one put back
            // whatever the switch says since.
            Self::Updates => &[FeatureTaskRun {
                task: FeatureTask::UpdateProbation,
                cadence: Cadence::ObserverStart,
            }],
            // The two lines a start put into the scheduler come out at the next one.
            Self::Debug => &[FeatureTaskRun {
                task: FeatureTask::HookLines,
                cadence: Cadence::ServerStart,
            }],
            _ => &[],
        }
    }

    /// The files and folders it keeps, under Observer's data folder.
    pub const fn files(self) -> &'static [&'static str] {
        match self {
            Self::Sftp
            | Self::Debug
            | Self::Entities
            | Self::Views
            | Self::Restore
            | Self::CrashKnowledge => &[],
            Self::Changes => &["changes.sqlite3"],
            Self::Tools => &["tools/backups"],
            Self::Diagnostics => &["crashes"],
            Self::Metrics | Self::Players | Self::Drops => &["metrics.sqlite3"],
            Self::Updates => &["updates"],
            Self::Logs => &["logs.sqlite3"],
            Self::Clothing => &["clothing"],
            Self::Servers => &["servers"],
            Self::Hub => &["hub"],
            Self::Node => &["node"],
            Self::Recordings => &["recordings"],
        }
    }

    pub const fn server_folder(self) -> ServerFolder {
        match self {
            Self::Sftp | Self::Tools | Self::Clothing => ServerFolder::Writes,
            Self::Changes => ServerFolder::Reads,
            Self::Servers
            | Self::Hub
            | Self::Node
            | Self::Diagnostics
            | Self::Metrics
            | Self::Players
            | Self::Drops
            | Self::Updates
            | Self::Debug
            | Self::Entities
            | Self::Logs
            | Self::Views
            | Self::Restore
            | Self::CrashKnowledge
            | Self::Recordings => ServerFolder::Untouched,
        }
    }

    /// The API paths it answers, relative to `/api`: each route under one of them is its.
    pub const fn routes(self) -> &'static [&'static str] {
        match self {
            Self::Sftp => &["/files", "/account/files", "/servers/{server}/files"],
            Self::Changes => &["/servers/{server}/changes"],
            Self::Tools => &["/servers/{server}/tools"],
            Self::Diagnostics => &["/servers/{server}/crashes"],
            Self::Metrics => &["/servers/{server}/metrics"],
            Self::Players => &["/servers/{server}/players"],
            Self::Drops => &["/servers/{server}/drops"],
            Self::Updates => &["/updates"],
            Self::Debug => &["/servers/{server}/debug"],
            Self::Entities => &["/servers/{server}/entities"],
            Self::Logs => &["/servers/{server}/logs"],
            Self::Clothing => &["/servers/{server}/clothing"],
            Self::Views => &["/servers/{server}/views"],
            Self::Restore => &["/servers/{server}/backups/restore"],
            Self::CrashKnowledge => &["/servers/{server}/crash-knowledge"],
            Self::Servers => &["/settings/servers"],
            Self::Hub => &["/nodes", "/audit/nodes"],
            Self::Node => &["/settings/node"],
            Self::Recordings => &["/servers/{server}/recordings"],
        }
    }

    /// Routes under its paths that answer while it is off, by method and path: to say so without
    /// an error, and for SFTP to revoke a leaked key, which opens no port and runs no task.
    pub const fn open_routes(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Debug => &[("GET", "/servers/{server}/debug/status")],
            Self::Sftp => &[
                ("GET", "/account/files"),
                ("DELETE", "/account/files/keys/{id}"),
                ("GET", "/files/accesses"),
                ("DELETE", "/files/services/{id}"),
                ("DELETE", "/files/services/{id}/key"),
            ],
            Self::Views => &[("GET", "/servers/{server}/views/status")],
            _ => &[],
        }
    }

    pub const fn topics(self) -> &'static [Topic] {
        match self {
            Self::Changes => &[Topic::ServerChanges],
            Self::Diagnostics => &[Topic::ServerDiagnostics, Topic::ServerAlerts],
            Self::Metrics => &[Topic::MetricsLive],
            Self::Players => &[Topic::ServerMap],
            Self::Entities => &[Topic::ServerEntities],
            Self::Logs => &[
                Topic::ServerLogs,
                Topic::ServerLogsPrivate,
                Topic::ServerLogAlerts,
            ],
            Self::Clothing => &[Topic::ServerClothing],
            Self::Hub => &[Topic::Nodes],
            Self::Recordings => &[Topic::ServerRecordings],
            Self::Sftp
            | Self::Tools
            | Self::Drops
            | Self::Updates
            | Self::Debug
            | Self::Views
            | Self::Restore
            | Self::CrashKnowledge
            | Self::Servers
            | Self::Node => &[],
        }
    }

    /// The feature an API route belongs to, from its method and its path relative to `/api`.
    pub fn of_route(method: &str, path: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|feature| {
            !feature.open_routes().contains(&(method, path))
                && feature.routes().iter().any(|prefix| {
                    path.strip_prefix(prefix)
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
                })
        })
    }

    pub fn of_topic(topic: Topic) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|feature| feature.topics().contains(&topic))
    }
}

/// `GET /api/features`, and the answer to a change: every feature, in a fixed order.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct FeatureList {
    pub features: Vec<FeatureView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FeatureView {
    pub feature: Feature,
    /// The owner's choice, or the default when they never made one: on.
    pub enabled: bool,
    /// Whether it runs in this Observer now: turning it off stops it at once.
    pub running: bool,
    pub held: Option<FeatureHold>,
    pub requires: Vec<Feature>,
    /// When turning it on takes effect.
    pub turn_on: Applies,
    pub turn_off: Applies,
    /// When the owner last turned it on or off.
    pub changed_at: Option<Timestamp>,
    pub reach: FeatureReach,
}

/// What a feature opens and runs while it is on.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FeatureReach {
    /// The addresses it listens on.
    pub listens: Vec<String>,
    pub tasks: Vec<FeatureTaskRun>,
    pub while_off: Vec<FeatureTaskRun>,
    pub files: Vec<FeatureFile>,
    pub server_folder: ServerFolder,
    /// API path prefixes, relative to `/api`.
    pub routes: Vec<String>,
    pub topics: Vec<Topic>,
}

/// A file or a folder a feature keeps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FeatureFile {
    /// Under Observer's data folder, with `/` between folders.
    pub path: String,
    /// What it holds on disk, its journal included; `None` when it is not there yet.
    pub bytes: Option<u64>,
}

impl FeatureReach {
    /// What `feature` reaches, with the size on disk `size` gives each of its files.
    pub fn of(feature: Feature, listens: Vec<String>, size: impl Fn(&str) -> Option<u64>) -> Self {
        Self {
            listens,
            tasks: feature.tasks().to_vec(),
            while_off: feature.while_off().to_vec(),
            files: feature
                .files()
                .iter()
                .map(|&path| FeatureFile {
                    path: path.to_owned(),
                    bytes: size(path),
                })
                .collect(),
            server_folder: feature.server_folder(),
            routes: feature.routes().iter().map(|&route| route.to_owned()).collect(),
            topics: feature.topics().to_vec(),
        }
    }
}

/// `PUT /api/features/{feature}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct FeatureSwitch {
    pub enabled: bool,
}

/// `GET /api/settings/sftp`, and the answer to a change: where SFTP listens, and who says so.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SftpListen {
    /// The address in force, such as `0.0.0.0:40126`; `None` until someone gives one.
    pub listen: Option<String>,
    /// Whether `observer.toml` names it, which the panel cannot change.
    pub pinned: bool,
    /// Whether the port is open on that address now.
    pub open: bool,
    /// The fingerprint of the host key a client is shown on the open port.
    pub fingerprint: Option<String>,
    /// Why the port did not open, in the host's words.
    pub refused: Option<String>,
}

/// `PUT /api/settings/sftp`. No address closes the port and forgets the one there was.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SftpListenChange {
    pub listen: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_names_match_the_wire_names() {
        for feature in Feature::ALL {
            let wire = serde_json::to_value(feature).unwrap();
            assert_eq!(wire, feature.as_str());
            assert_eq!(Feature::from_name(feature.as_str()), Some(feature));
        }
    }

    #[test]
    fn a_route_belongs_to_the_feature_whose_prefix_it_extends_by_whole_segments() {
        assert_eq!(
            Feature::of_route("GET", "/servers/{server}/tools"),
            Some(Feature::Tools)
        );
        assert_eq!(
            Feature::of_route("GET", "/servers/{server}/tools/duplicate-archetypes/fix"),
            Some(Feature::Tools)
        );
        assert_eq!(
            Feature::of_route("GET", "/account/files/keys/{id}"),
            Some(Feature::Sftp)
        );
        assert_eq!(
            Feature::of_route("GET", "/servers/{server}/drops/log.csv"),
            Some(Feature::Drops)
        );
        assert_eq!(Feature::of_route("GET", "/servers/{server}/toolsets"), None);
        assert_eq!(
            Feature::of_route("GET", "/servers/{server}/debug/threads"),
            Some(Feature::Debug)
        );
        assert_eq!(
            Feature::of_route("GET", "/servers/{server}/debug/status"),
            None,
            "it says Debug is off"
        );
        assert_eq!(
            Feature::of_route("GET", "/servers/{server}/views/status"),
            None,
            "it says the views are off"
        );
        assert_eq!(
            Feature::of_route("GET", "/servers/{server}/views/{id}"),
            Some(Feature::Views)
        );
        assert_eq!(Feature::of_route("GET", "/account/sessions"), None);
        assert_eq!(Feature::of_route("GET", "/servers/{server}/launch"), None);
        assert_eq!(
            Feature::of_route("GET", "/servers/{server}/backups/restore"),
            Some(Feature::Restore)
        );
        assert_eq!(Feature::of_route("GET", "/servers/{server}/backups/runs"), None);
    }

    #[test]
    fn while_sftp_is_off_a_key_is_still_revoked_and_nothing_else_answers() {
        for (method, path) in [
            ("GET", "/account/files"),
            ("DELETE", "/account/files/keys/{id}"),
            ("GET", "/files/accesses"),
            ("DELETE", "/files/services/{id}"),
            ("DELETE", "/files/services/{id}/key"),
        ] {
            assert_eq!(Feature::of_route(method, path), None, "{method} {path}");
        }
        for (method, path) in [
            ("POST", "/account/files/keys"),
            ("PATCH", "/files/services/{id}"),
            ("POST", "/files/services/{id}/key"),
            ("GET", "/files/sessions"),
            ("DELETE", "/files/sessions/{id}"),
            ("PUT", "/files/settings"),
        ] {
            assert_eq!(
                Feature::of_route(method, path),
                Some(Feature::Sftp),
                "{method} {path}"
            );
        }
    }

    #[test]
    fn every_topic_belongs_to_one_feature_at_most_and_core_topics_to_none() {
        for topic in Topic::ALL {
            let owners = Feature::ALL
                .into_iter()
                .filter(|feature| feature.topics().contains(&topic))
                .count();
            assert!(owners <= 1, "{topic:?}");
        }
        for core in [Topic::Status, Topic::Audit, Topic::ServerStatus, Topic::Console] {
            assert_eq!(Feature::of_topic(core), None);
        }
    }

    #[test]
    fn a_feature_requires_only_earlier_ones_that_require_nothing() {
        for (position, feature) in Feature::ALL.into_iter().enumerate() {
            for required in feature.requires() {
                assert!(Feature::ALL[..position].contains(required), "{feature:?}");
                assert_eq!(required.requires(), &[], "{feature:?}");
            }
        }
    }
}
