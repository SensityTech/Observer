//! The report on moving a server to FiveM for GTAV Enhanced: what in its folder and its cfg will
//! not work as is on cfx-server, resource by resource, and what to do about it. The report only
//! reads; each rule cites where it comes from, Cfx.re's page « What's Changed in FiveM for GTAV
//! Enhanced » or a measure on a real cfx-server, and the panel links it.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::edition::Edition;

/// The most findings a report lists: its counts still cover them all.
pub const MAX_FINDINGS: usize = 5000;
/// The most notes a report keeps.
pub const MAX_NOTES: usize = 100;

/// How much a finding stands in the way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReadinessSeverity {
    /// Does not work on Enhanced: change it before switching.
    Blocking,
    /// Works for now or has a replacement, and has to be converted or migrated.
    Convert,
    /// May behave differently on Enhanced: look at it before switching.
    Check,
}

/// What a finding is about. Each rule has its source; the panel words it and links it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReadinessRule {
    /// A `stream/` folder with no `stream_enhanced/` beside it: Gen8 assets, to convert with
    /// Alchemist.
    StreamFolder,
    /// A `.fxap` at the resource's root: the asset escrow is not implemented on Enhanced yet. Its
    /// scripts are encrypted, so the other rules see nothing of them.
    Escrowed,
    /// A `.net.dll` script, which the Mono runtime loads: Mono is replaced by .NET.
    CsharpScript,
    /// A script calls `RegisterResourceBuildTaskFactory`: resources can no longer be builders.
    Builder,
    /// A resource built by `yarn` or `webpack` (a dependency on either, or `webpack_config`):
    /// cfx-server ships neither.
    NeedsBuilder,
    /// A server-side script stores values in the key-value database, whose files must be migrated.
    KvpScript,
    /// A script calls a Mumble native: Mumble is deprecated for the new voice system.
    MumbleNative,
    /// A script registers NUI callbacks: strict mode is on by default, only the resource's own NUI
    /// may call them.
    NuiCallbacks,
    /// A UI calls another resource's NUI callback, which strict mode refuses on Enhanced.
    NuiOtherResource,
    /// A script calls a native cfx-server says is deprecated and has no effect.
    DeprecatedNative,
    /// An audio `data_file` that cfx-server reported missing where FXServer loads it.
    AudioDataFile,
    /// The server's key-value database, in `db/`, to migrate with `kvdb-migrator`.
    KvpDatabase,
    /// `onesync` set to a mode other than big (`on`), in the cfg or in Observer's launch settings.
    OnesyncMode,
    /// More than one `endpoint_add_tcp` or `endpoint_add_udp`: one endpoint each on Enhanced.
    Endpoints,
    /// A convar Enhanced removed (`sv_netHttp2`, `onesync_automaticResend`).
    RemovedConvar,
    /// A convar kept for compatibility that has no effect.
    NoEffectConvar,
    /// A convar with a replacement on Enhanced (`sv_useAccurateSends`, `sv_protectServerEntities`).
    ReplacedConvar,
    /// `moo 31337`, which `sv_devMode true` replaces.
    DevMode,
    /// A command cfx-server does not know: the line fails with « Command not found ».
    CommandNotFound,
    /// `increase_pool_size` on a pool cfx-server does not let grow.
    PoolNotAllowed,
    /// `sv_enforceGameBuild` on another build than the latest or 1.
    GameBuild,
}

impl ReadinessRule {
    /// Whether the rule looks at a resource; the others look at the cfg or the server folder.
    pub const fn of_resource(self) -> bool {
        matches!(
            self,
            Self::StreamFolder
                | Self::Escrowed
                | Self::CsharpScript
                | Self::Builder
                | Self::NeedsBuilder
                | Self::KvpScript
                | Self::MumbleNative
                | Self::NuiCallbacks
                | Self::NuiOtherResource
                | Self::DeprecatedNative
                | Self::AudioDataFile
        )
    }
}

/// One thing that will not pass as is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReadinessFinding {
    pub rule: ReadinessRule,
    pub severity: ReadinessSeverity,
    /// The resource's name, null for the cfg and the server folder.
    pub resource: Option<String>,
    /// Relative to the server folder, with `/`, or the cfg file as the cfg check names it. Null
    /// for Observer's launch settings.
    pub file: Option<String>,
    /// The first line, when the finding has one.
    pub line: Option<u32>,
    /// What it names: the native, the convar, the pool, the other resource, the data file type…
    pub subject: Option<String>,
    /// How many times it is found in the file, at least 1.
    pub count: u32,
}

/// What limits the report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReadinessNoteKind {
    /// The cfg could not be read: nothing of it is checked, and every resource counts as started.
    CfgUnread,
    /// A file the cfg runs was not read: what it sets is not checked.
    CfgIncomplete,
    /// A script or UI file over the size read was skipped.
    FileTooLarge,
    /// The resource's folder lists more files than are read.
    FolderTooLarge,
    /// The resource's manifest could not be read: its scripts are unknown.
    ManifestUnreadable,
    /// The manifest names scripts in a way the reader does not follow.
    ManifestNotFollowed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReadinessNote {
    pub kind: ReadinessNoteKind,
    pub resource: Option<String>,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReadinessCounts {
    pub blocking: u32,
    pub convert: u32,
    pub check: u32,
    /// The resources with at least one finding.
    pub resources: u32,
}

/// A resource the report read, for the list and its filters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReadinessResource {
    pub name: String,
    /// Relative to the server folder, with `/`.
    pub path: String,
    /// The cfg starts it, itself or as a dependency.
    pub started: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReadinessReport {
    /// The edition the server runs: on Enhanced the report is what is left to finish.
    pub edition: Edition,
    #[ts(as = "String")]
    pub generated_at: Timestamp,
    pub elapsed_ms: u64,
    /// Every resource with a manifest, in the order FXServer's walk finds them.
    pub resources: Vec<ReadinessResource>,
    /// The script and UI files read.
    pub files_read: u32,
    pub counts: ReadinessCounts,
    /// Blocking first, then by resource and file. At most [`MAX_FINDINGS`].
    pub findings: Vec<ReadinessFinding>,
    /// Every finding, those left out of the list included.
    pub total: u32,
    pub notes: Vec<ReadinessNote>,
    pub notes_total: u32,
}
