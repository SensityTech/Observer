//! The bridge resource Observer installs in every build: it turns Observer's commands into
//! server events, and reports the heartbeat, readiness, started resources, the JS heap, the
//! players and the resources that hold a stop back through the structured trace channel. The resource lives in `resource/observer`;
//! in a build it takes a name drawn for each start of FXServer.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::hash::BuildHasher;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use observer_domain::schedule::RestartSource;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

use crate::health::Problem;
use crate::layout::Layout;
use crate::resources::Reported;
use crate::stdin::{MAX_BRIDGE_JSON, safe};
use crate::trace::TraceKind;

/// The server convar that holds the bridge's name, for resources to find it. Set with `+set`,
/// it stays out of `/info.json` and never reaches clients.
pub const NAME_CONVAR: &str = "observer_bridge";

/// What every drawn name starts with: nothing that says Observer.
const NAME_PREFIX: &str = "sys_";
/// 60 random bits after the prefix.
const NAME_RANDOM_CHARS: usize = 12;
const NAME_ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
/// The bridge's name before it was drawn at each start, which builds may still hold.
const FIXED_NAME: &str = "observer";

/// What the bridge's reports carry as `type`.
pub(crate) const REPORT_TYPE: &str = "observer";

/// The version of the server events the bridge raises; it must match `CONTRACT_VERSION` in
/// `server.lua`.
pub const CONTRACT_VERSION: u32 = 11;

/// The most resources that can hold a stop at once; it must match `HOLDS_MAX` in `server.lua`.
pub const MAX_HOLDERS: usize = 64;
/// The longest name of a resource that holds a stop Observer keeps, in characters.
const MAX_HOLDER_CHARS: usize = 64;

const FILES: [(&str, &str); 3] = [
    (
        "fxmanifest.lua",
        include_str!("../../../resource/observer/fxmanifest.lua"),
    ),
    (
        "server.lua",
        include_str!("../../../resource/observer/server.lua"),
    ),
    ("heap.js", include_str!("../../../resource/observer/heap.js")),
];

/// The bridge's script, which the contract's documentation reads its events and exports from.
pub(crate) fn script() -> &'static str {
    FILES[1].1
}

/// Draws the bridge's resource name for one start of FXServer, so that no script can target the
/// bridge by a name known before the start.
pub fn draw_name() -> io::Result<String> {
    let mut random = [0; NAME_RANDOM_CHARS];
    getrandom::fill(&mut random).map_err(io::Error::other)?;
    let mut name = String::from(NAME_PREFIX);
    // 256 is a multiple of 32: every character is as likely as the others.
    name.extend(
        random
            .iter()
            .map(|byte| char::from(NAME_ALPHABET[usize::from(byte % 32)])),
    );
    Ok(name)
}

/// Whether a folder of `system_resources` named `name` is a bridge Observer wrote, under a drawn
/// name or the fixed one it had before.
pub fn is_folder(name: &str) -> bool {
    name == FIXED_NAME
        || name.strip_prefix(NAME_PREFIX).is_some_and(|random| {
            random.len() == NAME_RANDOM_CHARS && random.bytes().all(|byte| NAME_ALPHABET.contains(&byte))
        })
}

/// The resources each server of this Observer drew names for at its latest start, its bridge and
/// its player views', by the server's data folder. Servers that share a build share its
/// `system_resources`: an install leaves the others' in place.
#[derive(Debug, Clone, Default)]
pub struct Bridges(Arc<Mutex<HashMap<PathBuf, Vec<String>>>>);

impl Bridges {
    /// Records `names` as those of the server whose data folder is `owner`, in place of its
    /// previous ones, and answers the names the other servers hold.
    pub fn claim(&self, owner: &Path, names: &[&str]) -> HashSet<String> {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.insert(
            owner.to_path_buf(),
            names.iter().map(|&name| name.to_owned()).collect(),
        );
        held.iter()
            .filter(|&(server, _)| server != owner)
            .flat_map(|(_, names)| names.iter().cloned())
            .collect()
    }

    /// Forgets the bridge of a server removed from this Observer: the next install takes it out.
    pub fn release(&self, owner: &Path) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(owner);
    }
}

/// Puts the bridge into the build's `system_resources` as `name`, where `+ensure <name>` finds it.
/// The bridges of earlier starts are removed first, so that this one is the only one a command
/// can start, and the folder holds exactly this version; those in `kept`, another server's, stay.
pub fn install<S: BuildHasher>(layout: &Layout, name: &str, kept: &HashSet<String, S>) -> io::Result<()> {
    let system = layout.system_resources();
    fs::create_dir_all(&system)?;
    for entry in fs::read_dir(&system)? {
        let entry = entry?;
        let removable = entry
            .file_name()
            .to_str()
            .is_some_and(|folder| is_folder(folder) && !kept.contains(folder));
        if removable && entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        }
    }
    let dir = system.join(name);
    fs::create_dir(&dir)?;
    for (file, content) in FILES {
        fs::write(dir.join(file), content)?;
    }
    Ok(())
}

/// Why the server is stopping, from a closed list: it is the only thing Observer's `quit` line
/// carries, and it reaches resources in `observer:shuttingDown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    Stop,
    Restart,
    Scheduled,
    Shutdown,
    CrashLoop,
}

impl StopReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::Restart => "restart",
            Self::Scheduled => "scheduled",
            Self::Shutdown => "shutdown",
            Self::CrashLoop => "crash_loop",
        }
    }
}

/// The server events of the integration contract, raised as `observer:<event>` with this payload.
/// Times are Unix milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "event",
    content = "payload",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum BridgeEvent {
    /// A restart is coming: at each warning tier, or at once for the nearest one when a restart
    /// is planned or moved inside the tiers.
    RestartScheduled {
        at: i64,
        seconds_remaining: u64,
        reason: RestartSource,
        /// Why the single restart happens, in the staff's words.
        #[serde(skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    /// A restart announced in this run will not happen.
    RestartSkipped {
        at: i64,
        by: String,
        reason: RestartSource,
    },
    /// A restart announced in this run moved to `at`. `reason` is the new restart's source.
    RestartRescheduled {
        at: i64,
        previous_at: i64,
        by: String,
        reason: RestartSource,
        #[serde(skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    /// Raised again, with the time left, when a stop overtakes a restart before `quit`: the
    /// latest one says what follows. `quit` comes after `delay_ms` once no resource holds the
    /// stop, and after `max_delay_ms` whoever still does.
    ShuttingDown {
        delay_ms: u64,
        max_delay_ms: u64,
        reason: StopReason,
        by: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    /// Once per run, when the files of its start are hashed: what changed since the start before.
    StartChanges {
        at: i64,
        #[serde(skip_serializing_if = "Option::is_none")]
        previous_at: Option<i64>,
        /// The first snapshot of the server, which compares with nothing.
        baseline: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        build: Option<NumberMoved>,
        #[serde(skip_serializing_if = "Option::is_none")]
        game_build: Option<NumberMoved>,
        counts: StartCounts,
        resources: Vec<StartResource>,
        /// Resources left out because their name could break a console command.
        skipped: u32,
        /// Resources left out to keep the event within what the console takes.
        truncated: bool,
    },
    /// The staff's announcement to the whole server, which the server's resources show.
    Announcement { message: String, by: String },
    /// The staff's message to one connected player, which the server's resources show. The bridge
    /// raises it only while the player under `player` holds `license`.
    DirectMessage {
        player: u32,
        #[serde(skip_serializing_if = "Option::is_none")]
        license: Option<String>,
        message: String,
        by: String,
    },
    /// Maintenance mode was turned on or off, and again at each start while it is on. `at` is
    /// when it was turned on, or off.
    Maintenance { on: bool, at: i64, by: String },
    /// What one login changed in the server folder over SFTP, a few seconds of it at a time.
    FilesChanged {
        /// The server's id in Observer.
        server: String,
        by: String,
        /// The first change told, and the last.
        since: i64,
        at: i64,
        /// The resource folders a change reached, by name, sorted.
        resources: Vec<String>,
        changes: Vec<ChangedPath>,
        counts: ChangeCounts,
        /// Paths and resources left out because they could not be told safely.
        skipped: u32,
        /// Changes or resources left out to keep the event within what the console takes.
        truncated: bool,
    },
}

/// What a commit over SFTP did to a path of the server folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FileChangeKind {
    /// A file uploaded, new or in place of the one there.
    Written,
    /// A file renamed or moved, to `to`.
    Renamed,
    Deleted,
    FolderCreated,
    FolderRemoved,
    /// A folder renamed or moved, with all it holds, to `to`.
    FolderMoved,
}

impl FileChangeKind {
    fn folder(self) -> bool {
        matches!(
            self,
            Self::FolderCreated | Self::FolderRemoved | Self::FolderMoved
        )
    }
}

/// One change of `observer:filesChanged`: paths below the server folder, with `/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChangedPath {
    pub path: String,
    pub change: FileChangeKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

/// Every change of a batch, listed or not.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeCounts {
    pub written: u32,
    pub renamed: u32,
    pub deleted: u32,
    pub folder_created: u32,
    pub folder_removed: u32,
    pub folder_moved: u32,
}

impl ChangeCounts {
    fn count(&mut self, kind: FileChangeKind) {
        let count = match kind {
            FileChangeKind::Written => &mut self.written,
            FileChangeKind::Renamed => &mut self.renamed,
            FileChangeKind::Deleted => &mut self.deleted,
            FileChangeKind::FolderCreated => &mut self.folder_created,
            FileChangeKind::FolderRemoved => &mut self.folder_removed,
            FileChangeKind::FolderMoved => &mut self.folder_moved,
        };
        *count = count.saturating_add(1);
    }
}

/// What `observer:filesChanged` says before its paths are listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilesHead {
    pub server: String,
    pub by: String,
    pub since: i64,
    pub at: i64,
}

/// A change of the server folder, as the SFTP server committed it: paths by their folders below
/// the server folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderChange {
    pub kind: FileChangeKind,
    pub path: Vec<String>,
    pub to: Option<Vec<String>>,
}

/// The longest path `observer:filesChanged` lists, in characters.
const MAX_PATH_CHARS: usize = 256;

/// A path as `observer:filesChanged` tells it, `/` between its folders; `None` for one that holds
/// a control, bidirectional or invisible character, which a resource could print as it is, or
/// that passes [`MAX_PATH_CHARS`].
fn told_path(path: &[String]) -> Option<String> {
    let text = path.join("/");
    let fits = !text.is_empty() && text.chars().count() <= MAX_PATH_CHARS;
    (fits && !text.chars().any(observer_domain::players::hidden)).then_some(text)
}

/// The resource a path of the server folder lies in, as FXServer reads `resources`
/// (`ServerResourceList.cpp`): a folder named `[x]` is a category, any other a resource. `folder`
/// when the path itself is a folder; a file directly in `resources` or a category is no
/// resource's.
pub fn resource_of(path: &[String], folder: bool) -> Option<&str> {
    let (root, below) = path.split_first()?;
    let resources = if cfg!(windows) {
        root.eq_ignore_ascii_case(RESOURCES_FOLDER)
    } else {
        root == RESOURCES_FOLDER
    };
    if !resources {
        return None;
    }
    let at = below
        .iter()
        .position(|name| !(name.starts_with('[') && name.ends_with(']')))?;
    let name = below[at].as_str();
    let inside = at + 1 < below.len() || folder;
    (inside && crate::changes::is_resource_folder(name)).then_some(name)
}

const RESOURCES_FOLDER: &str = "resources";

