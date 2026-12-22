//! The services that own Observer's rules: accounts and sessions, first-run setup, login
//! throttling, the audit log, how servers are launched, their supervision, their statistics,
//! their restart schedule, their FXServer builds, their diagnostics and the tools that repair
//! their resources. They know nothing of HTTP; the web layer and the command line both call them.

mod accounts;
mod admission;
mod artifacts;
mod audit;
mod backups;
mod bans;
mod build_archive;
mod changes;
mod clock;
pub mod clothing;
mod contract;
mod crash_knowledge;
mod debug;
mod diagnostics;
pub mod discord;
mod docs;
mod drops;
mod entities;
mod error;
mod features;
mod files;
mod host_file;
pub mod livekit;
mod logs;
mod map;
mod metrics;
mod moderation;
pub mod nodes;
mod own_paths;
mod passwords;
mod players;
mod recordings;
mod roles;
mod schedule;
mod secrets;
mod servers;
mod sessions;
mod setup;
mod statistics;
mod supervision;
#[cfg(test)]
mod tests;
mod throttle;
mod tickets;
mod tools;
mod two_factor;
pub mod updates;
mod users;
mod views;
mod watching;

pub use accounts::Accounts;
pub use admission::{Admission, AdmissionSetup, AdmissionTask};
pub use artifacts::{ArtifactTimings, Artifacts, ArtifactsSetup, ArtifactsTask, BuildCatalog, builds_root};
pub use audit::AuditLog;
pub use backups::{
    Backups, BackupsHook, BackupsSetup, BackupsTask, BackupsTimings, BeforeSpawn, Download, PRE_LAUNCH_LIMIT,
    TOOLS_LIMIT,
};
pub use bans::{Bans, BansSetup, BansTask};
pub use build_archive::{BuildArchive, BuildArchiveSetup, BuildArchiveTask};
pub use changes::{Changes, ChangesSetup, ChangesTask, ComparedTo, DiffOptions};
pub use clock::Clock;
pub use clothing::{Clothing, ClothingHook, ClothingSetup};
pub use contract::{ContractSetup, ContractTask, start as feed_bridge};
pub use crash_knowledge::CrashNotes;
pub use debug::{DebugCounts, DebugSetup, DebugTask};
pub use diagnostics::{Diagnostics, DiagnosticsSetup, DiagnosticsTask, MAX_DOWNLOAD};
pub use docs::integration_docs;
pub use drops::{DayRates, Drops, DropsSetup, DropsTask, LogQuery};
pub use entities::{Entities, EntitiesSetup, EntitiesTask};
pub use error::Error;
pub use features::{Features, FeaturesSetup, Switched};
pub use files::{
    CommitGate, Counts, FileChange, FileChangeKind, Files, FolderChange, Grant, Group, LiveSession, Login,
    Opened, OtherSite, Rate, Site, file_group,
};
pub use logs::{Followed, LogFollower, Logs, LogsSetup, LogsTask};
pub use map::{ImageKind, LiveMap, MapSetup, MapTask};
pub use metrics::{DatabaseFiles, Metrics, MetricsSetup, Sampling, Sources};
pub use moderation::{Moderation, ModerationSetup};
pub use own_paths::{OwnPaths, paths_inside};
pub use passwords::PasswordCost;
pub use players::{BansToImport, Players, PlayersSetup, PlayersTask};
pub use recordings::{Recordings, RecordingsSetup};
pub use schedule::{Schedule, ScheduleSetup, ScheduleTask, ScheduleTimings};
pub use servers::Servers;
pub use sessions::{Caller, Client, SignedIn};
pub use setup::SetupToken;
pub use statistics::Statistics;
pub use supervision::{
    ConsoleLines, LinesMissed, OtherServers, ReplacedRestart, Running, ServerPlace, Setup, Supervision,
};
pub use tools::{ReportError, RunResult, Target, Tools, ToolsHook, ToolsSetup, outcome_text, report};
#[cfg(any(test, feature = "test-support"))]
pub use two_factor::code_at as two_factor_code;
pub use updates::{Takeover, Updates, UpdatesSetup, UpdatesTask};
pub use views::{Viewer, Views, ViewsSetup};
pub use watching::Watching;
