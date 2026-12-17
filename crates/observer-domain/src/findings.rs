//! What Observer reads in FXServer's console that points at a fault: a script error, a resource
//! that does not start, a setting FXServer refused. Each rule names a kind of line; a finding is
//! one rule's lines for one resource and one subject, counted over the start that runs.

use jiff::Timestamp;
use serde::Serialize;
use ts_rs::TS;

/// A kind of line Observer recognises, each from a line seen on a real server or written in
/// FXServer's sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ConsoleRule {
    /// A Lua error at a file and line of a resource.
    ScriptError,
    /// A script a resource lists that FXServer could not read or load.
    ScriptLoad,
    /// FXServer could not start a resource.
    ResourceStartFailed,
    /// A command names a resource FXServer does not know.
    ResourceNotFound,
    /// A resource registers a command another one already did.
    CommandTaken,
    /// A file a manifest lists as a script, which no runtime reads.
    NoRuntime,
    /// A replicated state bag key or value past FXServer's limits.
    StateBagTooLarge,
    /// A native that does nothing any more.
    DeprecatedNative,
    /// A native given an argument of the wrong type.
    NativeArgument,
    /// A resource streams from `stream/`, which FiveM Enhanced replaces by `stream_enhanced/`.
    StreamFolder,
    /// A data file a manifest names, which the resource does not hold.
    DataFileMissing,
    /// A pool the cfg asks to grow, which FXServer refuses.
    PoolSize,
    /// A line of the cfg FXServer could not run.
    ConfigCommand,
    /// Cfx.re's server list could not reach the server.
    ListingUnreachable,
    /// The cfg sets no licence key.
    LicenseMissing,
    /// An alert rule of the log channels matched lines of a resource, in a channel: not a line of the
    /// console, and never its text.
    LogAlert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FindingSeverity {
    /// Something does not work.
    Error,
    /// Something works less well than it should, or will stop working.
    Warning,
    /// Worth a look when there is time.
    Notice,
}

impl ConsoleRule {
    pub const ALL: [Self; 16] = [
        Self::ScriptError,
        Self::ScriptLoad,
        Self::ResourceStartFailed,
        Self::ResourceNotFound,
        Self::CommandTaken,
        Self::NoRuntime,
        Self::StateBagTooLarge,
        Self::DeprecatedNative,
        Self::NativeArgument,
        Self::StreamFolder,
        Self::DataFileMissing,
        Self::PoolSize,
        Self::ConfigCommand,
        Self::ListingUnreachable,
        Self::LicenseMissing,
        Self::LogAlert,
    ];

    pub const fn severity(self) -> FindingSeverity {
        match self {
            Self::ScriptError
            | Self::ScriptLoad
            | Self::ResourceStartFailed
            | Self::ResourceNotFound
            | Self::ListingUnreachable
            | Self::LicenseMissing => FindingSeverity::Error,
            Self::CommandTaken
            | Self::NoRuntime
            | Self::StateBagTooLarge
            | Self::DataFileMissing
            | Self::PoolSize
            | Self::ConfigCommand
            | Self::LogAlert => FindingSeverity::Warning,
            Self::DeprecatedNative | Self::NativeArgument | Self::StreamFolder => FindingSeverity::Notice,
        }
    }
}

/// One rule's lines for one resource and one subject, over the start that runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConsoleFinding {
    pub rule: ConsoleRule,
    pub severity: FindingSeverity,
    /// The resource the line names or was printed for; null when it names none.
    pub resource: Option<String>,
    /// What the rule is about: a file and line, a command, a native, a pool, a cfg line.
    pub subject: Option<String>,
    /// What FXServer said of it: the error, the type expected.
    pub detail: Option<String>,
    pub count: u64,
    #[ts(as = "String")]
    pub first_at: Timestamp,
    #[ts(as = "String")]
    pub last_at: Timestamp,
    /// The last such line, as the console shows it.
    pub line: String,
}

/// The findings of one resource, by severity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FindingResource {
    pub resource: String,
    pub errors: u32,
    pub warnings: u32,
    pub notices: u32,
}

/// `GET /api/servers/default/console/findings`: what the console of the latest start showed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConsoleFindings {
    /// The start they are of; 0 before the first.
    pub generation: u32,
    /// Errors first, then by count.
    pub findings: Vec<ConsoleFinding>,
    /// The resources with findings, the most errors first.
    pub resources: Vec<FindingResource>,
    /// More findings came than are kept.
    pub truncated: bool,
}