/// `observer:filesChanged` for one batch, with as many of its changes as fit the console's line,
/// in the order given, after every resource they reached. A resource's name outside
/// `[A-Za-z0-9_.-]{1,64}` and a path [`told_path`] refuses are counted in `skipped`, never sent.
/// The encoded event is measured, never a count of entries.
pub fn files_changed(head: &FilesHead, changes: &[FolderChange]) -> BridgeEvent {
    let mut counts = ChangeCounts::default();
    let mut skipped = 0;
    let mut resources: Vec<String> = Vec::new();
    let mut listed: Vec<ChangedPath> = Vec::new();
    for change in changes {
        counts.count(change.kind);
        for path in std::iter::once(&change.path).chain(change.to.as_ref()) {
            match resource_of(path, change.kind.folder()) {
                Some(name) if !safe(name, 64, b"_.-") => skipped += 1,
                Some(name) if !resources.iter().any(|known| known == name) => resources.push(name.to_owned()),
                _ => {}
            }
        }
        let path = told_path(&change.path);
        let to = change.to.as_deref().map(told_path);
        match (path, to) {
            (Some(path), None) => listed.push(ChangedPath {
                path,
                change: change.kind,
                to: None,
            }),
            (Some(path), Some(Some(to))) => listed.push(ChangedPath {
                path,
                change: change.kind,
                to: Some(to),
            }),
            _ => skipped += 1,
        }
    }
    resources.sort();
    listed.dedup();
    let event = |kept_resources: usize, kept: usize| BridgeEvent::FilesChanged {
        server: head.server.clone(),
        by: head.by.clone(),
        since: head.since,
        at: head.at,
        resources: resources[..kept_resources].to_vec(),
        changes: listed[..kept].to_vec(),
        counts,
        skipped,
        truncated: kept_resources < resources.len() || kept < listed.len(),
    };
    let fits = |kept_resources: usize, kept: usize| {
        serde_json::to_vec(&event(kept_resources, kept)).is_ok_and(|json| json.len() <= MAX_BRIDGE_JSON)
    };
    let kept_resources = longest(resources.len(), |kept| fits(kept, 0));
    let kept = longest(listed.len(), |kept| fits(kept_resources, kept));
    event(kept_resources, kept)
}

/// The longest of `0..=len` that `fits`, for a test that only fails past some length.
fn longest(len: usize, fits: impl Fn(usize) -> bool) -> usize {
    let (mut low, mut high) = (0, len);
    while low < high {
        let middle = (low + high).div_ceil(2);
        if fits(middle) {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    low
}

/// What Observer tells the bridge of the server, which the bridge keeps for the server's resources
/// to read: once the server is online, and at each change, never asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContractState {
    pub server: ServerHealth,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_restart: Option<UpcomingRestart>,
    pub maintenance: MaintenanceState,
    pub allowlist: AllowlistState,
}

/// The server as Observer sees it. The bridge says `stopping` itself, from `observer:shuttingDown`
/// on: Observer tells a stopping server nothing more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerHealth {
    pub state: HealthState,
    /// When it took that state.
    pub since: i64,
    /// When this run of FXServer was started.
    pub started_at: i64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<HealthProblem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HealthState {
    Online,
    Degraded,
}

/// Why a server is degraded, under the contract's own names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HealthProblem {
    HttpLate,
    HeartbeatLate,
    MainThreadStalled,
    ProbeUnauthorized,
    WatchdogBark,
}

impl From<Problem> for HealthProblem {
    fn from(problem: Problem) -> Self {
        match problem {
            Problem::HttpLate => Self::HttpLate,
            Problem::HeartbeatLate => Self::HeartbeatLate,
            Problem::MainThreadStalled => Self::MainThreadStalled,
            Problem::ProbeUnauthorized => Self::ProbeUnauthorized,
            Problem::WatchdogBark => Self::WatchdogBark,
        }
    }
}

/// The restart that comes next, as the schedule has it now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpcomingRestart {
    pub at: i64,
    pub reason: RestartSource,
    /// The minutes before `at` at which `observer:restartScheduled` goes out, largest first.
    pub warnings: Vec<u32>,
    /// Who planned the single restart, or delayed the schedule's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// The schedule's own time for a restart someone delayed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delayed_from: Option<i64>,
    /// Why the single restart happens, in the staff's words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaintenanceState {
    pub on: bool,
    /// When it was turned on; absent while it is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AllowlistState {
    pub on: bool,
}

/// A number before and after.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct NumberMoved {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<u32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartCounts {
    pub added: u32,
    pub removed: u32,
    pub updated: u32,
    pub same_version: u32,
    pub renamed: u32,
    pub moved: u32,
    pub did_not_start: u32,
    /// Resources whose files were not all hashed: left out of the list.
    pub pending: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StartChange {
    Added,
    Removed,
    Updated,
    SameVersion,
    Renamed,
    Moved,
    DidNotStart,
}

/// A resource of `observer:startChanges`. Its name and versions are safe to put in a console
/// command: one that is not is never sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartResource {
    pub name: String,
    pub change: StartChange,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// A version that could break a console command, left out; the panel still shows it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub from_hidden: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub to_hidden: bool,
}

/// What `observer:startChanges` says before its resources are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartHead {
    pub at: i64,
    pub previous_at: Option<i64>,
    pub baseline: bool,
    pub build: Option<NumberMoved>,
    pub game_build: Option<NumberMoved>,
    pub counts: StartCounts,
}

/// `observer:startChanges` with as many of `resources` as fit the console's line, in the order
/// given: added, updated and changed under the same version first is the caller's to sort. A
/// name outside `[A-Za-z0-9_.-]{1,64}` is counted in `skipped`, never listed; a version outside
/// `[A-Za-z0-9_.+~-]{1,32}` is left out and marked hidden. The encoded event is measured, never a
/// count of entries.
pub fn start_changes(
    head: StartHead,
    resources: impl IntoIterator<Item = (String, StartChange, Option<String>, Option<String>)>,
) -> BridgeEvent {
    let mut listed = Vec::new();
    let mut skipped = 0;
    for (name, change, from, to) in resources {
        if !safe(&name, 64, b"_.-") {
            skipped += 1;
            continue;
        }
        let version = |version: Option<String>| match version {
            Some(version) if safe(&version, 32, b"_.+~-") => (Some(version), false),
            Some(_) => (None, true),
            None => (None, false),
        };
        let ((from, from_hidden), (to, to_hidden)) = (version(from), version(to));
        listed.push(StartResource {
            name,
            change,
            from,
            to,
            from_hidden,
            to_hidden,
        });
    }
    let event = |kept: usize| BridgeEvent::StartChanges {
        at: head.at,
        previous_at: head.previous_at,
        baseline: head.baseline,
        build: head.build,
        game_build: head.game_build,
        counts: head.counts,
        resources: listed[..kept].to_vec(),
        skipped,
        truncated: kept < listed.len(),
    };
    let fits = |kept: usize| serde_json::to_vec(&event(kept)).is_ok_and(|json| json.len() <= MAX_BRIDGE_JSON);
    // The event only grows with each resource kept: the longest list that fits is found by halves.
    let (mut low, mut high) = (0, listed.len());
    while low < high {
        let middle = (low + high).div_ceil(2);
        if fits(middle) {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    event(low)
}

impl BridgeEvent {
    pub fn name(&self) -> &'static str {
        match self {
            Self::RestartScheduled { .. } => "restartScheduled",
            Self::RestartSkipped { .. } => "restartSkipped",
            Self::RestartRescheduled { .. } => "restartRescheduled",
            Self::ShuttingDown { .. } => "shuttingDown",
            Self::StartChanges { .. } => "startChanges",
            Self::Announcement { .. } => "announcement",
            Self::DirectMessage { .. } => "directMessage",
            Self::Maintenance { .. } => "maintenance",
            Self::FilesChanged { .. } => "filesChanged",
        }
    }

    /// The argument of `observer_cmd`: the event's JSON in lowercase hex, which leaves no quote,
    /// semicolon or line break for the console parser to act on.
    pub fn encode(&self) -> String {
        hex_json(self)
    }
}

fn hex_json(value: &impl Serialize) -> String {
    let json = serde_json::to_vec(value).expect("strings and numbers always serialise");
    let mut hex = String::with_capacity(json.len() * 2);
    for byte in json {
        hex.push(char::from(HEX[usize::from(byte >> 4)]));
        hex.push(char::from(HEX[usize::from(byte & 0xf)]));
    }
    hex
}

const HEX: &[u8; 16] = b"0123456789abcdef";

/// What Observer has the bridge do itself, through `observer_cmd` as the events go, rather than
/// raise for the server's resources.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "action",
    content = "payload",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum BridgeAction {
    /// The answer to a `connecting` report: in, or refused with the owner's message.
    Verdict {
        request: u32,
        #[serde(skip_serializing_if = "Option::is_none")]
        refusal: Option<Refusal>,
    },
    /// Drops a connected player with the owner's message, after `observer:playerBanned`, while
    /// the player under `player` holds `license`: FiveM for GTAV Enhanced gives a server id to the
    /// next player as soon as one leaves.
    Drop {
        player: u32,
        #[serde(skip_serializing_if = "Option::is_none")]
        license: Option<String>,
        message: String,
        event: BanEvent,
    },
    /// Has the bridge report where the players stand every `every_ms` for `for_ms`, or stop with 0.
    Positions { every_ms: u32, for_ms: u32 },
    /// Has the bridge list the server's entities every `every_ms` for `for_ms`, or stop with 0.
    Entities { every_ms: u32, for_ms: u32 },
    /// Has the bridge delete entities it listed, and report what became of each. `targets` holds
    /// a net id then the serial the bridge drew for that entity, one pair after the other. The
    /// bridge deletes nothing once `deadline`, in Unix seconds, has passed, and nothing of
    /// another start of itself than `epoch`.
    DeleteEntities {
        request: u32,
        epoch: i64,
        deadline: i64,
        targets: Vec<u32>,
    },
    /// Drops `players`, or everyone connected with `all`, with the message they read, after
    /// `observer:playerKicked` for each. `licenses` holds each player's licence, or an empty one
    /// when Observer does not know it: the bridge kicks a player only while they hold it.
    Kick {
        #[serde(skip_serializing_if = "Vec::is_empty")]
        players: Vec<u32>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        licenses: Vec<String>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        all: bool,
        message: String,
        event: KickEvent,
    },
    /// Has the bridge raise txAdmin's `playerBanned` for a ban just made, when the owner asked for
    /// txAdmin's events. Observer has no event of its own for a ban that drops nobody.
    Banned { event: TxAdminBan },
    /// Has the bridge raise txAdmin's `actionRevoked` for a ban just lifted, when the owner asked
    /// for txAdmin's events. Observer has no event of its own for a lifted ban.
    Lifted { event: TxAdminRevocation },
    /// Gives the server the name the owner chose for FiveM's server list during maintenance, or
    /// its own back without one.
    ServerName {
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    /// Tells the bridge the server's state as Observer sees it, whole, which it keeps for the
    /// server's resources to read, and raises `observer:stateChanged` for when it moved.
    State(ContractState),
}

/// What a refused player reads, and the `observer:playerRefused` the bridge raises for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Refusal {
    pub message: String,
    pub event: Refused,
}

/// The payload of `observer:playerRefused`: what refused the player, as `cause`, and what goes
/// with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "cause", rename_all = "camelCase")]
pub enum Refused {
    Ban(BanEvent),
    Maintenance(MaintenanceEvent),
    Allowlist(AllowlistEvent),
}

impl Refused {
    /// What a player or the staff typed, which a long event is cut by.
    fn texts(&mut self) -> Vec<&mut String> {
        match self {
            Self::Ban(event) => event.texts(),
            Self::Maintenance(MaintenanceEvent { name, .. })
            | Self::Allowlist(AllowlistEvent { name, .. }) => name.as_mut().into_iter().collect(),
        }
    }
}

/// What `observer:playerRefused` carries for a player refused during maintenance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaintenanceEvent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
}

/// What `observer:playerRefused` carries for a player the allowlist refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AllowlistEvent {
    /// The code of the player's request; absent for a player who shows no licence, and asks
    /// nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
}

/// What a ban carries in `observer:playerRefused` and `observer:playerBanned`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BanEvent {
    /// The ban's code.
    pub ban: String,
    pub reason: String,
    /// Unix milliseconds; absent for a permanent ban.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends_at: Option<i64>,
    pub by: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    /// The net id of the player dropped; absent for a refused connection, which has none yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player: Option<u32>,
}

impl BanEvent {
    fn texts(&mut self) -> Vec<&mut String> {
        std::iter::once(&mut self.reason)
            .chain(self.name.as_mut())
            .collect()
    }
}

/// Why players are kicked, from a closed list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum KickCause {
    /// The staff kicked this player.
    Kick,
    /// The staff kicked everyone.
    KickAll,
}

/// The payload of `txAdmin:events:playerBanned`, under txAdmin's own names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TxAdminBan {
    pub author: String,
    pub reason: String,
    /// The ban's code.
    pub action_id: String,
    /// Unix seconds; `false` for a permanent ban.
    #[serde(serialize_with = "or_false")]
    pub expiration: Option<i64>,
    /// As [`TxAdminBan::duration`] words it.
    pub duration_input: String,
    /// The same words, since Observer translates nothing; absent for a permanent ban.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_translated: Option<String>,
    /// The connected player the ban drops; absent when it drops nobody.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_net_id: Option<u32>,
    /// `kind:value`, the licence first.
    pub target_ids: Vec<String>,
    /// Hardware tokens, as FXServer gives them.
    pub target_hwids: Vec<String>,
    /// txAdmin writes `identifiers` for a ban that names no player.
    pub target_name: String,
    /// What a player the ban drops reads.
    pub kick_message: String,
}

impl TxAdminBan {
    /// A ban's length in the words txAdmin's panel sends: `permanent`, or a count of the largest
    /// of its units that holds the length whole, a month being 30 days. A length txAdmin cannot
    /// make, with minutes left over, is counted in minutes.
    pub fn duration(minutes: Option<u32>) -> String {
        const UNITS: [(u32, &str); 4] = [
            (30 * 24 * 60, "month"),
            (7 * 24 * 60, "week"),
            (24 * 60, "day"),
            (60, "hour"),
        ];
        let Some(minutes) = minutes else {
            return "permanent".to_owned();
        };
        let (count, unit) = UNITS
            .iter()
            .find(|(length, _)| minutes % length == 0)
            .map_or((minutes, "minute"), |(length, unit)| (minutes / length, *unit));
        format!("{count} {unit}{}", if count == 1 { "" } else { "s" })
    }
}

/// The payload of `txAdmin:events:actionRevoked` for a lifted ban, under txAdmin's own names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TxAdminRevocation {
    /// The ban's code.
    pub action_id: String,
    pub action_type: TxAdminAction,
    pub action_reason: String,
    /// Who made the ban.
    pub action_author: String,
    /// `false` for a ban that names no player.
    #[serde(serialize_with = "or_false")]
    pub player_name: Option<String>,
    /// `kind:value`, the licence first.
    pub player_ids: Vec<String>,
    /// Hardware tokens, as FXServer gives them.
    pub player_hwids: Vec<String>,
    /// Who lifted the ban.
    pub revoked_by: String,
}

/// What txAdmin revoked. It also revokes warnings, which Observer has not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TxAdminAction {
    Ban,
}

/// A value txAdmin may not have, which it then writes as `false`.
#[expect(clippy::ref_option, reason = "serde hands the field over by reference")]
fn or_false<T: Serialize, S: Serializer>(value: &Option<T>, serializer: S) -> Result<S::Ok, S::Error> {
    match value {
        Some(value) => value.serialize(serializer),
        None => serializer.serialize_bool(false),
    }
}

/// The payload of `observer:playerKicked`, to which the bridge adds the `player` it drops.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KickEvent {
    pub reason: String,
    pub by: String,
    pub cause: KickCause,
}

impl BridgeAction {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Verdict { .. } => "verdict",
            Self::Drop { .. } => "drop",
            Self::Positions { .. } => "positions",
            Self::Entities { .. } => "entities",
            Self::DeleteEntities { .. } => "deleteEntities",
            Self::Kick { .. } => "kick",
            Self::Banned { .. } => "banned",
            Self::Lifted { .. } => "lifted",
            Self::ServerName { .. } => "serverName",
            Self::State(_) => "state",
        }
    }

    /// The kick of everyone connected, as the server counts them when it runs the action.
    pub fn kick_all(message: String, event: KickEvent) -> Self {
        Self::Kick {
            players: Vec::new(),
            licenses: Vec::new(),
            all: true,
            message,
            event,
        }
        .fitted()
    }

    /// The kicks that drop `players`, each with their licence when Observer knows it, within the
    /// console's line: one action while the list fits beside the message, several past that. None
    /// for an empty list.
    pub fn kicks(players: &[(u32, Option<String>)], message: String, event: KickEvent) -> Vec<Self> {
        // Fitted around the longest id and licence, so that every list of one fits.
        let longest = "license:".to_owned() + &"f".repeat(40);
        let fitted = Self::Kick {
            players: vec![u32::MAX],
            licenses: vec![longest.clone()],
            all: false,
            message,
            event,
        }
        .fitted();
        let Self::Kick { message, event, .. } = &fitted else {
            return Vec::new();
        };
        // What the ids, the licences, their quotes and the commas between them may take of the line.
        let one = u32::MAX.to_string().len() + longest.len() + 2;
        let room = (MAX_BRIDGE_JSON + one).saturating_sub(fitted.encode().len() / 2);
        let mut lists: Vec<Vec<(u32, String)>> = Vec::new();
        let mut listed = Vec::new();
        let mut used = 0;
        for (player, license) in players {
            let license = license.clone().unwrap_or_default();
            let size = player.to_string().len() + license.len() + 2;
            if !listed.is_empty() && used + 2 + size > room {
                lists.push(std::mem::take(&mut listed));
                used = 0;
            }
            used += size + 2 * usize::from(!listed.is_empty());
            listed.push((*player, license));
        }
        if !listed.is_empty() {
            lists.push(listed);
        }
        lists
            .into_iter()
            .map(|list| {
                let (players, licenses): (Vec<u32>, Vec<String>) = list.into_iter().unzip();
                // A list of empty licences says nothing more than the ids.
                let licenses = if licenses.iter().all(String::is_empty) {
                    Vec::new()
                } else {
                    licenses
                };
                Self::Kick {
                    players,
                    licenses,
                    all: false,
                    message: message.clone(),
                    event: event.clone(),
                }
            })
            .collect()
    }

    pub fn encode(&self) -> String {
        hex_json(self)
    }

    /// The action shortened until it fits the console's line: the longest of its message and of
    /// what its event holds of typed text first, each cut on a character boundary. A list of
    /// players is never cut: [`BridgeAction::kicks`] splits it. A ban made or lifted, told to
    /// txAdmin's listeners, first loses its tokens, then its identifiers past the first, from the
    /// last.
    #[must_use]
    pub fn fitted(mut self) -> Self {
        while self.encode().len() > 2 * MAX_BRIDGE_JSON {
            let held = match &mut self {
                Self::Banned { event } => Some((&mut event.target_hwids, &mut event.target_ids)),
                Self::Lifted { event } => Some((&mut event.player_hwids, &mut event.player_ids)),
                _ => None,
            };
            if let Some((hwids, ids)) = held
                && (hwids.pop().is_some() || (ids.len() > 1 && ids.pop().is_some()))
            {
                continue;
            }
            let texts: Vec<&mut String> = match &mut self {
                Self::Verdict { refusal: None, .. }
                | Self::Positions { .. }
                | Self::ServerName { .. }
                | Self::State(_)
                | Self::Entities { .. }
                | Self::DeleteEntities { .. } => return self,
                Self::Verdict {
                    refusal: Some(Refusal { message, event }),
                    ..
                } => std::iter::once(message).chain(event.texts()).collect(),
                Self::Drop { message, event, .. } => std::iter::once(message).chain(event.texts()).collect(),
                Self::Kick { message, event, .. } => vec![message, &mut event.reason],
                Self::Banned { event } => {
                    vec![&mut event.kick_message, &mut event.reason, &mut event.target_name]
                }
                Self::Lifted { event } => [&mut event.action_reason]
                    .into_iter()
                    .chain(event.player_name.as_mut())
                    .collect(),
            };
            let longest = texts
                .into_iter()
                .max_by_key(|text| text.len())
                .expect("a message is always there");
            if longest.is_empty() {
                return self;
            }
            let mut end = longest.len() * 3 / 4;
            while !longest.is_char_boundary(end) {
                end -= 1;
            }
            longest.truncate(end);
        }
        self
    }
}

/// What the bridge reports, through `PrintStructuredTrace`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum Report {
    /// Once per start, when the cfg has run.
    Ready {
        #[serde(default)]
        contract_version: Option<u32>,
    },
    /// Every three seconds while the main loop runs.
    #[serde(rename = "hb")]
    Heartbeat,
    /// The resources started now, after any change, and the starts and stops since the last
    /// report once the cfg has run, as `[name, "start" | "stop"]`, past 64 only counted.
    Resources {
        started: Vec<String>,
        #[serde(default)]
        events: Vec<(String, String)>,
        #[serde(default)]
        dropped: u32,
    },
    /// The memory of the Node runtime shared by JS resources, in bytes.
    Heap {
        heap_used: u64,
        heap_total: u64,
        #[serde(default)]
        rss: u64,
        #[serde(default)]
        external: u64,
    },
    /// One page of every resource FXServer knows, in name order: once the cfg has run, and again
    /// after each `refresh`. The pages of one list carry its number, as `list`.
    ResourceList {
        #[serde(rename = "list")]
        number: u64,
        page: u32,
        last: bool,
        resources: Vec<Reported>,
    },
    /// The resources that hold the stop, all of them, whenever that changes and once the bridge
    /// is ready. `stopping` once the bridge raised `observer:shuttingDown`: from then on, a
    /// resource that left the list released the stop, or stopped when `stopped` names it.
    Holds {
        #[serde(default)]
        stopping: bool,
        #[serde(default)]
        holding: Vec<String>,
        #[serde(default)]
        stopped: Vec<String>,
    },
}

/// The name of a resource that holds a stop, as the console, the audit log and the panel may
/// show it: FXServer gives the folder's name, which anyone who writes to the server folder chose.
/// Control characters go, and what is left is cut at 64 characters; `None` when nothing is left.
pub fn holder_name(name: &str) -> Option<String> {
    let clean: String = name
        .chars()
        .filter(|character| !character.is_control())
        .take(MAX_HOLDER_CHARS)
        .collect();
    let clean = clean.trim();
    (!clean.is_empty()).then(|| clean.to_owned())
}

impl Report {
    /// The bridge's report in a trace, if the trace is one. FXServer names the resource that
    /// printed it, and `bridge` is the name drawn for this start: no resource can take it ahead
    /// and pose as the bridge.
    pub fn from_trace(trace: &TraceKind, bridge: &str) -> Option<Self> {
        let TraceKind::Script { resource, payload } = trace else {
            return None;
        };
        if resource != bridge || payload.get("type").and_then(Value::as_str) != Some(REPORT_TYPE) {
            return None;
        }
        Self::deserialize(payload).ok()
    }
}

#[cfg(test)]
mod tests {
    use observer_domain::moderation::MAX_TEXT_CHARS;
    use observer_domain::players::{MAX_LABEL_ID_CHARS, MAX_LABEL_NAME_CHARS};
    use serde_json::json;

    use super::*;

    const LICENSE: &str = "license:0123456789abcdef0123456789abcdef01234567";
    use crate::layout::Flavour;

    /// The contract as it ships, next to the bridge, and the example resource that follows it.
    const CONTRACT: &str = include_str!("../../../resource/CONTRACT.md");
    const EXAMPLE: &str = include_str!("../../../resource/observer_example/server.lua");

    fn every_event() -> [BridgeEvent; 9] {
        [
            BridgeEvent::RestartScheduled {
                at: 0,
                seconds_remaining: 0,
                reason: RestartSource::Schedule,
                message: Some(String::new()),
            },
            BridgeEvent::RestartSkipped {
                at: 0,
                by: String::new(),
                reason: RestartSource::Schedule,
            },
            BridgeEvent::RestartRescheduled {
                at: 0,
                previous_at: 0,
                by: String::new(),
                reason: RestartSource::OneOff,
                message: Some(String::new()),
            },
            BridgeEvent::ShuttingDown {
                delay_ms: 0,
                max_delay_ms: 0,
                reason: StopReason::Stop,
                by: String::new(),
                message: Some(String::new()),
            },
            BridgeEvent::StartChanges {
                at: 0,
                previous_at: Some(0),
                baseline: false,
                build: Some(NumberMoved {
                    from: Some(0),
                    to: Some(0),
                }),
                game_build: Some(NumberMoved {
                    from: Some(0),
                    to: Some(0),
                }),
                counts: StartCounts::default(),
                resources: Vec::new(),
                skipped: 0,
                truncated: false,
            },
            BridgeEvent::Announcement {
                message: String::new(),
                by: String::new(),
            },
            BridgeEvent::DirectMessage {
                player: 0,
                license: Some(String::new()),
                message: String::new(),
                by: String::new(),
            },
            BridgeEvent::Maintenance {
                on: true,
                at: 0,
                by: String::new(),
            },
            BridgeEvent::FilesChanged {
                server: String::new(),
                by: String::new(),
                since: 0,
                at: 0,
                resources: Vec::new(),
                changes: Vec::new(),
                counts: ChangeCounts::default(),
                skipped: 0,
                truncated: false,
            },
        ]
    }

    fn head() -> StartHead {
        StartHead {
            at: 1_793_000_000_000,
            previous_at: Some(1_792_999_000_000),
            baseline: false,
            build: Some(NumberMoved {
                from: Some(25770),
                to: Some(26100),
            }),
            game_build: None,
            counts: StartCounts {
                updated: 1,
                ..StartCounts::default()
            },
        }
    }

    fn resources(event: &BridgeEvent) -> (&[StartResource], u32, bool) {
        let BridgeEvent::StartChanges {
            resources,
            skipped,
            truncated,
            ..
        } = event
        else {
            panic!("not a startChanges event: {event:?}");
        };
        (resources, *skipped, *truncated)
    }

    #[test]
    fn start_changes_list_what_changed_with_versions_safe_for_a_console_command() {
        let event = start_changes(
            head(),
            [
                (
                    "qb-core".to_owned(),
                    StartChange::Updated,
                    Some("1.2.0".to_owned()),
                    Some("1.3.0".to_owned()),
                ),
                ("evil;quit".to_owned(), StartChange::Added, None, None),
                (
                    "shop".to_owned(),
                    StartChange::SameVersion,
                    Some("1.0 \"; quit\r\n".to_owned()),
                    Some("1.0".to_owned()),
                ),
            ],
        );

        assert_eq!(
            decode(&event.encode()),
            json!({
                "event": "startChanges",
                "payload": {
                    "at": 1_793_000_000_000_i64,
                    "previousAt": 1_792_999_000_000_i64,
                    "baseline": false,
                    "build": { "from": 25770, "to": 26100 },
                    "counts": {
                        "added": 0, "removed": 0, "updated": 1, "sameVersion": 0, "renamed": 0,
                        "moved": 0, "didNotStart": 0, "pending": 0
                    },
                    "resources": [
                        { "name": "qb-core", "change": "updated", "from": "1.2.0", "to": "1.3.0" },
                        { "name": "shop", "change": "sameVersion", "to": "1.0", "fromHidden": true }
                    ],
                    "skipped": 1,
                    "truncated": false
                }
            })
        );
    }

    #[test]
    fn start_changes_stay_within_what_the_console_takes() {
        let many = (0..1000).map(|index| {
            (
                format!("{index:0>64}"),
                StartChange::Updated,
                Some("v".repeat(32)),
                Some("w".repeat(32)),
            )
        });

        let event = start_changes(head(), many);

        let (listed, skipped, truncated) = resources(&event);
        assert!(truncated);
        assert_eq!(skipped, 0);
        assert_ne!(listed.len(), 0);
        let json = serde_json::to_vec(&event).unwrap();
        assert!(json.len() <= MAX_BRIDGE_JSON, "{} bytes", json.len());
        assert!(crate::stdin::allowed(&format!("observer_cmd {}", event.encode())));
        let one_more = start_changes(
            head(),
            (0..=listed.len()).map(|index| {
                (
                    format!("{index:0>64}"),
                    StartChange::Updated,
                    Some("v".repeat(32)),
                    Some("w".repeat(32)),
                )
            }),
        );
        assert_eq!(resources(&one_more).0.len(), listed.len());
    }

    #[test]
    fn names_and_versions_past_their_length_are_left_out() {
        let event = start_changes(
            head(),
            [
                ("n".repeat(65), StartChange::Added, None, None),
                (
                    "ok".to_owned(),
                    StartChange::Updated,
                    Some("1".repeat(33)),
                    Some(String::new()),
                ),
            ],
        );

        let (listed, skipped, _) = resources(&event);
        assert_eq!(skipped, 1);
        assert!(listed[0].from_hidden && listed[0].to_hidden);
        assert_eq!((listed[0].from.as_deref(), listed[0].to.as_deref()), (None, None));
    }

    fn decode(hex: &str) -> Value {
        let bytes: Vec<u8> = hex
            .as_bytes()
            .chunks(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[test]
    fn each_start_draws_a_name_that_says_nothing_of_observer() {
        let names: Vec<String> = (0..64).map(|_| draw_name().unwrap()).collect();

        for name in &names {
            assert!(is_folder(name), "{name}");
            assert!(!name.contains("observer"), "{name}");
            assert!(safe(name, 64, b"_"), "{name}");
            assert_eq!(names.iter().filter(|other| *other == name).count(), 1, "{name}");
        }
    }

    #[test]
    fn only_drawn_names_and_the_old_fixed_one_are_bridge_folders() {
        for name in ["observer", "sys_abcdefghijkl", "sys_234567zzzzzz"] {
            assert!(is_folder(name), "{name}");
        }
        for name in [
            "monitor",
            "chat",
            "Observer",
            "sys_",
            "sys_abcdefghijk",
            "sys_abcdefghijklm",
            "sys_abcdefghijk1",
            "sys_ABCDEFGHIJKL",
            "xys_abcdefghijkl",
        ] {
            assert!(!is_folder(name), "{name}");
        }
    }

    #[test]
    fn the_bridge_is_written_under_the_name_drawn_for_the_start() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path(), Flavour::Windows);
        let name = draw_name().unwrap();

        install(&layout, &name, &HashSet::new()).unwrap();

        let installed = layout.system_resources().join(&name);
        for (file, content) in FILES {
            assert_eq!(fs::read_to_string(installed.join(file)).unwrap(), content);
        }
        let manifest = FILES[0].1;
        assert!(manifest.contains("fx_version 'cerulean'"));
        assert!(manifest.contains("game 'common'"));
        assert!(!manifest.contains("name '"), "the manifest names the bridge");
    }

    #[test]
    fn a_server_sharing_the_build_keeps_its_bridge_when_another_starts() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path(), Flavour::Windows);
        let bridges = Bridges::default();
        let (first, second) = (Path::new("data"), Path::new("data/servers/test"));
        let (running, earlier) = (draw_name().unwrap(), draw_name().unwrap());
        install(&layout, &earlier, &bridges.claim(first, &[&earlier])).unwrap();
        install(&layout, &running, &bridges.claim(first, &[&running])).unwrap();

        let name = draw_name().unwrap();
        let kept = bridges.claim(second, &[&name]);
        install(&layout, &name, &kept).unwrap();

        assert_eq!(kept, HashSet::from([running.clone()]));
        let system = layout.system_resources();
        assert!(system.join(&running).is_dir(), "the other server's bridge stays");
        assert!(system.join(&name).is_dir());
        assert!(!system.join(&earlier).exists(), "a bridge no server holds goes");

        bridges.release(first);
        let last = draw_name().unwrap();
        install(&layout, &last, &bridges.claim(second, &[&last])).unwrap();
        assert!(!system.join(&running).exists(), "a removed server's bridge goes");
    }

    #[test]
    fn the_bridges_of_earlier_starts_are_removed_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path(), Flavour::Windows);
        let system = layout.system_resources();
        let earlier = draw_name().unwrap();
        install(&layout, &earlier, &HashSet::new()).unwrap();
        fs::write(system.join(&earlier).join("extra.lua"), "print('extra')").unwrap();
        for kept in ["monitor", "chat", "sys_not_a_bridge"] {
            fs::create_dir_all(system.join(kept)).unwrap();
            fs::write(system.join(kept).join("fxmanifest.lua"), "fx_version 'cerulean'").unwrap();
        }
        fs::create_dir_all(system.join("observer")).unwrap();
        fs::write(system.join("observer/server.lua"), FILES[1].1).unwrap();

        let name = draw_name().unwrap();
        install(&layout, &name, &HashSet::new()).unwrap();

        let mut folders: Vec<String> = fs::read_dir(&system)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        folders.sort();
        let mut expected = vec![
            "chat".to_owned(),
            "monitor".to_owned(),
            "sys_not_a_bridge".to_owned(),
            name,
        ];
        expected.sort();
        assert_eq!(folders, expected);
    }

    #[test]
    fn the_contract_version_matches_the_resource() {
        let lua = FILES[1].1;

        assert!(lua.contains(&format!("local CONTRACT_VERSION = {CONTRACT_VERSION}\n")));
    }

    #[test]
    fn the_resource_accepts_exactly_the_events_observer_can_send() {
        let lua = FILES[1].1;
        let events = every_event();

        for event in &events {
            assert!(lua.contains(&format!("    {} = true,\n", event.name())));
            assert_eq!(decode(&event.encode())["event"], event.name());
        }
        assert_eq!(lua.matches(" = true,\n").count(), events.len());
    }

    #[test]
    fn the_contract_documents_every_event_with_every_field_of_its_payload() {
        for event in every_event() {
            let wire = serde_json::to_value(&event).unwrap();
            let heading = format!("### `observer:{}`", event.name());
            let start = CONTRACT
                .find(&heading)
                .unwrap_or_else(|| panic!("CONTRACT.md has no section {heading}"));
            let section = &CONTRACT[start + heading.len()..];
            let section = &section[..section.find("\n#").unwrap_or(section.len())];

            assert!(CONTRACT.contains(&format!("| `observer:{}` |", event.name())));
            for field in wire["payload"].as_object().unwrap().keys() {
                assert!(
                    section.contains(&format!("| `{field}` |")),
                    "{heading} does not document `{field}`"
                );
            }
        }
        for reason in [
            StopReason::Stop,
            StopReason::Restart,
            StopReason::Scheduled,
            StopReason::Shutdown,
        ] {
            assert!(CONTRACT.contains(&format!("`{}`", reason.as_str())), "{reason:?}");
        }
        assert!(CONTRACT.contains(&format!("contract version **{CONTRACT_VERSION}**")));
    }

    #[test]
    fn resources_find_the_bridge_through_its_convar_and_never_by_a_fixed_name() {
        let lookup = format!("GetConvar('{NAME_CONVAR}', '')");

        assert!(CONTRACT.contains(&lookup));
        assert!(CONTRACT.contains(&format!("exports[{lookup}]:getContractVersion()")));
        assert!(EXAMPLE.contains(&lookup));
        for fixed in ["exports.observer", "'observer'", "\"observer\""] {
            assert!(!CONTRACT.contains(fixed), "the contract names the bridge {fixed}");
            assert!(!EXAMPLE.contains(fixed), "the example names the bridge {fixed}");
        }
    }

    #[test]
    fn the_example_resource_handles_every_event_the_bridge_raises() {
        let raised: Vec<&str> = FILES[1]
            .1
            .lines()
            .filter_map(|line| line.trim().strip_suffix(" = true,"))
            .collect();

        assert_eq!(raised.len(), every_event().len());
        for name in raised {
            assert!(
                EXAMPLE.contains(&format!("AddEventHandler('observer:{name}'")),
                "the example does not handle observer:{name}"
            );
        }
        assert!(EXAMPLE.contains(&format!("local CONTRACT_VERSION = {CONTRACT_VERSION}\n")));
        assert!(!EXAMPLE.contains("RegisterNetEvent("));
    }

    fn ban_event(player: Option<u32>) -> BanEvent {
        BanEvent {
            ban: "K7QM-2XPA".to_owned(),
            reason: "Aimbot".to_owned(),
            ends_at: Some(1_794_000_000_000),
            by: "maxime".to_owned(),
            name: Some("kaito".to_owned()),
            license: Some(format!("license:{}", "a".repeat(40))),
            player,
        }
    }

    fn kick_event() -> KickEvent {
        KickEvent {
            reason: "RDM".to_owned(),
            by: "maxime".to_owned(),
            cause: KickCause::Kick,
        }
    }

    fn txadmin_ban() -> TxAdminBan {
        TxAdminBan {
            author: "maxime".to_owned(),
            reason: "Aimbot".to_owned(),
            action_id: "K7QM-2XPA".to_owned(),
            expiration: Some(1_794_000_000),
            duration_input: "2 days".to_owned(),
            duration_translated: Some("2 days".to_owned()),
            target_net_id: Some(3),
            target_ids: vec![
                format!("license:{}", "a".repeat(40)),
                "discord:123456789012345678".to_owned(),
            ],
            target_hwids: vec![format!("4:{}", "ab".repeat(32))],
            target_name: "kaito".to_owned(),
            kick_message: "Banned".to_owned(),
        }
    }

    fn txadmin_revocation() -> TxAdminRevocation {
        TxAdminRevocation {
            action_id: "K7QM-2XPA".to_owned(),
            action_type: TxAdminAction::Ban,
            action_reason: "Aimbot".to_owned(),
            action_author: "maxime".to_owned(),
            player_name: Some("kaito".to_owned()),
            player_ids: vec![
                format!("license:{}", "a".repeat(40)),
                "discord:123456789012345678".to_owned(),
            ],
            player_hwids: vec![format!("4:{}", "ab".repeat(32))],
            revoked_by: "sarah".to_owned(),
        }
    }

    fn every_action() -> [BridgeAction; 10] {
        [
            BridgeAction::Verdict {
                request: 7,
                refusal: Some(Refusal {
                    message: "Banned".to_owned(),
                    event: Refused::Ban(ban_event(None)),
                }),
            },
            BridgeAction::Drop {
                player: 3,
                license: Some(LICENSE.to_owned()),
                message: "Banned".to_owned(),
                event: ban_event(Some(3)),
            },
            BridgeAction::Positions {
                every_ms: 2000,
                for_ms: 30_000,
            },
            BridgeAction::Entities {
                every_ms: 15_000,
                for_ms: 30_000,
            },
            BridgeAction::DeleteEntities {
                request: 4,
                epoch: 4210,
                deadline: 1_793_000_009,
                targets: vec![12, 3, 13, 8],
            },
            BridgeAction::Kick {
                players: vec![3],
                licenses: vec![LICENSE.to_owned()],
                all: false,
                message: "Kicked".to_owned(),
                event: kick_event(),
            },
            BridgeAction::Banned { event: txadmin_ban() },
            BridgeAction::Lifted {
                event: txadmin_revocation(),
            },
            BridgeAction::ServerName {
                name: Some("Aperture RP | maintenance".to_owned()),
            },
            BridgeAction::State(contract_state()),
        ]
    }

    fn contract_state() -> ContractState {
        ContractState {
            server: ServerHealth {
                state: HealthState::Degraded,
                since: 1_793_000_300_000,
                started_at: 1_793_000_000_000,
                problems: vec![HealthProblem::HttpLate],
            },
            next_restart: Some(UpcomingRestart {
                at: 1_793_010_000_000,
                reason: RestartSource::OneOff,
                warnings: vec![15, 5, 1],
                by: Some("alice".to_owned()),
                delayed_from: Some(1_793_009_000_000),
                message: Some("Garage update".to_owned()),
            }),
            maintenance: MaintenanceState {
                on: true,
                at: Some(1_793_000_100_000),
                by: Some("bob".to_owned()),
            },
            allowlist: AllowlistState { on: true },
        }
    }

    #[test]
    fn the_state_travels_whole_under_the_contract_s_names() {
        assert_eq!(
            decode(&BridgeAction::State(contract_state()).encode()),
            json!({
                "action": "state",
                "payload": {
                    "server": {
                        "state": "degraded",
                        "since": 1_793_000_300_000_i64,
                        "startedAt": 1_793_000_000_000_i64,
                        "problems": ["httpLate"]
                    },
                    "nextRestart": {
                        "at": 1_793_010_000_000_i64,
                        "reason": "oneOff",
                        "warnings": [15, 5, 1],
                        "by": "alice",
                        "delayedFrom": 1_793_009_000_000_i64,
                        "message": "Garage update"
                    },
                    "maintenance": { "on": true, "at": 1_793_000_100_000_i64, "by": "bob" },
                    "allowlist": { "on": true }
                }
            })
        );
        let quiet = ContractState {
            server: ServerHealth {
                state: HealthState::Online,
                problems: Vec::new(),
                ..contract_state().server
            },
            next_restart: None,
            maintenance: MaintenanceState {
                on: false,
                at: None,
                by: None,
            },
            allowlist: AllowlistState { on: false },
        };
        assert_eq!(
            decode(&BridgeAction::State(quiet).encode())["payload"],
            json!({
                "server": { "state": "online", "since": 1_793_000_300_000_i64, "startedAt": 1_793_000_000_000_i64 },
                "maintenance": { "on": false },
                "allowlist": { "on": false }
            })
        );
    }

    #[test]
    fn the_largest_state_fits_the_console_line() {
        let name = "n".repeat(64);
        let largest = BridgeAction::State(ContractState {
            server: ServerHealth {
                problems: vec![
                    HealthProblem::HttpLate,
                    HealthProblem::HeartbeatLate,
                    HealthProblem::MainThreadStalled,
                    HealthProblem::ProbeUnauthorized,
                    HealthProblem::WatchdogBark,
                ],
                ..contract_state().server
            },
            next_restart: Some(UpcomingRestart {
                warnings: vec![u32::MAX; observer_domain::schedule::MAX_WARNINGS],
                by: Some(name.clone()),
                message: Some("\u{1f600}".repeat(observer_domain::schedule::MAX_RESTART_MESSAGE_CHARS)),
                ..contract_state().next_restart.unwrap()
            }),
            maintenance: MaintenanceState {
                by: Some(name),
                ..contract_state().maintenance
            },
            allowlist: AllowlistState { on: true },
        });

        assert!(crate::stdin::allowed(&format!(
            "observer_cmd {}",
            largest.encode()
        )));
        assert_eq!(largest.clone().fitted(), largest);
    }

    /// The section of CONTRACT.md under `heading`, to the next of its level.
    fn section(heading: &str) -> &'static str {
        let start = CONTRACT
            .find(heading)
            .unwrap_or_else(|| panic!("CONTRACT.md has no section {heading}"));
        let section = &CONTRACT[start..];
        &section[..section[1..].find("\n## ").map_or(section.len(), |end| end + 1)]
    }

    #[test]
    fn the_contract_gives_every_field_of_the_state_and_every_problem() {
        let section = section("## Server state");
        let wire = serde_json::to_value(contract_state()).unwrap();
        for (part, fields) in wire.as_object().unwrap() {
            assert!(section.contains(&format!("`{part}`")), "{part}");
            for field in fields.as_object().unwrap().keys() {
                assert!(section.contains(&format!("| `{field}` |")), "{part}.{field}");
            }
        }
        for field in ["secondsRemaining", "changed"] {
            assert!(section.contains(&format!("| `{field}` |")), "{field}");
        }
        for problem in [
            HealthProblem::HttpLate,
            HealthProblem::HeartbeatLate,
            HealthProblem::MainThreadStalled,
            HealthProblem::ProbeUnauthorized,
            HealthProblem::WatchdogBark,
        ] {
            let name = serde_json::to_value(problem).unwrap();
            assert!(
                section.contains(&format!("`{}`", name.as_str().unwrap())),
                "{problem:?}"
            );
        }
        for state in ["online", "degraded", "stopping"] {
            assert!(section.contains(&format!("`{state}`")), "{state}");
        }
        let lua = FILES[1].1;
        assert!(lua.contains("TriggerEvent('observer:stateChanged', "));
        assert!(EXAMPLE.contains("AddEventHandler('observer:stateChanged'"));
        assert!(section.contains("### `observer:stateChanged`"));
    }

    #[test]
    fn an_unknown_state_reaches_resources_as_false_and_why() {
        let lua = FILES[1].1;
        let start = lua
            .find("local function statePart(name)")
            .expect("the bridge reads its state");
        let body = &lua[start..];
        let body = &body[..body
            .find(
                "
end
",
            )
            .expect("statePart ends")];

        assert!(body.contains("return false, 'unknown'"));
        // Another resource gets the answer packed as an array without holes: nil and why reach it
        // as nothing at all.
        assert!(!body.contains("return nil, '"), "{body}");
        let section = section("## Server state");
        assert!(section.contains("returns `false` and"), "{section}");
        assert!(section.contains("`'unknown'`"), "{section}");
        assert!(EXAMPLE.contains("if not server then"));
    }

    #[test]
    fn the_bridge_takes_a_stop_and_maintenance_into_the_state_before_it_raises_them() {
        let lua = FILES[1].1;
        let start = lua
            .find("RegisterCommand('observer_cmd'")
            .expect("the bridge takes Observer's commands");
        let command = &lua[start..];
        let raised = command
            .find("TriggerEvent('observer:' .. command.event")
            .expect("it raises the events");

        for taken in ["stateStopping()", "stateMaintenance(command.payload)"] {
            let at = command
                .find(taken)
                .unwrap_or_else(|| panic!("{taken} is not called"));
            assert!(at < raised, "{taken} comes after the event");
        }
        let told = command
            .find("stateChanged(moved)")
            .expect("observer:stateChanged follows");
        assert!(told > raised);
    }

    fn changed(kind: FileChangeKind, path: &str, to: Option<&str>) -> FolderChange {
        let split = |path: &str| path.split('/').map(str::to_owned).collect::<Vec<_>>();
        FolderChange {
            kind,
            path: split(path),
            to: to.map(split),
        }
    }

    fn files_head() -> FilesHead {
        FilesHead {
            server: "default".to_owned(),
            by: "+deploy".to_owned(),
            since: 1_793_000_000_000,
            at: 1_793_000_004_000,
        }
    }

    #[test]
    fn a_batch_of_changes_names_the_resources_it_reached_and_lists_its_paths() {
        let event = files_changed(
            &files_head(),
            &[
                changed(
                    FileChangeKind::Written,
                    "resources/[ox]/ox_inventory/client.lua",
                    None,
                ),
                changed(
                    FileChangeKind::Written,
                    "resources/[ox]/ox_inventory/client.lua",
                    None,
                ),
                changed(FileChangeKind::Written, "server.cfg", None),
                changed(
                    FileChangeKind::Renamed,
                    "resources/old.lua",
                    Some("resources/[maps]/harbour/old.lua"),
                ),
                changed(FileChangeKind::FolderCreated, "resources/[cars]", None),
                changed(FileChangeKind::FolderCreated, "resources/[cars]/zentorno", None),
                changed(FileChangeKind::Deleted, "resources/bad;quit/x.lua", None),
                changed(FileChangeKind::Deleted, "resources/spoof\u{202e}gol.txt/a", None),
            ],
        );

        assert_eq!(
            decode(&event.encode()),
            json!({
                "event": "filesChanged",
                "payload": {
                    "server": "default",
                    "by": "+deploy",
                    "since": 1_793_000_000_000_i64,
                    "at": 1_793_000_004_000_i64,
                    "resources": ["harbour", "ox_inventory", "zentorno"],
                    "changes": [
                        { "path": "resources/[ox]/ox_inventory/client.lua", "change": "written" },
                        { "path": "server.cfg", "change": "written" },
                        {
                            "path": "resources/old.lua",
                            "change": "renamed",
                            "to": "resources/[maps]/harbour/old.lua"
                        },
                        { "path": "resources/[cars]", "change": "folderCreated" },
                        { "path": "resources/[cars]/zentorno", "change": "folderCreated" },
                        { "path": "resources/bad;quit/x.lua", "change": "deleted" }
                    ],
                    "counts": {
                        "written": 3, "renamed": 1, "deleted": 2,
                        "folderCreated": 2, "folderRemoved": 0, "folderMoved": 0
                    },
                    "skipped": 3,
                    "truncated": false
                }
            })
        );
    }

    #[test]
    fn a_large_batch_stays_within_what_the_console_takes_resources_first() {
        let many: Vec<FolderChange> = (0..400)
            .map(|index| {
                changed(
                    FileChangeKind::Written,
                    &format!("resources/[pack]/{index:0>40}/stream/{index:0>60}.ytd"),
                    None,
                )
            })
            .collect();

        let event = files_changed(&files_head(), &many);

        let BridgeEvent::FilesChanged {
            resources,
            changes,
            counts,
            truncated,
            ..
        } = &event
        else {
            panic!("not filesChanged");
        };
        assert!(*truncated);
        assert_eq!(counts.written, 400);
        assert!(
            !resources.is_empty() && changes.is_empty(),
            "{} {}",
            resources.len(),
            changes.len()
        );
        assert!(serde_json::to_vec(&event).unwrap().len() <= MAX_BRIDGE_JSON);
        assert!(crate::stdin::allowed(&format!("observer_cmd {}", event.encode())));

        let few = files_changed(&files_head(), &many[..3]);
        let BridgeEvent::FilesChanged {
            changes, truncated, ..
        } = &few
        else {
            panic!("not filesChanged");
        };
        assert_eq!((changes.len(), *truncated), (3, false));
    }

    #[test]
    fn a_path_lies_in_the_resource_whose_folder_holds_it_past_the_categories() {
        let of = |path: &str, folder: bool| {
            let path: Vec<String> = path.split('/').map(str::to_owned).collect();
            resource_of(&path, folder).map(str::to_owned)
        };

        assert_eq!(of("resources/chat/server.lua", false).as_deref(), Some("chat"));
        assert_eq!(
            of("resources/[a]/[b]/chat/html/x.js", false).as_deref(),
            Some("chat")
        );
        assert_eq!(of("resources/[a]/chat", true).as_deref(), Some("chat"));
        assert_eq!(of("resources/[a]/chat", false), None, "a file in a category");
        assert_eq!(of("resources/[a]", true), None);
        assert_eq!(of("resources/node_modules/x/index.js", false), None);
        assert_eq!(of("resources/.git/HEAD", false), None);
        assert_eq!(of("server.cfg", false), None);
        assert_eq!(of("cache/files/chat/x", false), None);
        assert_eq!(of("resources", true), None);
    }

    #[test]
    fn the_most_entities_one_deletion_takes_fit_the_console_line() {
        let largest = BridgeAction::DeleteEntities {
            request: u32::MAX,
            epoch: i64::from(u32::MAX),
            deadline: 9_999_999_999,
            targets: [u32::from(u16::MAX), 0x7fff_ffff].repeat(observer_domain::entities::MAX_DELETE),
        };

        assert!(crate::stdin::allowed(&format!(
            "observer_cmd {}",
            largest.encode()
        )));
        assert_eq!(
            decode(&every_action()[4].encode()),
            json!({
                "action": "deleteEntities",
                "payload": { "request": 4, "epoch": 4210, "deadline": 1_793_000_009, "targets": [12, 3, 13, 8] }
            })
        );
        assert_eq!(
            decode(&every_action()[3].encode()),
            json!({ "action": "entities", "payload": { "everyMs": 15_000, "forMs": 30_000 } })
        );
    }

    #[test]
    fn the_resource_takes_exactly_the_actions_observer_can_send() {
        let lua = FILES[1].1;
        let start = lua
            .find(
                "local ACTIONS = {
",
            )
            .expect("the bridge has its actions");
        let actions = &lua[start..];
        let actions = &actions[..actions
            .find(
                "
}
",
            )
            .expect("the actions end")];

        for action in every_action() {
            assert!(actions.contains(&format!(
                "
    {} = function(payload)
",
                action.name()
            )));
            assert_eq!(decode(&action.encode())["action"], action.name());
        }
        assert_eq!(
            actions
                .matches(
                    " = function(payload)
"
                )
                .count(),
            every_action().len()
        );
        assert_eq!(
            decode(
                &BridgeAction::Verdict {
                    request: 9,
                    refusal: None
                }
                .encode()
            ),
            json!({ "action": "verdict", "payload": { "request": 9 } })
        );
        assert_eq!(
            decode(&BridgeAction::ServerName { name: None }.encode()),
            json!({ "action": "serverName", "payload": {} })
        );
    }

    fn maintenance_event() -> MaintenanceEvent {
        MaintenanceEvent {
            name: Some("kaito".to_owned()),
            license: Some(format!("license:{}", "a".repeat(40))),
        }
    }

    fn allowlist_event() -> AllowlistEvent {
        AllowlistEvent {
            request: Some("7KQ-2XP".to_owned()),
            name: Some("kaito".to_owned()),
            license: Some(format!("license:{}", "a".repeat(40))),
        }
    }

    #[test]
    fn a_refusal_says_what_refused_the_player_beside_what_it_carries() {
        assert_eq!(
            serde_json::to_value(Refused::Ban(ban_event(None))).unwrap(),
            json!({
                "cause": "ban", "ban": "K7QM-2XPA", "reason": "Aimbot", "endsAt": 1_794_000_000_000_i64,
                "by": "maxime", "name": "kaito", "license": format!("license:{}", "a".repeat(40)),
            })
        );
        assert_eq!(
            serde_json::to_value(Refused::Allowlist(allowlist_event())).unwrap(),
            json!({
                "cause": "allowlist", "request": "7KQ-2XP", "name": "kaito",
                "license": format!("license:{}", "a".repeat(40)),
            })
        );
        assert_eq!(
            serde_json::to_value(Refused::Allowlist(AllowlistEvent {
                request: None,
                name: None,
                license: None
            }))
            .unwrap(),
            json!({ "cause": "allowlist" })
        );
        assert_eq!(
            serde_json::to_value(Refused::Maintenance(maintenance_event())).unwrap(),
            json!({
                "cause": "maintenance", "name": "kaito",
                "license": format!("license:{}", "a".repeat(40)),
            })
        );
    }

    #[test]
    fn the_contract_and_the_example_cover_the_refusals_and_the_ban_with_every_field() {
        let events = [
            (
                "playerRefused",
                serde_json::to_value(Refused::Ban(ban_event(None))).unwrap(),
            ),
            (
                "playerRefused",
                serde_json::to_value(Refused::Allowlist(allowlist_event())).unwrap(),
            ),
            (
                "playerRefused",
                serde_json::to_value(Refused::Maintenance(maintenance_event())).unwrap(),
            ),
            ("playerBanned", serde_json::to_value(ban_event(Some(3))).unwrap()),
        ];
        for (name, wire) in events {
            if let Some(cause) = wire["cause"].as_str() {
                assert!(CONTRACT.contains(&format!("`{cause}`")), "{cause}");
            }
            let heading = format!("### `observer:{name}`");
            let start = CONTRACT
                .find(&heading)
                .unwrap_or_else(|| panic!("CONTRACT.md has no section {heading}"));
            let section = &CONTRACT[start + heading.len()..];
            let section = &section[..section
                .find(
                    "
#",
                )
                .unwrap_or(section.len())];

            assert!(CONTRACT.contains(&format!("| `observer:{name}` |")));
            assert!(FILES[1].1.contains(&format!("TriggerEvent('observer:{name}'")));
            assert!(EXAMPLE.contains(&format!("AddEventHandler('observer:{name}'")));
            for field in wire.as_object().unwrap().keys() {
                assert!(
                    section.contains(&format!("| `{field}` |")),
                    "{heading} does not document `{field}`"
                );
            }
        }
    }

    #[test]
    fn the_contract_and_the_example_cover_the_kick_event_with_every_field() {
        let mut wire = serde_json::to_value(kick_event()).unwrap();
        wire["player"] = json!(3);
        let heading = "### `observer:playerKicked`";
        let start = CONTRACT
            .find(heading)
            .unwrap_or_else(|| panic!("CONTRACT.md has no section {heading}"));
        let section = &CONTRACT[start + heading.len()..];
        let section = &section[..section.find("\n#").unwrap_or(section.len())];

        assert!(CONTRACT.contains("| `observer:playerKicked` |"));
        assert!(FILES[1].1.contains("TriggerEvent('observer:playerKicked'"));
        assert!(FILES[1].1.contains("copy.player = id"));
        assert!(EXAMPLE.contains("AddEventHandler('observer:playerKicked'"));
        for field in wire.as_object().unwrap().keys() {
            assert!(
                section.contains(&format!("| `{field}` |")),
                "{heading} does not document `{field}`"
            );
        }
        for cause in [KickCause::Kick, KickCause::KickAll] {
            let wire = serde_json::to_value(cause).unwrap();
            assert!(
                section.contains(&format!("`{}`", wire.as_str().unwrap())),
                "{cause:?}"
            );
        }
    }

    #[test]
    fn a_kick_names_its_players_or_everyone_and_never_both() {
        let kicks = BridgeAction::kicks(
            &[(3, Some(LICENSE.to_owned())), (12, None)],
            "Kicked".to_owned(),
            kick_event(),
        );
        let everyone = BridgeAction::kick_all(
            "Kicked".to_owned(),
            KickEvent {
                cause: KickCause::KickAll,
                ..kick_event()
            },
        );

        assert_eq!(kicks.len(), 1);
        assert_eq!(
            decode(&kicks[0].encode()),
            json!({
                "action": "kick",
                "payload": {
                    "players": [3, 12],
                    "licenses": [LICENSE, ""],
                    "message": "Kicked",
                    "event": { "reason": "RDM", "by": "maxime", "cause": "kick" }
                }
            })
        );
        assert_eq!(
            decode(&everyone.encode()),
            json!({
                "action": "kick",
                "payload": {
                    "all": true,
                    "message": "Kicked",
                    "event": { "reason": "RDM", "by": "maxime", "cause": "kickAll" }
                }
            })
        );
        assert_eq!(BridgeAction::kicks(&[], "Kicked".to_owned(), kick_event()), []);
    }

    #[test]
    fn a_long_list_of_players_is_kicked_in_as_many_actions_as_the_console_line_asks() {
        let players: Vec<(u32, Option<String>)> = (1..=2048)
            .map(|id| (id * 2_000_000, Some(format!("license:{id:040x}"))))
            .collect();
        let event = KickEvent {
            reason: "é".repeat(1500),
            ..kick_event()
        };

        let kicks = BridgeAction::kicks(&players, "\"".repeat(900), event);

        assert!(kicks.len() > 1);
        let mut listed: Vec<(u32, Option<String>)> = Vec::new();
        for kick in &kicks {
            assert!(crate::stdin::allowed(&format!("observer_cmd {}", kick.encode())));
            let BridgeAction::Kick {
                players,
                licenses,
                all,
                message,
                event,
            } = kick
            else {
                panic!("not a kick");
            };
            assert!(!all && !players.is_empty());
            assert_eq!(licenses.len(), players.len());
            assert_ne!(message, "");
            assert_ne!(event.reason, "");
            listed.extend(players.iter().copied().zip(licenses.iter().cloned().map(Some)));
        }
        assert_eq!(listed, players);
        let one_line = BridgeAction::kicks(&players[..20], "Kicked".to_owned(), kick_event());
        assert_eq!(one_line.len(), 1);
    }

    #[test]
    fn an_announcement_or_a_message_at_its_longest_fits_the_console_line() {
        let longest = "\u{1F697}".repeat(MAX_TEXT_CHARS);
        let by = "m".repeat(32);

        for event in [
            BridgeEvent::Announcement {
                message: longest.clone(),
                by: by.clone(),
            },
            BridgeEvent::DirectMessage {
                player: u32::MAX,
                license: Some(LICENSE.to_owned()),
                message: longest.clone(),
                by: by.clone(),
            },
            BridgeEvent::Announcement {
                message: "\n".repeat(MAX_TEXT_CHARS),
                by,
            },
        ] {
            assert!(
                crate::stdin::allowed(&format!("observer_cmd {}", event.encode())),
                "{} bytes",
                event.encode().len() / 2
            );
        }
    }

    #[test]
    fn a_ban_is_told_to_txadmin_s_listeners_under_txadmin_s_own_names() {
        let temporary = BridgeAction::Banned { event: txadmin_ban() };
        let permanent = BridgeAction::Banned {
            event: TxAdminBan {
                expiration: None,
                duration_input: TxAdminBan::duration(None),
                duration_translated: None,
                target_net_id: None,
                target_ids: vec!["discord:123456789012345678".to_owned()],
                target_hwids: Vec::new(),
                target_name: "identifiers".to_owned(),
                ..txadmin_ban()
            },
        };

        assert_eq!(
            decode(&temporary.encode()),
            json!({
                "action": "banned",
                "payload": { "event": {
                    "author": "maxime",
                    "reason": "Aimbot",
                    "actionId": "K7QM-2XPA",
                    "expiration": 1_794_000_000,
                    "durationInput": "2 days",
                    "durationTranslated": "2 days",
                    "targetNetId": 3,
                    "targetIds": [format!("license:{}", "a".repeat(40)), "discord:123456789012345678"],
                    "targetHwids": [format!("4:{}", "ab".repeat(32))],
                    "targetName": "kaito",
                    "kickMessage": "Banned"
                } }
            })
        );
        assert_eq!(
            decode(&permanent.encode())["payload"]["event"],
            json!({
                "author": "maxime",
                "reason": "Aimbot",
                "actionId": "K7QM-2XPA",
                "expiration": false,
                "durationInput": "permanent",
                "targetIds": ["discord:123456789012345678"],
                "targetHwids": [],
                "targetName": "identifiers",
                "kickMessage": "Banned"
            })
        );
    }

    #[test]
    fn a_ban_s_length_reads_in_the_words_txadmin_s_panel_sends() {
        for (minutes, words) in [
            (None, "permanent"),
            (Some(60), "1 hour"),
            (Some(120), "2 hours"),
            (Some(24 * 60), "1 day"),
            (Some(3 * 24 * 60), "3 days"),
            (Some(7 * 24 * 60), "1 week"),
            (Some(14 * 24 * 60), "2 weeks"),
            (Some(30 * 24 * 60), "1 month"),
            (Some(365 * 24 * 60), "365 days"),
            (Some(90), "90 minutes"),
            (Some(1), "1 minute"),
        ] {
            assert_eq!(TxAdminBan::duration(minutes), words, "{minutes:?}");
        }
    }

    #[test]
    fn a_ban_told_to_txadmin_loses_tokens_then_identifiers_to_fit_the_console_line() {
        let token = |n: u32| format!("4:{n:064x}");
        let mut event = txadmin_ban();
        event.target_hwids = (0..200).map(token).collect();
        let many_tokens = BridgeAction::Banned { event: event.clone() }.fitted();
        event.target_ids = (0..64).map(|n| format!("discord:{n:018}")).collect();
        event.kick_message = "é".repeat(600);
        let many_of_both = BridgeAction::Banned { event }.fitted();

        let (BridgeAction::Banned { event: tokens_cut }, BridgeAction::Banned { event: both_cut }) =
            (&many_tokens, &many_of_both)
        else {
            panic!("not bans");
        };
        for fitted in [&many_tokens, &many_of_both] {
            assert!(crate::stdin::allowed(&format!(
                "observer_cmd {}",
                fitted.encode()
            )));
        }
        assert_eq!(tokens_cut.target_ids, txadmin_ban().target_ids);
        assert!((1..200).contains(&tokens_cut.target_hwids.len()));
        assert_eq!(tokens_cut.target_hwids[0], token(0));
        assert_eq!(both_cut.target_hwids, Vec::<String>::new());
        assert!((1..64).contains(&both_cut.target_ids.len()));
        assert_eq!(both_cut.target_ids[0], format!("discord:{:018}", 0));
        assert_eq!(both_cut.kick_message, "é".repeat(600));
    }

    #[test]
    fn a_lifted_ban_is_told_to_txadmin_s_listeners_under_txadmin_s_own_names() {
        let named = BridgeAction::Lifted {
            event: txadmin_revocation(),
        };
        let unnamed = BridgeAction::Lifted {
            event: TxAdminRevocation {
                player_name: None,
                player_ids: vec!["discord:123456789012345678".to_owned()],
                player_hwids: Vec::new(),
                ..txadmin_revocation()
            },
        };

        assert_eq!(
            decode(&named.encode()),
            json!({
                "action": "lifted",
                "payload": { "event": {
                    "actionId": "K7QM-2XPA",
                    "actionType": "ban",
                    "actionReason": "Aimbot",
                    "actionAuthor": "maxime",
                    "playerName": "kaito",
                    "playerIds": [format!("license:{}", "a".repeat(40)), "discord:123456789012345678"],
                    "playerHwids": [format!("4:{}", "ab".repeat(32))],
                    "revokedBy": "sarah"
                } }
            })
        );
        assert_eq!(
            decode(&unnamed.encode())["payload"]["event"]["playerName"],
            json!(false)
        );
    }

    #[test]
    fn a_lifted_ban_told_to_txadmin_loses_tokens_then_identifiers_to_fit_the_console_line() {
        let mut event = txadmin_revocation();
        event.player_hwids = (0..200).map(|n| format!("4:{n:064x}")).collect();
        event.player_ids = (0..64).map(|n| format!("discord:{n:018}")).collect();
        event.action_reason = "é".repeat(200);

        let fitted = BridgeAction::Lifted { event }.fitted();

        assert!(crate::stdin::allowed(&format!(
            "observer_cmd {}",
            fitted.encode()
        )));
        let BridgeAction::Lifted { event } = fitted else {
            panic!("not a lift");
        };
        assert_eq!(event.player_hwids, Vec::<String>::new());
        assert!((1..64).contains(&event.player_ids.len()));
        assert_eq!(event.player_ids[0], format!("discord:{:018}", 0));
        assert_eq!(event.action_reason, "é".repeat(200));
    }

    #[test]
    fn the_contract_names_every_field_of_txadmin_s_ban_events() {
        for (name, wire) in [
            ("playerBanned", serde_json::to_value(txadmin_ban()).unwrap()),
            (
                "actionRevoked",
                serde_json::to_value(txadmin_revocation()).unwrap(),
            ),
        ] {
            let start = CONTRACT
                .find(&format!("`txAdmin:events:{name}` |"))
                .unwrap_or_else(|| panic!("CONTRACT.md does not map txAdmin's {name}"));
            let row = &CONTRACT[start..];
            let row = &row[..row.find('\n').unwrap_or(row.len())];

            assert!(
                FILES[1]
                    .1
                    .contains(&format!("txadminEvent('txAdmin:events:{name}', payload)")),
                "the bridge does not raise txAdmin's {name}"
            );
            for field in wire.as_object().unwrap().keys() {
                assert!(
                    row.contains(&format!("`{field}`")),
                    "CONTRACT.md does not name {name}'s `{field}`"
                );
            }
        }
    }

    #[test]
    fn an_action_is_cut_to_fit_the_console_line() {
        let mut event = ban_event(Some(3));
        event.reason = "r".repeat(3000);
        let long = BridgeAction::Drop {
            player: 3,
            license: None,
            message: "é".repeat(2000),
            event,
        };

        let fitted = long.fitted();
        let named = BridgeAction::Verdict {
            request: 7,
            refusal: Some(Refusal {
                message: "Ask the staff: 7KQ-2XP".to_owned(),
                event: Refused::Allowlist(AllowlistEvent {
                    name: Some("é".repeat(3000)),
                    ..allowlist_event()
                }),
            }),
        }
        .fitted();

        assert!(crate::stdin::allowed(&format!(
            "observer_cmd {}",
            fitted.encode()
        )));
        let BridgeAction::Drop { message, event, .. } = fitted else {
            panic!("not a drop");
        };
        assert_ne!(message, "");
        assert!(message.chars().all(|c| c == 'é'));
        assert_ne!(event.reason, "");
        assert_eq!(every_action()[0].clone().fitted(), every_action()[0]);
        assert!(crate::stdin::allowed(&format!("observer_cmd {}", named.encode())));
        let BridgeAction::Verdict {
            refusal: Some(refusal),
            ..
        } = named
        else {
            panic!("not a refusal");
        };
        assert_eq!(refusal.message, "Ask the staff: 7KQ-2XP");
    }

    #[test]
    fn the_contract_and_the_example_call_every_export_of_the_bridge() {
        let exports: Vec<&str> = FILES[1]
            .1
            .lines()
            .filter_map(|line| Some(line.strip_prefix("exports('")?.split_once('\'')?.0))
            .collect();

        assert_eq!(
            exports,
            [
                "getContractVersion",
                "setPlayerLabel",
                "clearPlayerLabel",
                "log",
                "holdShutdown",
                "releaseShutdown",
                "getServerState",
                "getNextRestart",
                "getMaintenance",
                "getAllowlist"
            ]
        );
        for export in exports {
            let call = format!("]:{export}(");
            assert!(CONTRACT.contains(&call), "CONTRACT.md does not show {export}");
            assert!(EXAMPLE.contains(&call), "the example does not call {export}");
        }
    }

    #[test]
    fn the_contract_gives_the_label_fields_and_limits_the_bridge_and_observer_check() {
        let lua = FILES[1].1;
        let start = CONTRACT
            .find("## Player labels")
            .expect("CONTRACT.md documents labels");
        let section = &CONTRACT[start..];
        let section = &section[..section[1..].find("\n## ").map_or(section.len(), |end| end + 1)];

        for (field, max, constant) in [
            ("name", MAX_LABEL_NAME_CHARS, "LABEL_NAME_MAX"),
            ("id", MAX_LABEL_ID_CHARS, "LABEL_ID_MAX"),
        ] {
            assert!(lua.contains(&format!("label.{field}, {constant})")), "{field}");
            assert!(lua.contains(&format!("local {constant} = {max}\n")), "{constant}");
            assert!(section.contains(&format!("| `{field}` |")), "{field}");
            assert!(section.contains(&format!("up to {max} characters")), "{field}");
        }
        for refusal in ["notConnected", "invalid", "tooLong"] {
            assert!(lua.contains(&format!("'{refusal}'")), "{refusal}");
            assert!(section.contains(&format!("`{refusal}`")), "{refusal}");
        }
    }

    #[test]
    fn the_contract_gives_the_log_limits_the_bridge_and_observer_check() {
        use observer_domain::logs::{
            MAX_CHANNEL_CHARS, MAX_FIELD_KEY_CHARS, MAX_FIELD_VALUE_CHARS, MAX_FIELDS, MAX_TEXT_CHARS,
        };
        let lua = FILES[1].1;
        let start = CONTRACT
            .find("## Log channels")
            .expect("CONTRACT.md documents the log channels");
        let section = &CONTRACT[start..];
        let section = &section[..section[1..]
            .find(
                "
## ",
            )
            .map_or(section.len(), |end| end + 1)];

        for (constant, max, words) in [
            (
                "LOG_CHANNEL_MAX",
                MAX_CHANNEL_CHARS,
                "up to {} characters. A channel",
            ),
            ("LOG_TEXT_MAX", MAX_TEXT_CHARS, "up to {} characters, line breaks"),
            ("LOG_FIELDS_MAX", MAX_FIELDS, "Up to {} fields"),
            (
                "LOG_FIELD_KEY_MAX",
                MAX_FIELD_KEY_CHARS,
                "a name of up to {} characters",
            ),
            (
                "LOG_FIELD_VALUE_MAX",
                MAX_FIELD_VALUE_CHARS,
                "a value of up to {}",
            ),
        ] {
            assert!(
                lua.contains(&format!(
                    "local {constant} = {max}
"
                )),
                "{constant}"
            );
            assert!(
                section.contains(&words.replace("{}", &max.to_string())),
                "{constant}"
            );
        }
        for refusal in ["invalid", "tooFast"] {
            assert!(lua.contains(&format!("return false, '{refusal}'")), "{refusal}");
            assert!(section.contains(&format!("`{refusal}`")), "{refusal}");
        }
    }

    #[test]
    fn the_contract_gives_the_holds_refusals_and_the_bridge_keeps_as_many_holders_as_observer() {
        let lua = FILES[1].1;
        let start = CONTRACT
            .find("## Holding a stop")
            .expect("CONTRACT.md documents holding a stop");
        let section = &CONTRACT[start..];
        let section = &section[..section[1..].find("\n## ").map_or(section.len(), |end| end + 1)];

        assert!(lua.contains(&format!("local HOLDS_MAX = {MAX_HOLDERS}\n")));
        assert!(section.contains(&format!("{MAX_HOLDERS} resources")));
        for refusal in ["invalid", "tooMany", "notStopping", "notHeld"] {
            assert!(lua.contains(&format!("return false, '{refusal}'")), "{refusal}");
            assert!(section.contains(&format!("`{refusal}`")), "{refusal}");
        }
        for field in ["delayMs", "maxDelayMs"] {
            assert!(section.contains(&format!("`{field}`")), "{field}");
        }
        assert!(lua.contains("report('holds', {"));
    }

    #[test]
    fn a_holds_report_tells_who_holds_the_stop_and_who_stopped() {
        let report = |payload: Value| {
            Report::from_trace(
                &TraceKind::Script {
                    resource: BRIDGE.to_owned(),
                    payload,
                },
                BRIDGE,
            )
        };

        assert_eq!(
            report(json!({
                "type": "observer", "kind": "holds", "stopping": true,
                "holding": ["qb-inventory"], "stopped": ["garage"]
            })),
            Some(Report::Holds {
                stopping: true,
                holding: vec!["qb-inventory".to_owned()],
                stopped: vec!["garage".to_owned()],
            })
        );
        // No one holds: the bridge leaves an empty list out.
        assert_eq!(
            report(json!({ "type": "observer", "kind": "holds", "stopping": false })),
            Some(Report::Holds {
                stopping: false,
                holding: Vec::new(),
                stopped: Vec::new(),
            })
        );
    }

    #[test]
    fn a_holders_name_loses_its_control_characters_and_what_passes_its_length() {
        assert_eq!(holder_name("qb-inventory").as_deref(), Some("qb-inventory"));
        assert_eq!(
            holder_name("bad\u{1b}[31m\r\nname").as_deref(),
            Some("bad[31mname")
        );
        assert_eq!(holder_name(&"n".repeat(80)).map(|name| name.len()), Some(64));
        assert_eq!(holder_name(" \t\n"), None);
    }

    #[test]
    fn an_event_travels_as_lowercase_hex_json() {
        let event = BridgeEvent::ShuttingDown {
            delay_ms: 5000,
            max_delay_ms: 60_000,
            reason: StopReason::Restart,
            by: "alice\";\r\n\\".to_owned(),
            message: None,
        };

        let hex = event.encode();

        assert!(
            hex.bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        );
        assert_eq!(
            decode(&hex),
            json!({
                "event": "shuttingDown",
                "payload": {
                    "delayMs": 5000, "maxDelayMs": 60000, "reason": "restart", "by": "alice\";\r\n\\"
                }
            })
        );
    }

    const BRIDGE: &str = "sys_k3jx7qmw2pza";

    #[test]
    fn reports_come_only_from_the_bridge_of_this_start() {
        let trace = |resource: &str, payload: Value| TraceKind::Script {
            resource: resource.to_owned(),
            payload,
        };

        assert_eq!(
            Report::from_trace(
                &trace(BRIDGE, json!({ "type": "observer", "kind": "hb" })),
                BRIDGE
            ),
            Some(Report::Heartbeat)
        );
        assert_eq!(
            Report::from_trace(
                &trace(
                    BRIDGE,
                    json!({ "type": "observer", "kind": "ready", "contractVersion": 1 })
                ),
                BRIDGE
            ),
            Some(Report::Ready {
                contract_version: Some(1)
            })
        );
        assert_eq!(
            Report::from_trace(
                &trace(
                    BRIDGE,
                    json!({ "type": "observer", "kind": "heap", "heapUsed": 10, "heapTotal": 20, "rss": 30, "external": 1 })
                ),
                BRIDGE
            ),
            Some(Report::Heap {
                heap_used: 10,
                heap_total: 20,
                rss: 30,
                external: 1
            })
        );
        for impostor in ["mischief", "observer", "sys_aaaaaaaaaaaa"] {
            assert_eq!(
                Report::from_trace(
                    &trace(impostor, json!({ "type": "observer", "kind": "hb" })),
                    BRIDGE
                ),
                None,
                "{impostor}"
            );
        }
        assert_eq!(
            Report::from_trace(&trace(BRIDGE, json!({ "type": "other", "kind": "hb" })), BRIDGE),
            None
        );
    }

    #[test]
    fn a_page_of_the_resource_list_is_read_with_what_each_manifest_says() {
        let page = Report::from_trace(
            &TraceKind::Script {
                resource: BRIDGE.to_owned(),
                payload: json!({
                    "type": "observer",
                    "kind": "resource_list",
                    "list": 2,
                    "page": 1,
                    "last": false,
                    "resources": [
                        {
                            "name": "ox_inventory",
                            "state": "started",
                            "path": "C:/srv/resources//[ox]/ox_inventory",
                            "version": "2.44.1",
                            "needs": ["/onesync", "ox_lib"],
                            "provides": ["inventory"]
                        },
                        { "name": "taxi", "state": "stopped" }
                    ]
                }),
            },
            BRIDGE,
        );

        assert_eq!(
            page,
            Some(Report::ResourceList {
                number: 2,
                page: 1,
                last: false,
                resources: vec![
                    Reported {
                        name: "ox_inventory".to_owned(),
                        state: "started".to_owned(),
                        path: Some("C:/srv/resources//[ox]/ox_inventory".to_owned()),
                        version: Some("2.44.1".to_owned()),
                        needs: vec!["/onesync".to_owned(), "ox_lib".to_owned()],
                        provides: vec!["inventory".to_owned()],
                    },
                    Reported {
                        name: "taxi".to_owned(),
                        state: "stopped".to_owned(),
                        ..Reported::default()
                    },
                ],
            })
        );
    }

    #[test]
    fn the_resource_reports_the_list_once_the_cfg_has_run_and_after_each_refresh() {
        let lua = FILES[1].1;

        assert!(lua.contains("report('resource_list', { list = list, page = page, last = page == pages"));
        assert!(lua.contains("    reportResourceList()\n    reportPlayers()\n"));
        assert!(lua.contains("AddEventHandler('onResourceListRefresh', function()"));
        for native in [
            "GetResourceState(name)",
            "GetResourcePath(name)",
            "GetResourceMetadata(name, 'version', 0)",
            "'dependency', 'dependencie'",
            "'provide'",
        ] {
            assert!(lua.contains(native), "{native}");
        }
    }

    #[test]
    fn a_resources_report_carries_its_starts_and_stops_when_it_has_some() {
        let report = |payload: Value| {
            Report::from_trace(
                &TraceKind::Script {
                    resource: BRIDGE.to_owned(),
                    payload,
                },
                BRIDGE,
            )
        };

        assert_eq!(
            report(json!({
                "type": "observer",
                "kind": "resources",
                "started": ["chat", "qb-core"],
                "events": [["qb-core", "stop"], ["qb-core", "start"]],
                "dropped": 2
            })),
            Some(Report::Resources {
                started: vec!["chat".to_owned(), "qb-core".to_owned()],
                events: vec![
                    ("qb-core".to_owned(), "stop".to_owned()),
                    ("qb-core".to_owned(), "start".to_owned())
                ],
                dropped: 2
            })
        );
        assert_eq!(
            report(json!({ "type": "observer", "kind": "resources", "started": ["chat"] })),
            Some(Report::Resources {
                started: vec!["chat".to_owned()],
                events: Vec::new(),
                dropped: 0
            })
        );
    }
}
