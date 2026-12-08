//! The server's cfg as FXServer runs it: the files `exec` reaches, what they set, and what in them
//! works against Observer. The setup's report and the warnings of each launch come from this one
//! scan. The setup's reads stay inside the data folder, and no scan writes: the cfg is the owner's.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, UdpSocket};
use std::ops::RangeInclusive;
use std::path::{Component, Path, PathBuf, Prefix};

use observer_domain::convars::{self, CfgConvar, CfgSetCommand};
use observer_domain::edition::{Edition, ServerProgram};
use observer_domain::enhanced;
use observer_domain::files::Executed;
use observer_domain::launch::{ExtraArgument, MAX_TEXT_CHARS, OneSync};
use observer_domain::server_data::{
    CfgFacts, CfgFile, CfgFileState, CfgFinding, Endpoint, EndpointProtocol, FindingKind, FindingParams,
    Game, LicenceState, Severity,
};

use crate::console::mask;
use crate::server_data::Resources;
use crate::{bridge, command, views};

/// The largest file the scan reads, the cfg or one it runs.
pub const MAX_BYTES: u64 = 1024 * 1024;
/// How deep `exec` is followed, the cfg being 0.
const EXEC_DEPTH: usize = 5;
/// The most files one scan reads, the cfg included.
const MAX_FILES: usize = 32;
/// The most `exec` targets one scan looks up on disk, files read again or missing included.
const MAX_LOOKUPS: usize = 256;
/// The most files a report names, read or not.
const MAX_LISTED: usize = 64;
const MAX_ENDPOINTS: usize = 16;
/// The endpoint commands compared, each with those before it, and paired; past them, a cfg adds
/// more than any server listens on, and the rest are only checked alone.
const MAX_COMPARED_ENDPOINTS: usize = 64;
/// Findings of one kind past this are left out; missing resources past it are counted instead.
const MAX_PER_KIND: usize = 20;
/// The missing names told apart; past them, a cfg starts more than any server holds, and the
/// count of the rest is a floor.
const MAX_MISSING_NAMES: usize = 5000;
const MAX_HOSTNAME_CHARS: usize = 128;
/// The longest word of the cfg a finding quotes.
const MAX_WORD_CHARS: usize = 64;
/// The most convar settings one scan lists, and the longest name it keeps.
const MAX_CONVARS: usize = 1000;
const MAX_POOL_INCREASES: usize = 256;
const MAX_CONVAR_NAME_CHARS: usize = 255;
/// Entries of the build's `system_resources` read.
const MAX_SYSTEM_RESOURCES: usize = 200;
/// The most memory the resource commands of one scan take, names and files included: a few
/// hundred kilobytes hold the cfg of the largest server, and the 32 files read could hold more.
const MAX_RESOURCE_COMMAND_BYTES: usize = 4 * 1024 * 1024;
/// No file system FXServer runs on names a folder with more characters: a longer resource name
/// starts nothing, nor does a longer category.
const MAX_RESOURCE_NAME_CHARS: usize = 255;
pub(crate) const MAX_PLAYERS: RangeInclusive<u32> = 1..=2048;
/// Above this, FXServer needs OneSync.
const PLAYERS_WITHOUT_ONESYNC: u32 = 32;
/// txAdmin's port and the ones after it, which a txAdmin on the same host takes.
pub(crate) const TXADMIN_PORTS: RangeInclusive<u16> = 40120..=40150;
const MONITOR_NAMES: [&str; 3] = ["monitor", "txadmin", "txadminclient"];
/// The convars Observer sets on every launch, through argv or stdin.
const OBSERVER_CONVARS: [&str; 7] = [
    "onesync",
    "observer_txadmin_events",
    bridge::NAME_CONVAR,
    "sv_prometheusBasicAuthUser",
    "sv_prometheusBasicAuthPassword",
    "sv_playersToken",
    views::KEY_CONVAR,
];
/// Command line syntax, which FXServer does not run from a cfg.
const PLUS_COMMANDS: [&str; 4] = ["+set", "+setr", "+sets", "+exec"];
/// The line txAdmin writes above each line of the cfg it comments out.
const TXADMIN_MARK: &str = "## [txAdmin CFG validator]";

/// What the scan knows besides the files.
#[derive(Debug, Clone)]
pub struct Context {
    /// The panel's address, whose port FXServer must leave alone.
    pub panel: Option<SocketAddr>,
    /// The endpoints the cfgs of the other servers of this Observer add, which this one must
    /// leave to them.
    pub others: Vec<OtherEndpoint>,
    /// The game the chain should run, and for Enhanced what cfx-server reads otherwise.
    pub edition: Edition,
    /// What FXServer runs with: more than 32 players need OneSync.
    pub onesync: OneSync,
    /// Binds each endpoint to see whether it is free, which only says something while FXServer,
    /// which holds them, is stopped.
    pub probe_ports: bool,
    /// The selected build's `system_resources`, which the cfg may start too. Without one, the
    /// system resources every measured build of the edition's program holds.
    pub system_resources: Option<PathBuf>,
    /// Reads the files `exec` reaches outside the data folder too, as FXServer runs them: at launch,
    /// where they may add the endpoint health is probed on. The setup's checks leave them unread:
    /// the folder they check comes from a request.
    pub follow_outside: bool,
    /// Lists what the chain sets when given: every `set` and its kin, and a convar's name alone
    /// followed by a value when the name is in the catalog or among these, which the command line
    /// creates before the cfg runs. FXServer reads any other such line as a command.
    pub convars: Option<Vec<String>>,
    /// The launch settings' extra arguments, each a `+set` FXServer applies before it runs the cfg:
    /// the scan reads them first, as the chain's own settings, and the cfg's own win.
    pub arguments: Vec<ExtraArgument>,
}

/// An endpoint the cfg of another server of this Observer adds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherEndpoint {
    pub protocol: EndpointProtocol,
    pub address: SocketAddr,
    /// The other server's name.
    pub server: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scan {
    pub files: Vec<CfgFile>,
    pub facts: CfgFacts,
    pub findings: Vec<CfgFinding>,
    /// The first `endpoint_add_tcp`, reached from this host: where health is probed.
    pub endpoint: Option<SocketAddr>,
    /// The resources the chain starts, in lower case, each once, in the order first started.
    pub started: Vec<String>,
    /// Every command that starts or stops resources, in the order FXServer runs them: those of a
    /// file `exec` reaches come where it is run. Which resources end up started is left to the
    /// reader, who knows the folder's resources and their dependencies.
    pub resource_commands: Vec<ResourceCommand>,
    /// Whether `resource_commands` holds every one the chain runs: false when a file FXServer may
    /// run was left unread, or once the list took all the memory it may.
    pub resource_commands_complete: bool,
    /// The `mysql_connection_string` the chain sets last, which the backups dump.
    pub database: Option<ConnectionString>,
    /// What the chain sets, in the order FXServer runs it, when the context asks for it.
    pub convars: Vec<CfgConvar>,
    /// Whether `convars` holds every setting: false when a file FXServer may run was left unread,
    /// or past `MAX_CONVARS`.
    pub convars_complete: bool,
    /// Where FXServer opens each file the chain runs, the cfg included, whether a file is there or
    /// not: the path as written from the data folder, and where it resolves when it does.
    pub runs: Vec<PathBuf>,
    /// Whether `runs` holds every file the chain may run.
    pub runs_known: RunsKnown,
    /// Every `increase_pool_size` with a pool and a whole number, in the order FXServer runs them.
    pub pool_increases: Vec<PoolIncrease>,
}

/// How much of a chain [`Scan::runs`] holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunsKnown {
    Whole,
    /// A file FXServer may run was left unread: past the depth, a resource's, outside, too large.
    Partial,
    /// A file of the chain is there but could not be read, which may pass: what it runs is known once
    /// it is read.
    Unreadable,
}

/// An `increase_pool_size` as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolIncrease {
    /// As written: FXServer keys the pools by their exact name.
    pub pool: String,
    pub increase: u32,
}

impl Scan {
    /// What the chain adds to `pool`, as FXServer keeps it (`InitConnectMethod.cpp`): the last
    /// increase within `limit`, since one past it is refused and leaves the one before; 0 when none.
    pub fn pool_increase(&self, pool: &str, limit: u32) -> u32 {
        self.pool_increases
            .iter()
            .rev()
            .find(|written| written.pool == pool && written.increase <= limit)
            .map_or(0, |written| written.increase)
    }
}

/// The value of `mysql_connection_string`. It holds the database's password, so it prints as
/// `[REDACTED]` and is kept apart from the facts the panel reads.
#[derive(Clone, PartialEq, Eq)]
pub struct ConnectionString(String);

impl ConnectionString {
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for ConnectionString {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[REDACTED]")
    }
}

/// A command that starts or stops resources, written the way FXServer runs one: with exactly one
/// argument, which is not empty. FXServer refuses any other number of arguments. A name longer
/// than any folder's is left out: it names nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceCommand {
    pub verb: ResourceVerb,
    /// The argument as written, since FXServer's resource names are case-sensitive. A name in
    /// brackets, `[maps]`, is a category: every resource with that folder on its path.
    pub name: String,
    /// The file of the chain the command is written in, named as the scan's files are.
    pub file: String,
    pub line: u32,
}

/// What a [`ResourceCommand`] does, from `ServerResources.cpp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceVerb {
    /// Starts the resource, or each one of a category, after the dependencies it names.
    Start,
    /// Starts as `Start` does. Once the cfg has run it restarts a resource already started; while
    /// the cfg runs, as in this scan, it leaves one alone.
    Ensure,
    /// Stops then starts a resource that was started, which puts it last among those started; the
    /// resources that depend on it stop and stay stopped. A category is not expanded: no resource
    /// is named that way, so nothing happens.
    Restart,
    /// Stops the resource, or each one of a category, and the resources that depend on it.
    Stop,
}

#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("not a file")]
    NotAFile,
    #[error("over 1 MiB")]
    TooLarge,
}

/// Reads a cfg as the scan reads every file: at most 1 MiB, bytes that are not UTF-8 replaced,
/// since FXServer reads bytes.
pub fn read(path: &Path) -> Result<String, ReadError> {
    let metadata = fs::metadata(path)?;
    if !metadata.is_file() {
        return Err(ReadError::NotAFile);
    }
    if metadata.len() > MAX_BYTES {
        return Err(ReadError::TooLarge);
    }
    let mut bytes = Vec::new();
    // One byte past the limit tells a file that grew since its size was read.
    let read = File::open(path)?.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if u64::try_from(read).unwrap_or(u64::MAX) > MAX_BYTES {
        return Err(ReadError::TooLarge);
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Scans `text`, the cfg `cfg_file` of `data`, and the files it runs. `resources` is what the walk
/// of the folder found, which the cfg starts.
pub fn scan(data: &Path, cfg_file: &str, text: &str, resources: &Resources, context: &Context) -> Scan {
    let mut scanner = Scanner {
        data,
        root: fs::canonicalize(data).ok(),
        context,
        resources,
        system: system_names(context),
        files: Vec::new(),
        read: HashSet::new(),
        looked_up: 0,
        unchecked: false,
        findings: Vec::new(),
        found: HashMap::new(),
        endpoints: Vec::new(),
        endpoints_written: 0,
        health: None,
        missing: HashSet::new(),
        licence: None,
        max_clients: None,
        game: None,
        onesync: None,
        hostname: None,
        game_build: None,
        game_build_at: None,
        started: Vec::new(),
        started_names: HashSet::new(),
        resource_commands: Vec::new(),
        resource_command_bytes: 0,
        resource_commands_cut: false,
        database: None,
        convars: Vec::new(),
        convars_cut: false,
        runs: vec![data.join(cfg_file)],
        unreadable: false,
        pool_increases: Vec::new(),
    };
    if let Ok(resolved) = fs::canonicalize(data.join(cfg_file)) {
        scanner.runs.push(resolved.clone());
        scanner.read.insert(resolved);
    }
    scanner.list(cfg_file.to_owned(), CfgFileState::Read);
    scanner.arguments();
    scanner.file(cfg_file, text, 0);
    scanner.finish(cfg_file)
}

/// The files FXServer runs from the cfg `cfg_file` of `data`, as paths below the data folder: the
/// cfg, then each `exec` target the scan follows, found or not, where it is written and where it
/// resolves. A chain with a file left unread, or a cfg that cannot be read, is not known whole.
pub fn executed(data: &Path, cfg_file: &str) -> Executed {
    chain(data, cfg_file).below(data)
}

/// Where FXServer opens each file a chain runs, the cfg included.
#[derive(Debug, Clone)]
struct Chain {
    runs: Vec<PathBuf>,
    /// Whether `runs` holds every file the chain may run.
    whole: bool,
    /// A file of the chain is there but could not be read, which may pass: it is read again.
    unreadable: bool,
}

impl Chain {
    /// The files it runs inside the folder `root`, which may be another server's.
    fn below(&self, root: &Path) -> Executed {
        let runs: Vec<&PathBuf> = self.runs.iter().collect();
        Executed::new(below(root, &runs), self.whole)
    }
}

fn chain(data: &Path, cfg_file: &str) -> Chain {
    let launched = data.join(cfg_file);
    let alone = |whole: bool, unreadable: bool| Chain {
        runs: vec![launched.clone()],
        whole,
        unreadable,
    };
    let text = match read(&launched) {
        Ok(text) => text,
        // FXServer then runs no cfg at all.
        Err(ReadError::NotAFile) => return alone(true, false),
        Err(ReadError::Io(error)) if error.kind() == io::ErrorKind::NotFound => return alone(true, false),
        Err(ReadError::TooLarge) => return alone(false, false),
        Err(ReadError::Io(_)) => return alone(false, true),
    };
    let context = Context {
        panel: None,
        others: Vec::new(),
        edition: Edition::FivemLegacy,
        onesync: OneSync::On,
        probe_ports: false,
        system_resources: None,
        follow_outside: true,
        convars: None,
        // Each one a `+set`, which runs no file.
        arguments: Vec::new(),
    };
    let scan = scan(data, cfg_file, &text, &Resources::default(), &context);
    Chain {
        runs: scan.runs,
        whole: scan.runs_known == RunsKnown::Whole,
        unreadable: scan.runs_known == RunsKnown::Unreadable,
    }
}

/// How many times [`ExecutedCache`] reads the chain again, at most, while its files change under
/// the read.
const CHAIN_READS: usize = 3;

/// The files a server's chain runs, read again only once a file it read or looked for changed on
/// disk: a scan of the chain takes milliseconds, a look at its files tens of microseconds.
#[derive(Debug)]
pub struct ExecutedCache {
    data: PathBuf,
    cfg_file: String,
    kept: Option<(Chain, Stamps)>,
}

/// Each path a read relied on, with what it was then.
type Stamps = Vec<(PathBuf, Option<Stamp>)>;

/// What tells a file changed: its size and time of change, or that it became a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp {
    folder: bool,
    size: u64,
    modified: Option<std::time::SystemTime>,
}

fn stamp(path: &Path) -> Option<Stamp> {
    let metadata = fs::metadata(path).ok()?;
    Some(Stamp {
        folder: metadata.is_dir(),
        size: metadata.len(),
        modified: metadata.modified().ok(),
    })
}

impl ExecutedCache {
    pub fn new(data: PathBuf, cfg_file: String) -> Self {
        Self {
            data,
            cfg_file,
            kept: None,
        }
    }

    /// The files the chain runs now inside the folder `root`, its own or another server's. Each
    /// path is looked at before the read that relies on it, so a change during the read is seen next
    /// time; a read that finds paths it had not looked at looks again, and past [`CHAIN_READS`] the
    /// chain is not known whole. A chain with a file that could not be read is read again each time.
    pub fn current(&mut self, root: &Path) -> Executed {
        if let Some((chain, stamps)) = &self.kept
            && !chain.unreadable
            && stamps.iter().all(|(path, kept)| stamp(path) == *kept)
        {
            return chain.below(root);
        }
        let mut looked: Vec<PathBuf> = self
            .kept
            .take()
            .map(|(_, stamps)| stamps.into_iter().map(|(path, _)| path).collect())
            .unwrap_or_default();
        for _ in 0..CHAIN_READS {
            let stamps: Stamps = looked.iter().map(|path| (path.clone(), stamp(path))).collect();
            let read = chain(&self.data, &self.cfg_file);
            let unseen: Vec<PathBuf> = read
                .runs
                .iter()
                .filter(|path| !looked.contains(path))
                .cloned()
                .collect();
            if unseen.is_empty() {
                let executed = read.below(root);
                self.kept = Some((read, stamps));
                return executed;
            }
            looked.extend(unseen);
        }
        let stamps = looked.iter().map(|path| (path.clone(), stamp(path))).collect();
        let partial = Chain {
            whole: false,
            ..chain(&self.data, &self.cfg_file)
        };
        let executed = partial.below(root);
        self.kept = Some((partial, stamps));
        executed
    }
}

/// Those of `paths` inside `data`, as components below it, each once: compared with the folder as
/// written and as it resolves, without case, `.` and `..` read as text.
fn below(data: &Path, paths: &[&PathBuf]) -> Vec<Vec<String>> {
    let roots: Vec<Vec<String>> = [Some(data.to_path_buf()), fs::canonicalize(data).ok()]
        .into_iter()
        .flatten()
        .filter_map(|root| lexical(&root))
        .collect();
    let mut found: Vec<Vec<String>> = Vec::new();
    for components in paths.iter().filter_map(|path| lexical(path)) {
        for root in &roots {
            let inside = components.len() > root.len()
                && root
                    .iter()
                    .zip(&components)
                    .all(|(a, b)| a.to_lowercase() == b.to_lowercase());
            let rest = &components[root.len().min(components.len())..];
            if inside && !found.iter().any(|known| known == rest) {
                found.push(rest.to_vec());
            }
        }
    }
    found
}

/// The components of `path` with `.` and `..` read as text; `None` when `..` climbs above its start.
fn lexical(path: &Path) -> Option<Vec<String>> {
    let mut components: Vec<String> = Vec::new();
    let mut fixed = 0;
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir => {
                components.push(component.as_os_str().to_string_lossy().into_owned());
                fixed = components.len();
            }
            Component::CurDir => {}
            Component::ParentDir if components.len() > fixed => {
                components.pop();
            }
            Component::ParentDir => return None,
            Component::Normal(name) => components.push(name.to_string_lossy().into_owned()),
        }
    }
    Some(components)
}

/// FXServer listens on the address it is given; a wildcard is reached through loopback.
fn reachable(address: &str) -> Option<SocketAddr> {
    let mut address: SocketAddr = address.parse().ok()?;
    match address.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => address.set_ip(Ipv4Addr::LOCALHOST.into()),
        IpAddr::V6(ip) if ip.is_unspecified() => address.set_ip(Ipv6Addr::LOCALHOST.into()),
        _ => {}
    }
    Some(address)
}

/// Where a command is written. An extra argument has no file, and its number for a line.
#[derive(Debug, Clone)]
struct Place {
    file: String,
    line: u32,
}

impl Place {
    fn argument(number: usize) -> Self {
        Self {
            file: String::new(),
            line: u32::try_from(number).unwrap_or(u32::MAX),
        }
    }

    fn is_argument(&self) -> bool {
        self.file.is_empty()
    }
}

/// An endpoint the cfg adds, valid and new.
#[derive(Debug)]
struct Written {
    protocol: EndpointProtocol,
    address: String,
    parsed: Option<SocketAddr>,
    /// What two endpoints compare by: the address as the system reads it when it is one, so that
    /// `[::]:30140` and `[0::0]:30140` are the same.
    key: String,
    place: Place,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag tells one way the scan fell short of the whole chain"
)]
struct Scanner<'a> {
    data: &'a Path,
    /// The data folder as the file system resolves it, which every file read must stay inside.
    root: Option<PathBuf>,
    context: &'a Context,
    resources: &'a Resources,
    /// The selected build's system resources, in lower case.
    system: HashSet<String>,
    files: Vec<CfgFile>,
    read: HashSet<PathBuf>,
    looked_up: usize,
    /// A file FXServer may run was not read: what the chain seems to lack may be in it.
    unchecked: bool,
    findings: Vec<CfgFinding>,
    found: HashMap<FindingKind, usize>,
    endpoints: Vec<Written>,
    endpoints_written: usize,
    health: Option<SocketAddr>,
    /// The names started that neither the folder nor the build holds, in lower case.
    missing: HashSet<String>,
    licence: Option<(LicenceState, Place)>,
    max_clients: Option<(String, Place)>,
    game: Option<(String, Place)>,
    onesync: Option<OneSync>,
    hostname: Option<String>,
    game_build: Option<u32>,
    /// The last `sv_enforceGameBuild`, as written.
    game_build_at: Option<(String, Place)>,
    started: Vec<String>,
    started_names: HashSet<String>,
    resource_commands: Vec<ResourceCommand>,
    /// What the resource commands take, counted against `MAX_RESOURCE_COMMAND_BYTES`.
    resource_command_bytes: usize,
    /// A resource command was left out, past the memory the list may take.
    resource_commands_cut: bool,
    database: Option<ConnectionString>,
    convars: Vec<CfgConvar>,
    /// A setting was left out, past `MAX_CONVARS`.
    convars_cut: bool,
    runs: Vec<PathBuf>,
    /// A file the chain runs is there but could not be read.
    unreadable: bool,
    pool_increases: Vec<PoolIncrease>,
}

impl Scanner<'_> {
    /// The extra arguments, as `set` lines run before the cfg's first.
    fn arguments(&mut self) {
        for (index, argument) in self.context.arguments.iter().enumerate() {
            let words = ["set".to_owned(), argument.name.clone(), argument.value.clone()];
            self.command(&Place::argument(index + 1), &words, 0);
        }
    }

    fn file(&mut self, name: &str, text: &str, depth: usize) {
        let mut edited: Option<(u32, u32)> = None;
        for (index, line) in text.lines().enumerate() {
            let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
            if line.trim_start().starts_with(TXADMIN_MARK) {
                edited = Some(edited.map_or((number, 1), |(first, count)| (first, count + 1)));
            }
            for command in command::split(line) {
                let place = Place {
                    file: name.to_owned(),
                    line: number,
                };
                self.command(&place, &command::words(command), depth);
            }
        }
        if let Some((first, count)) = edited {
            let params = FindingParams {
                count: Some(count),
                ..FindingParams::default()
            };
            self.report(FindingKind::EditedByTxAdmin, name, Some(first), params);
        }
    }

    fn command(&mut self, place: &Place, words: &[String], depth: usize) {
        let Some((name, args)) = words.split_first() else {
            return;
        };
        let command = name.to_ascii_lowercase();
        let first = args.first().map(String::as_str);
        self.resource_command(place, &command, args);
        if self.context.edition == Edition::FivemEnhanced {
            self.enhanced(place, &command, name, args);
        }
        match (command.as_str(), first) {
            ("start" | "ensure" | "restart", Some(resource)) => self.start(place, resource),
            ("endpoint_add_tcp", _) => self.endpoint(place, EndpointProtocol::Tcp, args),
            ("endpoint_add_udp", _) => self.endpoint(place, EndpointProtocol::Udp, args),
            ("exec", Some(target)) => self.exec(place, target, depth),
            ("increase_pool_size", Some(pool)) => {
                if let Some(increase) = args.get(1).and_then(|value| value.parse::<u32>().ok())
                    && self.pool_increases.len() < MAX_POOL_INCREASES
                {
                    self.pool_increases.push(PoolIncrease {
                        pool: pool.to_owned(),
                        increase,
                    });
                }
            }
            (plus, _) if PLUS_COMMANDS.contains(&plus) => {
                let params = FindingParams {
                    name: Some(plus.to_owned()),
                    ..FindingParams::default()
                };
                self.report_at(FindingKind::PlusCommand, place, params);
            }
            _ => {}
        }
        // A convar is set by `set` and its kin, or by its bare name followed by a value.
        let set = match command.as_str() {
            "set" | "sets" | "setr" | "seta" => args
                .split_first()
                .and_then(|(convar, rest)| Some((convar.as_str(), rest.first()?.as_str()))),
            _ => first.map(|value| (name.as_str(), value)),
        };
        if let Some((convar, value)) = set {
            self.convar(place, convar, value);
            self.collect(place, &command, convar, value);
        }
    }

    /// What cfx-server reads otherwise in a command: a convar or a command it changed, or a pool it
    /// does not grow.
    fn enhanced(&mut self, place: &Place, command: &str, name: &str, args: &[String]) {
        if command == "increase_pool_size"
            && let Some(pool) = args.first().filter(|pool| enhanced::fixed_pool(pool))
        {
            let params = FindingParams {
                name: Some(pool.clone()),
                ..FindingParams::default()
            };
            self.report_at(FindingKind::PoolFixedOnEnhanced, place, params);
        }
        let target = match command {
            "set" | "sets" | "setr" | "seta" => args.first().map(String::as_str),
            _ => Some(name),
        };
        let Some(changed) = target.and_then(enhanced::changed) else {
            return;
        };
        let kind = match changed.change {
            enhanced::EnhancedChange::NoEffect => FindingKind::NoEffectOnEnhanced,
            enhanced::EnhancedChange::Removed => FindingKind::RemovedOnEnhanced,
        };
        let params = FindingParams {
            name: Some(changed.name),
            instead: changed.instead,
            ..FindingParams::default()
        };
        self.report_at(kind, place, params);
    }

    fn convar(&mut self, place: &Place, convar: &str, value: &str) {
        let named = |known: &str| convar.eq_ignore_ascii_case(known);
        if named("sv_licenseKey") {
            // Only what the key looks like is kept, never the key.
            self.licence = Some((licence_state(value), place.clone()));
        } else if named("sv_hostname") {
            self.hostname = Some(quote(value, MAX_HOSTNAME_CHARS));
        } else if named("sv_maxclients") {
            self.max_clients = Some((quote(value, MAX_WORD_CHARS), place.clone()));
        } else if named("gamename") {
            let value = quote(value, MAX_WORD_CHARS);
            if self
                .game
                .as_ref()
                .is_some_and(|(previous, _)| !previous.eq_ignore_ascii_case(&value))
            {
                let params = FindingParams {
                    value: Some(value.clone()),
                    ..FindingParams::default()
                };
                self.report_at(FindingKind::GameTwice, place, params);
            }
            self.game = Some((value, place.clone()));
        } else if named("mysql_connection_string") {
            self.database = Some(ConnectionString(value.to_owned()));
        } else if named("sv_enforceGameBuild") {
            self.game_build = value.trim().parse().ok();
            self.game_build_at = Some((quote(value, MAX_WORD_CHARS), place.clone()));
        } else if named("txAdminServerMode") {
            self.report_at(FindingKind::SetsServerMode, place, FindingParams::default());
        } else if named("monitorMode") {
            self.report_at(FindingKind::SetsMonitorMode, place, FindingParams::default());
        } else if let Some(known) = OBSERVER_CONVARS.into_iter().find(|known| named(known)) {
            if known == "onesync" {
                self.onesync = OneSync::from_name(&value.to_ascii_lowercase());
            }
            let params = FindingParams {
                name: Some(known.to_owned()),
                ..FindingParams::default()
            };
            self.report_at(FindingKind::SetsObserverConvar, place, params);
        }
    }

    /// Lists a setting when the context asks for it. The value of a secret never leaves the scan.
    fn collect(&mut self, place: &Place, command: &str, convar: &str, value: &str) {
        let Some(known) = &self.context.convars else {
            return;
        };
        // The list is of the cfg's settings, which the arguments are compared with.
        if place.is_argument() {
            return;
        }
        let command = match command {
            "set" => CfgSetCommand::Set,
            "sets" => CfgSetCommand::Sets,
            "setr" => CfgSetCommand::Setr,
            "seta" => CfgSetCommand::Seta,
            _ => CfgSetCommand::Bare,
        };
        let bare_convar = known.iter().any(|name| name.eq_ignore_ascii_case(convar))
            || convars::catalog().find(convar).is_some();
        if command == CfgSetCommand::Bare && !bare_convar {
            return;
        }
        if convar.is_empty() || convar.chars().nth(MAX_CONVAR_NAME_CHARS).is_some() {
            return;
        }
        if self.convars.len() >= MAX_CONVARS {
            self.convars_cut = true;
            return;
        }
        self.convars.push(CfgConvar {
            name: quote(convar, MAX_CONVAR_NAME_CHARS),
            value: mask::convar_value(convar, value).map(|value| quote(&value, MAX_TEXT_CHARS)),
            command,
            file: place.file.clone(),
            line: place.line,
        });
    }

    fn start(&mut self, place: &Place, resource: &str) {
        let resource = quote(resource, MAX_WORD_CHARS);
        if let Some(monitor) = MONITOR_NAMES
            .into_iter()
            .find(|name| resource.eq_ignore_ascii_case(name))
        {
            let params = FindingParams {
                name: Some(monitor.to_owned()),
                ..FindingParams::default()
            };
            self.report_at(FindingKind::StartsMonitor, place, params);
            return;
        }
        let lower = resource.to_ascii_lowercase();
        if self.started.len() < MAX_MISSING_NAMES && self.started_names.insert(lower.clone()) {
            self.started.push(lower.clone());
        }
        // Each name is reported once, where it is first started.
        let missing = !self.resources.holds(&lower)
            && !self.system.contains(&lower)
            && self.missing.len() < MAX_MISSING_NAMES
            && self.missing.insert(lower);
        if missing {
            let params = FindingParams {
                name: Some(resource),
                ..FindingParams::default()
            };
            self.report_at(FindingKind::ResourceMissing, place, params);
        }
    }

    /// Keeps a command that starts or stops resources, when FXServer would run it as one: its
    /// console checks the number of arguments before the command sees them, and the command
    /// returns on an empty name.
    fn resource_command(&mut self, place: &Place, command: &str, args: &[String]) {
        let verb = match command {
            "start" => ResourceVerb::Start,
            "ensure" => ResourceVerb::Ensure,
            "restart" => ResourceVerb::Restart,
            "stop" => ResourceVerb::Stop,
            _ => return,
        };
        let [name] = args else {
            return;
        };
        if name.is_empty() || name.chars().nth(MAX_RESOURCE_NAME_CHARS).is_some() {
            return;
        }
        let bytes = size_of::<ResourceCommand>() + name.len() + place.file.len();
        if self.resource_commands_cut || self.resource_command_bytes + bytes > MAX_RESOURCE_COMMAND_BYTES {
            self.resource_commands_cut = true;
            return;
        }
        self.resource_command_bytes += bytes;
        self.resource_commands.push(ResourceCommand {
            verb,
            name: name.clone(),
            file: place.file.clone(),
            line: place.line,
        });
    }

    fn endpoint(&mut self, place: &Place, protocol: EndpointProtocol, args: &[String]) {
        self.endpoints_written += 1;
        // The probe's address, as before endpoints were checked: a cfg that ran keeps its health.
        if protocol == EndpointProtocol::Tcp && self.health.is_none() {
            self.health = args.first().and_then(|address| reachable(address));
        }
        let compared = self.endpoints_written <= MAX_COMPARED_ENDPOINTS;
        let (address, port) = match args {
            [address] => match endpoint_port(address) {
                Some(port) => (address, port),
                None => return self.invalid_endpoint(place, protocol, Some(address)),
            },
            _ => return self.invalid_endpoint(place, protocol, args.first()),
        };
        let parsed = address.parse::<SocketAddr>().ok();
        let key = parsed.map_or_else(|| address.to_ascii_lowercase(), |parsed| parsed.to_string());
        let params = FindingParams {
            protocol: Some(protocol),
            address: Some(quote(address, MAX_WORD_CHARS)),
            ..FindingParams::default()
        };
        if compared
            && self
                .endpoints
                .iter()
                .any(|written| written.protocol == protocol && written.key == key)
        {
            self.report_at(FindingKind::EndpointDuplicate, place, params);
            return;
        }
        // Cfx.re: `endpoint_add_tcp` and `endpoint_add_udp` now take a single endpoint each.
        if self.context.edition == Edition::FivemEnhanced
            && self.endpoints.iter().any(|written| written.protocol == protocol)
        {
            self.report_at(FindingKind::EndpointsOnEnhanced, place, params.clone());
        }
        if TXADMIN_PORTS.contains(&port) {
            self.report_at(FindingKind::EndpointReserved, place, params.clone());
        }
        let on_panel = protocol == EndpointProtocol::Tcp
            && parsed
                .zip(self.context.panel)
                .is_some_and(|(endpoint, panel)| overlaps(endpoint, panel));
        if on_panel {
            self.report_at(FindingKind::EndpointOnPanel, place, params.clone());
        }
        let other = parsed
            .and_then(|endpoint| {
                self.context
                    .others
                    .iter()
                    .find(|other| other.protocol == protocol && overlaps(endpoint, other.address))
            })
            .map(|other| quote(&other.server, MAX_WORD_CHARS));
        if let Some(server) = other {
            let params = FindingParams {
                server: Some(server),
                ..params
            };
            self.report_at(FindingKind::EndpointOnOtherServer, place, params);
        }
        if compared {
            self.endpoints.push(Written {
                protocol,
                address: address.clone(),
                parsed,
                key,
                place: place.clone(),
            });
        }
    }

    fn invalid_endpoint(&mut self, place: &Place, protocol: EndpointProtocol, address: Option<&String>) {
        let params = FindingParams {
            protocol: Some(protocol),
            address: address.map(|address| quote(address, MAX_WORD_CHARS)),
            ..FindingParams::default()
        };
        self.report_at(FindingKind::EndpointInvalid, place, params);
    }

    /// Follows `exec <target>`, where FXServer looks for it: from the data folder.
    fn exec(&mut self, place: &Place, target: &str, depth: usize) {
        let written = quote(target, MAX_TEXT_CHARS);
        let params = FindingParams {
            target: Some(written.clone()),
            ..FindingParams::default()
        };
        if target.starts_with('@') {
            self.unchecked = true;
            self.list(written, CfgFileState::Resource);
            self.report_at(FindingKind::ExecResource, place, params);
            return;
        }
        if depth >= EXEC_DEPTH {
            self.unchecked = true;
            self.list(written, CfgFileState::TooDeep);
            self.report_at(FindingKind::ExecTooDeep, place, params);
            return;
        }
        // Resolving a path on another host reaches out to it, with Observer's credentials. A drive
        // without its root, `C:net.cfg`, resolves from the folder each process is in on that
        // drive, where FXServer and Observer are not.
        if remote(target) || drive_relative(target) {
            self.unchecked = true;
            self.list(written, CfgFileState::Outside);
            self.report_at(FindingKind::ExecOutside, place, params);
            return;
        }
        // Each lookup lists its target, so the files a report names ran out long before.
        if self.looked_up == MAX_LOOKUPS {
            self.unchecked = true;
            return;
        }
        self.looked_up += 1;
        self.runs.push(self.data.join(target));
        let Ok(resolved) = fs::canonicalize(self.data.join(target)) else {
            self.list(written, CfgFileState::Missing);
            self.report_at(FindingKind::ExecMissing, place, params);
            return;
        };
        self.runs.push(resolved.clone());
        // Only the resolved path tells: `..`, a full path or a link may lead out of the data folder
        // or back into it.
        let inside = self
            .root
            .as_ref()
            .and_then(|root| resolved.strip_prefix(root).ok())
            // The data folder itself has no name inside it.
            .map(|relative| {
                if relative.as_os_str().is_empty() {
                    written.clone()
                } else {
                    slashed(relative)
                }
            });
        let Some(name) = inside.or_else(|| self.context.follow_outside.then(|| written.clone())) else {
            self.unchecked = true;
            self.list(written, CfgFileState::Outside);
            self.report_at(FindingKind::ExecOutside, place, params);
            return;
        };
        if self.read.contains(&resolved) {
            self.list(name, CfgFileState::Repeated);
            self.report_at(FindingKind::ExecRepeated, place, params);
            return;
        }
        if self.read.len() >= MAX_FILES {
            self.unchecked = true;
            self.list(name, CfgFileState::TooMany);
            return;
        }
        match read(&resolved) {
            Ok(text) => {
                self.read.insert(resolved);
                self.list(name.clone(), CfgFileState::Read);
                self.file(&name, &text, depth + 1);
            }
            Err(ReadError::TooLarge) => {
                self.unchecked = true;
                self.list(name, CfgFileState::TooLarge);
            }
            Err(ReadError::Io(error)) if error.kind() != io::ErrorKind::NotFound => {
                self.unreadable = true;
                self.list(name, CfgFileState::Missing);
                self.report_at(FindingKind::ExecMissing, place, params);
            }
            Err(ReadError::Io(_) | ReadError::NotAFile) => {
                self.list(name, CfgFileState::Missing);
                self.report_at(FindingKind::ExecMissing, place, params);
            }
        }
    }

    fn list(&mut self, path: String, state: CfgFileState) {
        if self.files.len() < MAX_LISTED {
            self.files.push(CfgFile { path, state });
        }
    }

    fn report_at(&mut self, kind: FindingKind, place: &Place, params: FindingParams) {
        self.report(kind, &place.file, Some(place.line), params);
    }

    fn report(&mut self, kind: FindingKind, file: &str, line: Option<u32>, params: FindingParams) {
        let found = self.found.entry(kind).or_default();
        *found += 1;
        if *found > MAX_PER_KIND {
            return;
        }
        let argument = file.is_empty();
        self.findings.push(CfgFinding {
            kind,
            severity: kind.severity(),
            file: file.to_owned(),
            line: line.filter(|_| !argument),
            params,
            argument: line.filter(|_| argument),
        });
    }

    /// What the whole chain says, once every file is read.
    fn finish(mut self, cfg_file: &str) -> Scan {
        if self.endpoints_written == 0 {
            self.report(FindingKind::NoEndpoint, cfg_file, None, FindingParams::default());
            if self.unchecked
                && let Some(finding) = self.findings.last_mut()
            {
                finding.severity = Severity::Warning;
            }
        }
        self.pair_endpoints();
        if self.context.probe_ports {
            self.probe_ports();
        }
        let licence = self.licence(cfg_file);
        let max_clients = self.max_clients();
        let game = self.game(cfg_file);
        self.enhanced_game_build();
        self.missing_more(cfg_file);
        let facts = CfgFacts {
            game,
            endpoints: self
                .endpoints
                .iter()
                .take(MAX_ENDPOINTS)
                .map(|written| Endpoint {
                    protocol: written.protocol,
                    address: quote(&written.address, MAX_WORD_CHARS),
                })
                .collect(),
            max_clients,
            onesync: self.onesync,
            hostname: self.hostname.take(),
            licence,
            game_build: self.game_build,
        };
        Scan {
            files: self.files,
            facts,
            findings: self.findings,
            endpoint: self.health,
            started: self.started,
            resource_commands: self.resource_commands,
            resource_commands_complete: !self.unchecked && !self.resource_commands_cut,
            database: self.database,
            convars_complete: !self.unchecked && !self.convars_cut,
            runs: self.runs,
            runs_known: if self.unreadable {
                RunsKnown::Unreadable
            } else if self.unchecked {
                RunsKnown::Partial
            } else {
                RunsKnown::Whole
            },
            convars: self.convars,
            pool_increases: self.pool_increases,
        }
    }

    /// Players connect over both: a TCP address needs its UDP twin, and the reverse. Past the
    /// endpoints checked, a twin may be among those that were not.
    fn pair_endpoints(&mut self) {
        if self.endpoints_written > MAX_COMPARED_ENDPOINTS {
            return;
        }
        let unpaired: Vec<_> = self
            .endpoints
            .iter()
            .filter(|written| {
                !self
                    .endpoints
                    .iter()
                    .any(|other| other.protocol != written.protocol && other.key == written.key)
            })
            .map(|written| (written.place.clone(), endpoint_params(written)))
            .collect();
        for (place, params) in unpaired {
            self.report_at(FindingKind::EndpointUnpaired, &place, params);
        }
    }

    fn probe_ports(&mut self) {
        let taken: Vec<_> = self
            .endpoints
            .iter()
            .filter(|written| {
                written.parsed.is_some_and(|address| {
                    let bound = match written.protocol {
                        EndpointProtocol::Tcp => TcpListener::bind(address).map(drop),
                        EndpointProtocol::Udp => UdpSocket::bind(address).map(drop),
                    };
                    // Denied is how Windows refuses a port held exclusively or kept for the system,
                    // and how Unix refuses a port below 1024 to a user without the right, which
                    // FXServer runs as too. An address this host does not have says nothing of
                    // who holds the port.
                    bound.is_err_and(|error| {
                        matches!(
                            error.kind(),
                            io::ErrorKind::AddrInUse | io::ErrorKind::PermissionDenied
                        )
                    })
                })
            })
            .map(|written| (written.place.clone(), endpoint_params(written)))
            .collect();
        for (place, params) in taken {
            self.report_at(FindingKind::PortInUse, &place, params);
        }
    }

    fn licence(&mut self, cfg_file: &str) -> LicenceState {
        match self.licence.take() {
            Some((state @ (LicenceState::Placeholder | LicenceState::Malformed), place)) => {
                let params = FindingParams {
                    licence: Some(state),
                    ..FindingParams::default()
                };
                self.report_at(FindingKind::LicenceUnusable, &place, params);
                state
            }
            Some((state, _)) => state,
            None if self.unchecked => LicenceState::Unknown,
            None => {
                self.report(
                    FindingKind::LicenceMissing,
                    cfg_file,
                    None,
                    FindingParams::default(),
                );
                LicenceState::Missing
            }
        }
    }

    fn max_clients(&mut self) -> Option<u32> {
        let (value, place) = self.max_clients.take()?;
        let count = value.parse::<u32>().ok();
        match count {
            Some(count) if MAX_PLAYERS.contains(&count) => {
                if count > PLAYERS_WITHOUT_ONESYNC && self.context.onesync == OneSync::Off {
                    let params = FindingParams {
                        count: Some(count),
                        ..FindingParams::default()
                    };
                    self.report_at(FindingKind::MaxClientsNeedOneSync, &place, params);
                }
            }
            _ => {
                let params = FindingParams {
                    value: Some(value),
                    ..FindingParams::default()
                };
                self.report_at(FindingKind::MaxClientsInvalid, &place, params);
            }
        }
        count
    }

    fn game(&mut self, cfg_file: &str) -> Option<Game> {
        let Some((value, place)) = self.game.take() else {
            // Unset, FXServer runs GTA V; but a file that was not read may set it.
            if self.context.edition.game() != Game::Gta5 && !self.unchecked {
                self.report(
                    FindingKind::GameMismatch,
                    cfg_file,
                    None,
                    FindingParams::default(),
                );
            }
            return None;
        };
        let params = FindingParams {
            value: Some(value.clone()),
            ..FindingParams::default()
        };
        let game = match value.to_ascii_lowercase().as_str() {
            "gta5" => Game::Gta5,
            "rdr3" => Game::Rdr3,
            _ => {
                self.report_at(FindingKind::GameInvalid, &place, params);
                return None;
            }
        };
        if game != self.context.edition.game() {
            self.report_at(FindingKind::GameMismatch, &place, params);
        }
        Some(game)
    }

    /// Cfx.re: cfx-server runs the latest game build, or the base game with `sv_enforceGameBuild 1`.
    fn enhanced_game_build(&mut self) {
        if self.context.edition != Edition::FivemEnhanced {
            return;
        }
        let Some((value, place)) = self.game_build_at.take() else {
            return;
        };
        if self.game_build != Some(1) {
            let params = FindingParams {
                value: Some(value),
                ..FindingParams::default()
            };
            self.report_at(FindingKind::GameBuildOnEnhanced, &place, params);
        }
    }

    /// The missing resources past the 20 named, counted.
    fn missing_more(&mut self, cfg_file: &str) {
        let missing = self.missing.len();
        if missing > MAX_PER_KIND {
            let params = FindingParams {
                count: u32::try_from(missing - MAX_PER_KIND).ok(),
                ..FindingParams::default()
            };
            self.report(FindingKind::ResourceMissingMore, cfg_file, None, params);
        }
    }
}

/// The system resources a scan with `context` counts as there, in lower case: the selected build's,
/// or without one those every measured build of the edition's program holds.
pub(crate) fn system_names(context: &Context) -> HashSet<String> {
    context
        .system_resources
        .as_deref()
        .map_or_else(|| shipped(context.edition.program()), system_resources)
}

/// The names of a build's system resources, in lower case.
fn system_resources(folder: &Path) -> HashSet<String> {
    let Ok(entries) = fs::read_dir(folder) else {
        return HashSet::new();
    };
    entries
        .flatten()
        .take(MAX_SYSTEM_RESOURCES)
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| Some(entry.file_name().to_str()?.to_ascii_lowercase()))
        .collect()
}

/// The system resources every build measured of `program` holds, which a scan without a build
/// counts on: FXServer 38435's `citizen/system_resources` holds `chat`, `webpack` and `yarn`, and
/// cfx-server 180's `system_resources` holds `chat`. Both hold txAdmin too, which the scan names
/// apart.
fn shipped(program: ServerProgram) -> HashSet<String> {
    let names: &[&str] = match program {
        ServerProgram::FxServer => &["chat", "webpack", "yarn"],
        ServerProgram::CfxServer => &["chat"],
    };
    names.iter().map(|&name| name.to_owned()).collect()
}

fn endpoint_params(written: &Written) -> FindingParams {
    FindingParams {
        protocol: Some(written.protocol),
        address: Some(quote(&written.address, MAX_WORD_CHARS)),
        ..FindingParams::default()
    }
}

/// The port of an endpoint txAdmin accepts, `^\[?(([0-9.]{7,15})|([a-z0-9:]{2,29}))\]?:(\d{1,5})$`
/// without regard to case, when FXServer can also bind it.
fn endpoint_port(address: &str) -> Option<u16> {
    let (host, port) = address.rsplit_once(':')?;
    let host = host.strip_prefix('[').unwrap_or(host);
    let host = host.strip_suffix(']').unwrap_or(host);
    let ipv4 =
        (7..=15).contains(&host.len()) && host.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.');
    let other = (2..=29).contains(&host.len())
        && host
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b':');
    let digits = (1..=5).contains(&port.len()) && port.bytes().all(|byte| byte.is_ascii_digit());
    if !(ipv4 || other) || !digits {
        return None;
    }
    port.parse().ok().filter(|&port| port != 0)
}

/// Two listeners on one port meet when their addresses are the same or either is a wildcard.
pub(crate) fn overlaps(one: SocketAddr, other: SocketAddr) -> bool {
    one.port() == other.port()
        && (one.ip() == other.ip() || one.ip().is_unspecified() || other.ip().is_unspecified())
}

/// Whether `key` has the shape of a key Cfx.re gives, the rule the cfg's check reads it by.
pub fn licence_usable(key: &str) -> bool {
    licence_state(key) == LicenceState::Set
}

fn licence_state(key: &str) -> LicenceState {
    let word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    let key = key.trim();
    // `^cfxk_\w{1,60}_\w{1,20}$`: `_` is a word character too, so any split that fits will do.
    let cfxk = key.strip_prefix("cfxk_").is_some_and(|rest| {
        rest.bytes().all(word)
            && rest.bytes().enumerate().any(|(index, byte)| {
                byte == b'_' && (1..=60).contains(&index) && (1..=20).contains(&(rest.len() - index - 1))
            })
    });
    if key.is_empty() || key.eq_ignore_ascii_case("changeme") {
        LicenceState::Placeholder
    } else if cfxk || (key.len() == 32 && key.bytes().all(word)) {
        LicenceState::Set
    } else {
        LicenceState::Malformed
    }
}

/// Whether `target` names a share of another host, or a device, rather than a path on a drive.
fn remote(target: &str) -> bool {
    matches!(
        Path::new(target).components().next(),
        Some(Component::Prefix(prefix)) if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
    )
}

/// Whether `target` names a drive but not its root, as `C:net.cfg` does.
fn drive_relative(target: &str) -> bool {
    let path = Path::new(target);
    matches!(path.components().next(), Some(Component::Prefix(_))) && !path.has_root()
}

fn slashed(relative: &Path) -> String {
    relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// A word of the cfg as a report quotes it: printable, and short.
fn quote(word: &str, max_chars: usize) -> String {
    word.chars().filter(|c| !c.is_control()).take(max_chars).collect()
}

#[cfg(test)]
mod tests {
    // Every key, password and connection string below is a test fixture, not a real secret.

    use std::fmt::Write;

    use tempfile::TempDir;

    use super::*;
    use crate::server_data;

    /// Two endpoints and a key: nothing to report.
    const QUIET: &str = "endpoint_add_tcp \"0.0.0.0:30140\"\n\
                         endpoint_add_udp \"0.0.0.0:30140\"\n\
                         sv_licenseKey cfxk_ObserverLabFixture_k3y\n";

    struct Folder {
        dir: TempDir,
    }

    impl Folder {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            fs::create_dir_all(dir.path().join("data")).unwrap();
            Self { dir }
        }

        fn data(&self) -> PathBuf {
            self.dir.path().join("data")
        }

        fn file(&self, name: &str, text: &str) -> &Self {
            let path = self.data().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
            self
        }

        fn resource(&self, folder: &str) -> &Self {
            self.file(
                &format!("resources/{folder}/fxmanifest.lua"),
                "fx_version 'cerulean'\n",
            )
        }

        fn scan(&self, cfg: &str) -> Scan {
            self.scan_with(cfg, &context())
        }

        fn scan_with(&self, cfg: &str, context: &Context) -> Scan {
            self.file("server.cfg", cfg);
            let resources = server_data::walk(&self.data());
            scan(&self.data(), "server.cfg", cfg, &resources, context)
        }
    }

    fn context() -> Context {
        Context {
            panel: None,
            others: Vec::new(),
            edition: Edition::FivemLegacy,
            onesync: OneSync::On,
            probe_ports: false,
            system_resources: None,
            follow_outside: false,
            convars: None,
            arguments: Vec::new(),
        }
    }

    fn kinds(scan: &Scan) -> Vec<FindingKind> {
        scan.findings.iter().map(|finding| finding.kind).collect()
    }

    /// Where each finding is: `server.cfg:4`, or `server.cfg` for what the chain lacks.
    fn places(scan: &Scan, kind: FindingKind) -> Vec<String> {
        scan.findings
            .iter()
            .filter(|finding| finding.kind == kind)
            .map(|finding| match finding.line {
                Some(line) => format!("{}:{line}", finding.file),
                None => finding.file.clone(),
            })
            .collect()
    }

    fn states(scan: &Scan) -> Vec<(&str, CfgFileState)> {
        scan.files
            .iter()
            .map(|file| (file.path.as_str(), file.state))
            .collect()
    }

    /// A folder, a cfg and a context that make the scan report `kind`, and where it should. The
    /// match has no catch-all: a new kind does not build without its case.
    struct Case {
        folder: Folder,
        cfg: String,
        context: Context,
        at: &'static str,
        /// Holds a port for the time of the scan.
        _held: Option<TcpListener>,
    }

    fn case(kind: FindingKind) -> Case {
        let folder = Folder::new();
        let mut context = context();
        let mut held = None;
        let quiet = |extra: &str| format!("{QUIET}{extra}");
        let (cfg, at) = match kind {
            FindingKind::NoEndpoint => (
                "sv_licenseKey cfxk_ObserverLabFixture_k3y\n".to_owned(),
                "server.cfg",
            ),
            FindingKind::EndpointInvalid => (quiet("endpoint_add_udp \"30141\"\n"), "server.cfg:4"),
            FindingKind::EndpointOnPanel => {
                context.panel = Some(SocketAddr::from(([127, 0, 0, 1], 30140)));
                (QUIET.to_owned(), "server.cfg:1")
            }
            FindingKind::EndpointOnOtherServer => {
                context.others = vec![other(EndpointProtocol::Udp, ([127, 0, 0, 1], 30140), "Test")];
                (QUIET.to_owned(), "server.cfg:2")
            }
            FindingKind::EndpointUnpaired => (
                "endpoint_add_tcp \"0.0.0.0:30140\"\nsv_licenseKey cfxk_ObserverLabFixture_k3y\n".to_owned(),
                "server.cfg:1",
            ),
            FindingKind::EndpointDuplicate => (quiet("endpoint_add_udp \"0.0.0.0:30140\"\n"), "server.cfg:4"),
            FindingKind::EndpointReserved => (QUIET.replace("30140", "40130"), "server.cfg:1"),
            FindingKind::PortInUse => {
                let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                let address = listener.local_addr().unwrap();
                held = Some(listener);
                context.probe_ports = true;
                (
                    format!(
                        "endpoint_add_tcp \"{address}\"\nendpoint_add_udp \"{address}\"\n\
                         sv_licenseKey cfxk_ObserverLabFixture_k3y\n"
                    ),
                    "server.cfg:1",
                )
            }
            FindingKind::StartsMonitor => (quiet("ensure monitor\n"), "server.cfg:4"),
            FindingKind::SetsServerMode => (quiet("set txAdminServerMode true\n"), "server.cfg:4"),
            FindingKind::SetsMonitorMode => (quiet("setr monitorMode true\n"), "server.cfg:4"),
            FindingKind::SetsObserverConvar => (quiet("onesync on\n"), "server.cfg:4"),
            FindingKind::PlusCommand => (quiet("+set sv_hostname Lab\n"), "server.cfg:4"),
            FindingKind::LicenceMissing => {
                (QUIET.lines().take(2).collect::<Vec<_>>().join("\n"), "server.cfg")
            }
            FindingKind::LicenceUnusable => (
                QUIET.replace("cfxk_ObserverLabFixture_k3y", "changeme"),
                "server.cfg:3",
            ),
            FindingKind::MaxClientsInvalid => (quiet("sv_maxclients 4096\n"), "server.cfg:4"),
            FindingKind::MaxClientsNeedOneSync => {
                context.onesync = OneSync::Off;
                (quiet("sv_maxclients 64\n"), "server.cfg:4")
            }
            FindingKind::GameInvalid => (quiet("set gamename gta6\n"), "server.cfg:4"),
            FindingKind::GameTwice => (quiet("gamename rdr3\ngamename gta5\n"), "server.cfg:5"),
            FindingKind::ResourceMissing => (quiet("ensure garage\n"), "server.cfg:4"),
            FindingKind::ResourceMissingMore => {
                let mut starts = String::new();
                for index in 0..21 {
                    writeln!(starts, "ensure missing_{index}").unwrap();
                }
                (quiet(&starts), "server.cfg")
            }
            FindingKind::ExecMissing => (quiet("exec missing.cfg\n"), "server.cfg:4"),
            FindingKind::ExecOutside => {
                fs::write(folder.dir.path().join("shared.cfg"), "").unwrap();
                (quiet("exec ../shared.cfg\n"), "server.cfg:4")
            }
            FindingKind::ExecResource => (quiet("exec @chat/extra.cfg\n"), "server.cfg:4"),
            FindingKind::ExecTooDeep => {
                for depth in 1..=6 {
                    folder.file(&format!("c{depth}.cfg"), &format!("exec c{}.cfg\n", depth + 1));
                }
                (quiet("exec c1.cfg\n"), "c5.cfg:1")
            }
            FindingKind::ExecRepeated => (quiet("exec server.cfg\n"), "server.cfg:4"),
            FindingKind::EditedByTxAdmin => (
                quiet(
                    "## [txAdmin CFG validator]: onesync MUST only be set in the txAdmin settings page.\n# set onesync on\n",
                ),
                "server.cfg:4",
            ),
            FindingKind::GameMismatch => (quiet("set gamename rdr3\n"), "server.cfg:4"),
            FindingKind::NoEffectOnEnhanced
            | FindingKind::RemovedOnEnhanced
            | FindingKind::PoolFixedOnEnhanced
            | FindingKind::EndpointsOnEnhanced
            | FindingKind::GameBuildOnEnhanced => {
                context.edition = Edition::FivemEnhanced;
                (quiet(enhanced_line(kind)), "server.cfg:4")
            }
        };
        Case {
            folder,
            cfg,
            context,
            at,
            _held: held,
        }
    }

    /// A line that makes one of cfx-server's own kinds of finding.
    fn enhanced_line(kind: FindingKind) -> &'static str {
        match kind {
            FindingKind::NoEffectOnEnhanced => "set sv_enhancedHostSupport true\n",
            FindingKind::RemovedOnEnhanced => "sv_requestParanoia 2\n",
            FindingKind::PoolFixedOnEnhanced => "increase_pool_size \"CMoveObject\" 100\n",
            FindingKind::EndpointsOnEnhanced => "endpoint_add_tcp \"0.0.0.0:30141\"\n",
            _ => "set sv_enforceGameBuild 3258\n",
        }
    }

    #[test]
    fn a_cfg_that_adds_its_endpoints_and_sets_a_key_reports_nothing() {
        let folder = Folder::new();

        let scan = folder.scan(QUIET);

        assert_eq!(scan.findings, []);
        assert_eq!(states(&scan), [("server.cfg", CfgFileState::Read)]);
        assert_eq!(scan.endpoint, Some(SocketAddr::from(([127, 0, 0, 1], 30140))));
    }

    #[test]
    fn every_kind_is_reported_where_it_is_written() {
        for kind in FindingKind::ALL {
            let case = case(kind);

            let scan = case.folder.scan_with(&case.cfg, &case.context);

            let found = places(&scan, kind);
            assert!(
                found.contains(&case.at.to_owned()),
                "{kind:?} at {found:?}, not {}",
                case.at
            );
            let finding = scan.findings.iter().find(|finding| finding.kind == kind).unwrap();
            assert_eq!(finding.severity, kind.severity(), "{kind:?}");
        }
    }

    #[test]
    fn the_game_the_cfg_runs_is_checked_against_the_edition() {
        let mismatches = |edition: Edition, cfg: &str| {
            let folder = Folder::new();
            let scan = folder.scan_with(&format!("{QUIET}{cfg}"), &Context { edition, ..context() });
            places(&scan, FindingKind::GameMismatch)
        };

        assert_eq!(mismatches(Edition::Redm, ""), ["server.cfg"]);
        assert_eq!(mismatches(Edition::Redm, "set gamename gta5\n"), ["server.cfg:4"]);
        assert_eq!(mismatches(Edition::Redm, "gamename RDR3\n"), [] as [&str; 0]);
        assert_eq!(
            mismatches(Edition::FivemLegacy, "set gamename rdr3\n"),
            ["server.cfg:4"]
        );
        assert_eq!(
            mismatches(Edition::FivemEnhanced, "set gamename rdr3\n"),
            ["server.cfg:4"]
        );
        assert_eq!(mismatches(Edition::FivemEnhanced, ""), [] as [&str; 0]);
        assert_eq!(
            mismatches(Edition::FivemLegacy, "gamename gta6\n"),
            [] as [&str; 0]
        );
        // `exec @…` is never read: it may set the game.
        assert_eq!(mismatches(Edition::Redm, "exec @cfg/game.cfg\n"), [] as [&str; 0]);
    }

    #[test]
    fn a_pool_keeps_the_last_increase_fxserver_takes_from_every_file_the_chain_runs() {
        let folder = Folder::new();
        folder.file(
            "pools.cfg",
            "increase_pool_size \"TxdStore\" 60000
increase_pool_size TxdStore 32000
",
        );
        let scan = folder.scan(&format!(
            "{QUIET}increase_pool_size \"TxdStore\" 6000
             increase_pool_size \"txdstore\" 9000
             increase_pool_size \"CMoveObject\" 15
             increase_pool_size \"TxdStore\" lots
             exec pools.cfg
"
        ));

        assert_eq!(scan.pool_increases.len(), 5);
        assert_eq!(scan.pool_increase("TxdStore", 50_000), 32_000);
        assert_eq!(scan.pool_increase("TxdStore", 20_000), 6_000);
        assert_eq!(scan.pool_increase("CMoveObject", 600), 15);
        assert_eq!(scan.pool_increase("Object", 2_000), 0);
    }

    #[test]
    fn a_legacy_cfg_run_by_cfx_server_is_told_what_it_reads_otherwise() {
        // Lines of the cfg a FiveM Legacy server ran on cfx-server on 2026-12-04, whose log
        // answered each of them.
        let cfg = format!(
            "{QUIET}endpoint_add_tcp \"0.0.0.0:30120\"\n\
             set sv_protectServerEntities true\n\
             sv_requestParanoia 2\n\
             set sv_endpointprivacy true\n\
             increase_pool_size \"TxdStore\" 50000\n\
             increase_pool_size \"Object\" 4000\n\
             set moo 31337\n\
             set sv_enforceGameBuild 1\n"
        );
        let found = |edition: Edition| {
            let folder = Folder::new();
            let scan = folder.scan_with(&cfg, &Context { edition, ..context() });
            scan.findings
                .iter()
                .filter(|finding| finding.kind != FindingKind::EndpointUnpaired)
                .map(|finding| {
                    (
                        finding.kind,
                        finding.line,
                        finding.params.name.clone(),
                        finding.params.instead.clone(),
                    )
                })
                .collect::<Vec<_>>()
        };
        let name = |name: &str| Some(name.to_owned());

        assert_eq!(found(Edition::FivemLegacy), []);
        assert_eq!(
            found(Edition::FivemEnhanced),
            [
                (FindingKind::EndpointsOnEnhanced, Some(4), None, None),
                (
                    FindingKind::NoEffectOnEnhanced,
                    Some(5),
                    name("sv_protectServerEntities"),
                    name("sv_entityLockdown")
                ),
                (
                    FindingKind::RemovedOnEnhanced,
                    Some(6),
                    name("sv_requestParanoia"),
                    None
                ),
                (
                    FindingKind::RemovedOnEnhanced,
                    Some(7),
                    name("sv_endpointprivacy"),
                    None
                ),
                (FindingKind::PoolFixedOnEnhanced, Some(9), name("Object"), None),
                (
                    FindingKind::RemovedOnEnhanced,
                    Some(10),
                    name("moo"),
                    name("sv_devMode")
                ),
            ]
        );
    }

    #[test]
    fn line_numbers_hold_across_semicolons_and_block_comments() {
        let folder = Folder::new();

        let scan = folder.scan(&format!(
            "{QUIET}sv_hostname Lab; ensure monitor\n\
             /* ensure monitor */ set txAdminServerMode 1\n\
             \x20 ensure /* monitor */ txadmin // ensure monitor\n\
             # ensure monitor\n\
             start \"txAdminClient\";restart monitor\n"
        ));

        assert_eq!(
            places(&scan, FindingKind::StartsMonitor),
            ["server.cfg:4", "server.cfg:6", "server.cfg:8", "server.cfg:8"]
        );
        assert_eq!(places(&scan, FindingKind::SetsServerMode), ["server.cfg:5"]);
        let names: Vec<_> = scan
            .findings
            .iter()
            .filter_map(|finding| finding.params.name.as_deref())
            .collect();
        assert_eq!(
            names,
            ["monitor", "txadmin", "txadminclient", "monitor"],
            "the name Observer knows, whatever the cfg's case"
        );
    }

    #[test]
    fn the_resources_the_chain_starts_are_listed_once_in_order() {
        let folder = Folder::new();

        let scan = folder.scan(
            "ensure chat
start [qb]
ensure Chat
restart spawnmanager
",
        );

        assert_eq!(scan.started, ["chat", "[qb]", "spawnmanager"]);
    }

    #[test]
    fn each_convar_is_set_by_its_bare_name_or_any_set_command() {
        for form in ["", "set ", "sets ", "setr ", "seta ", "SET "] {
            let folder = Folder::new();
            let cfg = [
                "endpoint_add_tcp \"0.0.0.0:30140\"",
                "endpoint_add_udp \"0.0.0.0:30140\"",
                "sv_licenseKey cfxk_ObserverLabFixture_k3y",
                "sv_hostname \"^2Observer\tlab\"",
                "sv_maxclients 48",
                "gamename rdr3",
                "sv_enforceGameBuild 1491",
                "onesync legacy",
                "txAdminServerMode true",
                "monitorMode true",
                "observer_txadmin_events 1",
                "observer_bridge observer",
                "sv_prometheusBasicAuthUser observer",
                "sv_prometheusBasicAuthPassword secret",
                "sv_playersToken abc",
            ]
            .map(|line| match line.split_once(' ') {
                Some((convar, value)) if !convar.starts_with("endpoint") => format!("{form}{convar} {value}"),
                _ => line.to_owned(),
            })
            .join("\n");
            let redm = Context {
                edition: Edition::Redm,
                ..context()
            };

            let scan = folder.scan_with(&cfg, &redm);

            assert_eq!(
                scan.facts,
                CfgFacts {
                    game: Some(Game::Rdr3),
                    endpoints: vec![
                        Endpoint {
                            protocol: EndpointProtocol::Tcp,
                            address: "0.0.0.0:30140".to_owned(),
                        },
                        Endpoint {
                            protocol: EndpointProtocol::Udp,
                            address: "0.0.0.0:30140".to_owned(),
                        },
                    ],
                    max_clients: Some(48),
                    onesync: Some(OneSync::Legacy),
                    hostname: Some("^2Observerlab".to_owned()),
                    licence: LicenceState::Set,
                    game_build: Some(1491),
                },
                "{form:?}"
            );
            let found: Vec<_> = scan
                .findings
                .iter()
                .map(|finding| (finding.kind, finding.params.name.as_deref()))
                .collect();
            let observer = |name| (FindingKind::SetsObserverConvar, Some(name));
            assert_eq!(
                found,
                [
                    observer("onesync"),
                    (FindingKind::SetsServerMode, None),
                    (FindingKind::SetsMonitorMode, None),
                    observer("observer_txadmin_events"),
                    observer("observer_bridge"),
                    observer("sv_prometheusBasicAuthUser"),
                    observer("sv_prometheusBasicAuthPassword"),
                    observer("sv_playersToken"),
                ],
                "{form:?}"
            );
        }
    }

    #[test]
    fn a_set_without_a_value_sets_nothing() {
        let folder = Folder::new();

        let scan = folder.scan(&format!("{QUIET}set txAdminServerMode\nsv_hostname\n"));

        assert_eq!(scan.findings, []);
        assert_eq!(scan.facts.hostname, None);
    }

    #[test]
    fn the_last_setter_wins() {
        let folder = Folder::new();
        folder.file(
            "configs/more.cfg",
            "sv_hostname Second\nsv_maxclients 64\nsv_licenseKey changeme\n",
        );

        let scan = folder.scan(&format!(
            "sv_hostname First\nsv_licenseKey \"\"\nexec configs/more.cfg\nsv_maxclients 10\n{QUIET}onesync off\nonesync on\n"
        ));

        assert_eq!(scan.facts.hostname.as_deref(), Some("Second"));
        assert_eq!(scan.facts.max_clients, Some(10));
        assert_eq!(scan.facts.licence, LicenceState::Set);
        assert_eq!(scan.facts.onesync, Some(OneSync::On));
        assert_eq!(places(&scan, FindingKind::LicenceUnusable), Vec::<String>::new());
    }

    fn arguments(pairs: &[(&str, &str)]) -> Vec<ExtraArgument> {
        pairs
            .iter()
            .map(|&(name, value)| ExtraArgument {
                name: name.to_owned(),
                value: value.to_owned(),
            })
            .collect()
    }

    #[test]
    fn the_extra_arguments_are_set_before_the_cfg_runs_and_its_own_settings_win() {
        let folder = Folder::new();
        let context = Context {
            edition: Edition::Redm,
            onesync: OneSync::Off,
            arguments: arguments(&[
                ("gamename", "rdr3"),
                ("sv_maxclients", "64"),
                ("sv_hostname", "Args"),
            ]),
            ..context()
        };

        let alone = folder.scan_with(QUIET, &context);
        let after = folder.scan_with(&format!("{QUIET}sv_maxclients 32\nsv_hostname Cfg\n"), &context);

        assert_eq!(alone.facts.game, Some(Game::Rdr3));
        assert_eq!(alone.facts.max_clients, Some(64));
        assert_eq!(alone.facts.hostname.as_deref(), Some("Args"));
        let needs = alone
            .findings
            .iter()
            .map(|finding| {
                (
                    finding.kind,
                    finding.file.as_str(),
                    finding.line,
                    finding.argument,
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(needs, [(FindingKind::MaxClientsNeedOneSync, "", None, Some(2))]);
        assert_eq!(after.findings, []);
        assert_eq!(after.facts.max_clients, Some(32));
        assert_eq!(after.facts.hostname.as_deref(), Some("Cfg"));
    }

    #[test]
    fn an_extra_argument_counts_where_the_cfg_sets_the_same_thing_again() {
        let folder = Folder::new();
        let context = Context {
            arguments: arguments(&[("gamename", "rdr3")]),
            convars: Some(Vec::new()),
            ..context()
        };

        let scan = folder.scan_with(&format!("{QUIET}set gamename gta5\n"), &context);

        assert_eq!(places(&scan, FindingKind::GameTwice), ["server.cfg:4"]);
        assert_eq!(scan.facts.game, Some(Game::Gta5));
        assert_eq!(
            settings(&scan)
                .into_iter()
                .map(|(name, ..)| name)
                .collect::<Vec<_>>(),
            ["sv_licenseKey", "gamename"],
            "the cfg's settings alone are listed"
        );
    }

    fn listing(launch: &[&str]) -> Context {
        Context {
            convars: Some(launch.iter().map(|name| (*name).to_owned()).collect()),
            ..context()
        }
    }

    fn settings(scan: &Scan) -> Vec<(String, Option<String>, CfgSetCommand, String, u32)> {
        scan.convars
            .iter()
            .map(|set| {
                (
                    set.name.clone(),
                    set.value.clone(),
                    set.command,
                    set.file.clone(),
                    set.line,
                )
            })
            .collect()
    }

    #[test]
    fn the_convars_the_chain_sets_are_listed_in_the_order_fxserver_runs_them() {
        let folder = Folder::new();
        folder.file("configs/more.cfg", "setr game_locale fr\nsv_maxclients 64\n");

        let scan = folder.scan_with(
            &format!(
                "{QUIET}set sv_hostname \"Observer lab\"; sets tags \"rp, fr\"\n\
                 exec configs/more.cfg\n\
                 seta observer_lab 1\n\
                 ensure chat\n\
                 add_ace group.admin command allow\n\
                 lab_convar 12\n\
                 sv_pureLevel 1\n\
                 set onesync legacy\n\
                 set lonely\n"
            ),
            &listing(&["LAB_CONVAR"]),
        );

        let at = |name: &str, value: &str, command, file: &str, line| {
            (
                name.to_owned(),
                Some(value.to_owned()),
                command,
                file.to_owned(),
                line,
            )
        };
        assert_eq!(
            settings(&scan),
            [
                // The key `QUIET` sets by its name alone: a secret, listed without its value.
                (
                    "sv_licenseKey".to_owned(),
                    None,
                    CfgSetCommand::Bare,
                    "server.cfg".to_owned(),
                    3
                ),
                at("sv_hostname", "Observer lab", CfgSetCommand::Set, "server.cfg", 4),
                at("tags", "rp, fr", CfgSetCommand::Sets, "server.cfg", 4),
                at("game_locale", "fr", CfgSetCommand::Setr, "configs/more.cfg", 1),
                at("sv_maxclients", "64", CfgSetCommand::Bare, "configs/more.cfg", 2),
                at("observer_lab", "1", CfgSetCommand::Seta, "server.cfg", 6),
                at("lab_convar", "12", CfgSetCommand::Bare, "server.cfg", 9),
                at("sv_pureLevel", "1", CfgSetCommand::Bare, "server.cfg", 10),
                at("onesync", "legacy", CfgSetCommand::Set, "server.cfg", 11),
            ]
        );
        assert!(scan.convars_complete);
    }

    #[test]
    fn the_value_of_a_secret_never_leaves_the_list() {
        let folder = Folder::new();

        let scan = folder.scan_with(
            "set rcon_password hunter2\n\
             set mysql_connection_string \"mysql://observer:pass@localhost/lab\"\n\
             set my_api_key abc\n\
             set lab_webhook \"https://discord.com/api/webhooks/1/s3cret\"\n\
             set sv_projectName Lab\n",
            &listing(&[]),
        );

        let values: Vec<_> = scan
            .convars
            .iter()
            .map(|set| (set.name.as_str(), set.value.as_deref()))
            .collect();
        assert_eq!(
            values,
            [
                ("rcon_password", None),
                ("mysql_connection_string", None),
                ("my_api_key", None),
                ("lab_webhook", Some("https://discord.com/api/webhooks/[REDACTED]")),
                ("sv_projectName", Some("Lab")),
            ]
        );
        assert!(!format!("{:?}", scan.convars).contains("hunter2"));
    }

    #[test]
    fn a_file_left_unread_or_too_many_settings_leave_the_list_incomplete() {
        let folder = Folder::new();
        // It exists, so FXServer runs it, but it is outside the data folder.
        fs::write(folder.dir.path().join("outside.cfg"), "set b 2\n").unwrap();
        let unread = folder.scan_with("exec ../outside.cfg\nset a 1\n", &listing(&[]));
        let mut many = String::new();
        for index in 0..=MAX_CONVARS {
            writeln!(many, "set lab_{index} 1").unwrap();
        }
        let crowded = folder.scan_with(&many, &listing(&[]));
        let quiet = folder.scan(&many);

        assert!(!unread.convars_complete);
        assert_eq!(crowded.convars.len(), MAX_CONVARS);
        assert!(!crowded.convars_complete);
        assert_eq!(quiet.convars, []);
    }

    #[test]
    fn the_licence_is_judged_by_its_shape_alone() {
        let state = |line: &str| {
            let folder = Folder::new();
            let scan = folder.scan(&format!(
                "endpoint_add_tcp \"0.0.0.0:30140\"\nendpoint_add_udp \"0.0.0.0:30140\"\n{line}\n"
            ));
            let reported = scan
                .findings
                .iter()
                .find(|finding| {
                    matches!(
                        finding.kind,
                        FindingKind::LicenceMissing | FindingKind::LicenceUnusable
                    )
                })
                .map(|finding| (finding.kind, finding.params.licence));
            (scan.facts.licence, reported)
        };
        let unusable = |licence| Some((FindingKind::LicenceUnusable, Some(licence)));

        assert_eq!(
            state(""),
            (LicenceState::Missing, Some((FindingKind::LicenceMissing, None)))
        );
        assert_eq!(
            state("sv_licenseKey cfxk_1a2b3c4d5e6f_AbC123"),
            (LicenceState::Set, None)
        );
        assert_eq!(
            state(&format!("sv_licenseKey {}", "a1".repeat(16))),
            (LicenceState::Set, None)
        );
        for placeholder in [
            "sv_licenseKey \"\"",
            "sv_licenseKey changeme",
            "set sv_licenseKey CHANGEME",
        ] {
            let expected = (LicenceState::Placeholder, unusable(LicenceState::Placeholder));
            assert_eq!(state(placeholder), expected, "{placeholder}");
        }
        let long_account = format!("sv_licenseKey cfxk_{}_x", "a".repeat(61));
        let long_secret = format!("sv_licenseKey cfxk_a_{}", "b".repeat(21));
        let short = format!("sv_licenseKey {}", "a".repeat(31));
        for malformed in [
            "sv_licenseKey cfxk_nounderscore",
            "sv_licenseKey cfxk__AbC123",
            long_account.as_str(),
            long_secret.as_str(),
            "sv_licenseKey abc-123",
            short.as_str(),
        ] {
            let expected = (LicenceState::Malformed, unusable(LicenceState::Malformed));
            assert_eq!(state(malformed), expected, "{malformed}");
        }
        assert_eq!(
            state("exec @keys/licence.cfg"),
            (LicenceState::Unknown, None),
            "a cfg that was not read may set it"
        );
    }

    #[test]
    fn the_report_never_carries_a_secret_written_in_the_cfg() {
        let folder = Folder::new();
        let secrets = [
            "cfxk_ObserverSecretKey_9x8y7z",
            "not-a-key-but-still-secret",
            "Hunter2-rcon",
            "mysql://observer:p4ssw0rd@localhost/es_extended",
        ];
        folder.file(
            "secrets.cfg",
            &format!(
                "sv_licenseKey {}\nset rcon_password \"{}\"\nset mysql_connection_string \"{}\"\n",
                secrets[0], secrets[2], secrets[3]
            ),
        );

        let scan = folder.scan(&format!(
            "endpoint_add_tcp \"0.0.0.0:30140\"\nendpoint_add_udp \"0.0.0.0:30140\"\n\
             exec secrets.cfg\nsv_licenseKey {}; ensure monitor\nrcon_password {}\n",
            secrets[1], secrets[2]
        ));

        assert_eq!(scan.facts.licence, LicenceState::Malformed);
        let report = serde_json::to_string(&(&scan.files, &scan.facts, &scan.findings)).unwrap();
        let printed = format!("{scan:?}");
        for secret in secrets {
            assert!(!report.contains(secret), "{secret} reached {report}");
            assert!(!printed.contains(secret), "{secret} reached {printed}");
        }
        assert_eq!(
            scan.database.as_ref().map(ConnectionString::expose),
            Some(secrets[3])
        );
    }

    #[test]
    fn the_last_connection_string_the_chain_sets_is_the_one_kept() {
        let folder = Folder::new();
        folder.file(
            "database.cfg",
            "setr mysql_connection_string \"mysql://first@localhost/es\"\n",
        );

        let scan = folder.scan(&format!(
            "{QUIET}exec database.cfg\nset MYSQL_CONNECTION_STRING \"server=db;database=es;password=x\"\n"
        ));
        let unset = folder.scan(QUIET);

        assert_eq!(
            scan.database.as_ref().map(ConnectionString::expose),
            Some("server=db;database=es;password=x")
        );
        assert_eq!(unset.database, None);
    }

    #[test]
    fn exec_follows_files_inside_the_data_folder_only() {
        let folder = Folder::new();
        fs::write(folder.dir.path().join("shared.cfg"), "ensure monitor\n").unwrap();
        folder.file(
            "configs/net.cfg",
            "exec configs/../server.cfg\nexec ./configs/net.cfg\n",
        );
        let absolute = folder.dir.path().join("shared.cfg");

        let scan = folder.scan(&format!(
            "{QUIET}exec configs/net.cfg\nexec missing.cfg\nexec ../shared.cfg\nexec \"{}\"\nexec @chat/extra.cfg\n",
            absolute.display().to_string().replace('\\', "\\\\")
        ));

        assert_eq!(
            states(&scan),
            [
                ("server.cfg", CfgFileState::Read),
                ("configs/net.cfg", CfgFileState::Read),
                ("server.cfg", CfgFileState::Repeated),
                ("configs/net.cfg", CfgFileState::Repeated),
                ("missing.cfg", CfgFileState::Missing),
                ("../shared.cfg", CfgFileState::Outside),
                (absolute.to_str().unwrap(), CfgFileState::Outside),
                ("@chat/extra.cfg", CfgFileState::Resource),
            ]
        );
        assert_eq!(
            places(&scan, FindingKind::ExecRepeated),
            ["configs/net.cfg:1", "configs/net.cfg:2"]
        );
        assert_eq!(places(&scan, FindingKind::StartsMonitor), Vec::<String>::new());
        assert_eq!(
            places(&scan, FindingKind::ExecOutside),
            ["server.cfg:6", "server.cfg:7"]
        );
    }

    fn sorted(executed: &Executed) -> Vec<String> {
        let mut paths: Vec<String> = executed.paths().iter().map(|path| path.join("/")).collect();
        paths.sort();
        paths
    }

    #[test]
    fn the_files_the_chain_runs_are_every_target_it_looks_up_found_or_not_outside_files_followed() {
        let folder = Folder::new();
        fs::write(folder.dir.path().join("shared.cfg"), "exec inner.cfg\n").unwrap();
        folder.file("configs/net.cfg", "exec configs/deeper.cfg\n");
        folder.file(
            "server.cfg",
            "exec configs/net.cfg\nexec missing/keys.txt\nexec ./configs/../perms.cfg\nexec ../shared.cfg\n",
        );
        folder.file("old/unused.cfg", "sv_hostname old\n");

        let executed = executed(&folder.data(), "server.cfg");

        assert!(executed.is_whole());
        assert_eq!(
            sorted(&executed),
            [
                "configs/deeper.cfg",
                "configs/net.cfg",
                "inner.cfg",
                "missing/keys.txt",
                "perms.cfg",
                "server.cfg"
            ]
        );
    }

    #[test]
    fn the_cache_reads_the_chain_again_once_a_file_it_read_or_looked_for_changes() {
        let folder = Folder::new();
        folder.file("server.cfg", "exec configs/net.cfg\n");
        folder.file("configs/net.cfg", "set a 1\n");
        let mut cache = ExecutedCache::new(folder.data(), "server.cfg".to_owned());

        assert_eq!(
            sorted(&cache.current(&folder.data())),
            ["configs/net.cfg", "server.cfg"]
        );
        assert_eq!(
            sorted(&cache.current(&folder.data())),
            ["configs/net.cfg", "server.cfg"]
        );
        folder.file("configs/net.cfg", "set a 1\nexec configs/keys.cfg\n");
        assert_eq!(
            sorted(&cache.current(&folder.data())),
            ["configs/keys.cfg", "configs/net.cfg", "server.cfg"]
        );
        folder.file("configs/keys.cfg", "exec secrets.cfg\n");
        let executed = cache.current(&folder.data());
        assert!(executed.is_whole());
        assert_eq!(
            sorted(&executed),
            ["configs/keys.cfg", "configs/net.cfg", "secrets.cfg", "server.cfg"]
        );
    }

    #[test]
    fn another_servers_chain_is_told_by_the_files_it_runs_in_this_folder() {
        let folder = Folder::new();
        let shared = folder.dir.path().join("shared");
        fs::create_dir_all(shared.join("db")).unwrap();
        folder.file(
            "server.cfg",
            "exec ../shared/db/keys.cfg
exec configs/net.cfg
",
        );
        let mut cache = ExecutedCache::new(folder.data(), "server.cfg".to_owned());

        let there = cache.current(&shared);

        assert!(there.is_whole());
        assert_eq!(sorted(&there), ["db/keys.cfg"]);
        assert_eq!(
            sorted(&cache.current(&folder.data())),
            ["configs/net.cfg", "server.cfg"]
        );
    }

    /// Opens `path` so that nothing else reads it until the file returned drops.
    #[cfg(windows)]
    fn locked(path: &Path) -> File {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(path)
            .unwrap()
    }

    #[cfg(windows)]
    #[test]
    fn a_file_of_the_chain_that_cannot_be_read_leaves_it_unknown_until_it_is_read() {
        let folder = Folder::new();
        folder.file(
            "server.cfg",
            "exec configs/net.cfg
",
        );
        folder.file(
            "configs/net.cfg",
            "exec configs/keys.cfg
",
        );
        folder.file(
            "configs/keys.cfg",
            "rcon_password hunter2
",
        );
        let mut cache = ExecutedCache::new(folder.data(), "server.cfg".to_owned());

        let held = locked(&folder.data().join("configs/net.cfg"));
        let while_held = cache.current(&folder.data());
        drop(held);
        let after = cache.current(&folder.data());

        assert!(!while_held.is_whole(), "{while_held:?}");
        assert!(after.is_whole());
        assert_eq!(
            sorted(&after),
            ["configs/keys.cfg", "configs/net.cfg", "server.cfg"]
        );
    }

    #[test]
    fn a_chain_with_a_file_left_unread_is_not_known_whole_and_a_missing_cfg_runs_nothing_else() {
        let folder = Folder::new();
        folder.file("server.cfg", "exec @chat/extra.cfg\nexec configs/net.cfg\n");

        let resource = executed(&folder.data(), "server.cfg");
        let missing = executed(&folder.data(), "other.cfg");

        assert!(!resource.is_whole());
        assert_eq!(sorted(&resource), ["configs/net.cfg", "server.cfg"]);
        assert!(missing.is_whole());
        assert_eq!(sorted(&missing), ["other.cfg"]);
    }

    #[test]
    fn a_target_written_in_full_or_through_its_parent_is_followed_when_it_resolves_inside() {
        let folder = Folder::new();
        folder.file(
            "configs/net.cfg",
            "endpoint_add_tcp \"0.0.0.0:30140\"\nendpoint_add_udp \"0.0.0.0:30140\"\n",
        );
        folder.file("configs/keys.cfg", "sv_licenseKey cfxk_ObserverLabFixture_k3y\n");
        let absolute = folder.data().join("configs").join("net.cfg");

        let scan = folder.scan(&format!(
            "exec \"{}\"\nexec ../data/configs/keys.cfg\n",
            absolute.display().to_string().replace('\\', "\\\\")
        ));

        assert_eq!(
            states(&scan),
            [
                ("server.cfg", CfgFileState::Read),
                ("configs/net.cfg", CfgFileState::Read),
                ("configs/keys.cfg", CfgFileState::Read),
            ]
        );
        assert_eq!(scan.findings, []);
        assert_eq!(scan.endpoint, Some(SocketAddr::from(([127, 0, 0, 1], 30140))));
    }

    #[test]
    fn the_data_folder_itself_is_named_as_written() {
        let folder = Folder::new();

        let scan = folder.scan(&format!("{QUIET}exec .\nexec ../data\n"));

        assert_eq!(
            states(&scan),
            [
                ("server.cfg", CfgFileState::Read),
                (".", CfgFileState::Missing),
                ("../data", CfgFileState::Missing),
            ]
        );
        assert_eq!(
            places(&scan, FindingKind::ExecMissing),
            ["server.cfg:4", "server.cfg:5"]
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_target_on_another_host_is_left_unresolved() {
        let folder = Folder::new();
        let launch = Context {
            follow_outside: true,
            ..context()
        };

        let scan = folder.scan_with(
            &format!(
                "{QUIET}{}\n{}\n",
                r"exec \\localhost\observer-lab\net.cfg", r#"exec "//localhost/observer-lab/keys.cfg""#
            ),
            &launch,
        );

        assert_eq!(
            states(&scan),
            [
                ("server.cfg", CfgFileState::Read),
                (r"\\localhost\observer-lab\net.cfg", CfgFileState::Outside),
                ("//localhost/observer-lab/keys.cfg", CfgFileState::Outside),
            ]
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_target_on_a_drive_without_its_root_is_left_unresolved() {
        let folder = Folder::new();
        folder.file("net.cfg", "endpoint_add_tcp \"0.0.0.0:30150\"\n");
        let data = folder.data();
        let Some(Component::Prefix(drive)) = data.components().next() else {
            panic!("{} is on no drive", data.display());
        };
        let drive = drive.as_os_str().to_str().unwrap();
        let launch = Context {
            follow_outside: true,
            ..context()
        };

        let scan = folder.scan_with(
            &format!("{QUIET}exec {drive}net.cfg\nexec \"{drive}\\net.cfg\"\n"),
            &launch,
        );

        let written = format!("{drive}net.cfg");
        assert_eq!(
            states(&scan),
            [
                ("server.cfg", CfgFileState::Read),
                (written.as_str(), CfgFileState::Outside),
                (written.as_str(), CfgFileState::Outside),
            ],
            "the quotes drop the backslash"
        );
    }

    #[test]
    fn a_link_out_of_the_data_folder_is_not_followed() {
        let folder = Folder::new();
        fs::write(folder.dir.path().join("shared.cfg"), "ensure monitor\n").unwrap();
        let link = folder.data().join("linked.cfg");
        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(folder.dir.path().join("shared.cfg"), &link);
        #[cfg(windows)]
        let linked = std::os::windows::fs::symlink_file(folder.dir.path().join("shared.cfg"), &link);
        if linked.is_err() {
            // Windows grants links to administrators and developer mode only.
            return;
        }

        let scan = folder.scan(&format!("{QUIET}exec linked.cfg\n"));

        assert_eq!(
            states(&scan),
            [
                ("server.cfg", CfgFileState::Read),
                ("linked.cfg", CfgFileState::Outside)
            ]
        );
        assert_eq!(kinds(&scan), [FindingKind::ExecOutside]);
    }

    #[test]
    fn exec_stops_five_files_deep() {
        let folder = Folder::new();
        for depth in 1..=6 {
            folder.file(&format!("c{depth}.cfg"), &format!("exec c{}.cfg\n", depth + 1));
        }

        let scan = folder.scan(&format!("{QUIET}exec c1.cfg\n"));

        let read = scan
            .files
            .iter()
            .filter(|file| file.state == CfgFileState::Read)
            .count();
        assert_eq!(read, 6, "the cfg and five below it");
        assert_eq!(
            scan.files[6],
            CfgFile {
                path: "c6.cfg".to_owned(),
                state: CfgFileState::TooDeep
            }
        );
        assert_eq!(scan.facts.licence, LicenceState::Set);
    }

    #[test]
    fn a_scan_reads_32_files_of_1_mib_at_most() {
        let folder = Folder::new();
        let mut cfg = QUIET.to_owned();
        for index in 0..40 {
            folder.file(&format!("part{index}.cfg"), "sv_hostname Part\n");
            writeln!(cfg, "exec part{index}.cfg").unwrap();
        }
        let large = Folder::new();
        large.file("large.cfg", &"# padding\n".repeat(110_000));

        let many = folder.scan(&cfg);
        let oversized = large.scan("exec large.cfg\nsv_licenseKey cfxk_ObserverLabFixture_k3y\n");

        let count = |state| many.files.iter().filter(|file| file.state == state).count();
        assert_eq!((count(CfgFileState::Read), count(CfgFileState::TooMany)), (32, 9));
        assert_eq!(
            states(&oversized),
            [
                ("server.cfg", CfgFileState::Read),
                ("large.cfg", CfgFileState::TooLarge)
            ]
        );
        assert_eq!(oversized.findings[0].kind, FindingKind::NoEndpoint);
        assert_eq!(
            oversized.findings[0].severity,
            Severity::Warning,
            "the file left unread may add them"
        );
        assert!(matches!(
            read(&large.data().join("large.cfg")),
            Err(ReadError::TooLarge)
        ));
    }

    #[test]
    fn exec_targets_are_looked_up_256_times_at_most() {
        let folder = Folder::new();
        folder.file("keys.cfg", "sv_licenseKey cfxk_ObserverLabFixture_k3y\n");
        let endpoints = QUIET.lines().take(2).collect::<Vec<_>>().join("\n");

        let scan = folder.scan(&format!(
            "{endpoints}\n{}exec keys.cfg\n",
            "exec server.cfg\n".repeat(MAX_LOOKUPS)
        ));

        assert_eq!(places(&scan, FindingKind::ExecRepeated).len(), MAX_PER_KIND);
        assert_eq!(scan.files.len(), MAX_LISTED);
        assert_eq!(
            scan.facts.licence,
            LicenceState::Unknown,
            "the target past them may set it"
        );
    }

    #[test]
    fn no_endpoint_blocks_unless_a_file_left_unread_may_add_them() {
        let folder = Folder::new();

        let alone = folder.scan("sv_licenseKey cfxk_ObserverLabFixture_k3y\n");
        let with_resource =
            folder.scan("sv_licenseKey cfxk_ObserverLabFixture_k3y\nexec @net/endpoints.cfg\n");

        let severity = |scan: &Scan| {
            scan.findings
                .iter()
                .find(|finding| finding.kind == FindingKind::NoEndpoint)
                .map(|finding| finding.severity)
        };
        assert_eq!(severity(&alone), Some(Severity::Blocking));
        assert_eq!(severity(&with_resource), Some(Severity::Warning));
    }

    #[test]
    fn endpoints_pair_by_address_and_name_what_is_wrong_with_each() {
        let folder = Folder::new();
        let panel = SocketAddr::from(([0, 0, 0, 0], 40125));
        let context = Context {
            panel: Some(panel),
            ..context()
        };

        let scan = folder.scan_with(
            "endpoint_add_tcp \"0.0.0.0:30140\"\n\
             endpoint_add_udp 0.0.0.0:30140\n\
             endpoint_add_tcp \"[::]:30141\"\n\
             endpoint_add_tcp \"127.0.0.1:40125\"\n\
             endpoint_add_udp \"127.0.0.1:40125\"\n\
             endpoint_add_tcp\n\
             endpoint_add_tcp \"0.0.0.0:30140\" extra\n\
             endpoint_add_udp \"0.0.0.0:99999\"\n\
             endpoint_add_udp \"server.example.com:30140\"\n\
             sv_licenseKey cfxk_ObserverLabFixture_k3y\n",
            &context,
        );

        let found: Vec<_> = scan
            .findings
            .iter()
            .map(|finding| {
                (
                    finding.kind,
                    finding.line,
                    finding.params.protocol,
                    finding.params.address.as_deref(),
                )
            })
            .collect();
        let (tcp, udp) = (Some(EndpointProtocol::Tcp), Some(EndpointProtocol::Udp));
        assert_eq!(
            found,
            [
                (
                    FindingKind::EndpointReserved,
                    Some(4),
                    tcp,
                    Some("127.0.0.1:40125")
                ),
                (
                    FindingKind::EndpointOnPanel,
                    Some(4),
                    tcp,
                    Some("127.0.0.1:40125")
                ),
                (
                    FindingKind::EndpointReserved,
                    Some(5),
                    udp,
                    Some("127.0.0.1:40125")
                ),
                (FindingKind::EndpointInvalid, Some(6), tcp, None),
                (FindingKind::EndpointInvalid, Some(7), tcp, Some("0.0.0.0:30140")),
                (FindingKind::EndpointInvalid, Some(8), udp, Some("0.0.0.0:99999")),
                (
                    FindingKind::EndpointInvalid,
                    Some(9),
                    udp,
                    Some("server.example.com:30140")
                ),
                (FindingKind::EndpointUnpaired, Some(3), tcp, Some("[::]:30141")),
            ]
        );
        assert_eq!(scan.facts.endpoints.len(), 5);
        assert_eq!(scan.endpoint, Some(SocketAddr::from(([127, 0, 0, 1], 30140))));
    }

    #[test]
    fn an_endpoint_another_server_adds_blocks_and_names_that_server() {
        let folder = Folder::new();
        let context = Context {
            others: vec![
                other(EndpointProtocol::Tcp, ([0, 0, 0, 0], 30120), "Test"),
                other(EndpointProtocol::Udp, ([0, 0, 0, 0], 30120), "Test"),
                other(EndpointProtocol::Tcp, ([127, 0, 0, 1], 30130), "Second"),
            ],
            ..context()
        };

        let scan = folder.scan_with(
            "endpoint_add_tcp \"127.0.0.1:30120\"\n\
             endpoint_add_udp \"127.0.0.1:30120\"\n\
             endpoint_add_tcp \"192.168.1.5:30130\"\n\
             endpoint_add_udp \"0.0.0.0:30130\"\n\
             endpoint_add_tcp \"0.0.0.0:30131\"\n\
             endpoint_add_udp \"0.0.0.0:30131\"\n\
             sv_licenseKey cfxk_ObserverLabFixture_k3y\n",
            &context,
        );

        let taken: Vec<_> = scan
            .findings
            .iter()
            .filter(|finding| finding.kind == FindingKind::EndpointOnOtherServer)
            .map(|finding| {
                (
                    finding.line,
                    finding.severity,
                    finding.params.address.as_deref(),
                    finding.params.server.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            taken,
            [
                (Some(1), Severity::Blocking, Some("127.0.0.1:30120"), Some("Test")),
                (Some(2), Severity::Blocking, Some("127.0.0.1:30120"), Some("Test")),
            ],
            "another address on the same port, or the other protocol, is left to the system"
        );
    }

    fn other(protocol: EndpointProtocol, address: impl Into<SocketAddr>, server: &str) -> OtherEndpoint {
        OtherEndpoint {
            protocol,
            address: address.into(),
            server: server.to_owned(),
        }
    }

    #[test]
    fn endpoints_past_the_64th_are_checked_alone_but_not_against_each_other() {
        let folder = Folder::new();
        let context = Context {
            panel: Some(SocketAddr::from(([127, 0, 0, 1], 30300))),
            ..context()
        };
        let mut cfg = "sv_licenseKey cfxk_ObserverLabFixture_k3y\n".to_owned();
        for port in 30200..30265 {
            writeln!(cfg, "endpoint_add_tcp \"127.0.0.1:{port}\"").unwrap();
        }
        cfg.push_str(
            "endpoint_add_tcp \"127.0.0.1:30200\"\n\
             endpoint_add_tcp \"0.0.0.0:30300\"\n\
             endpoint_add_udp \"not an address\"\n",
        );

        let scan = folder.scan_with(&cfg, &context);

        let found: Vec<_> = scan
            .findings
            .iter()
            .map(|finding| (finding.kind, finding.line))
            .collect();
        assert_eq!(
            found,
            [
                (FindingKind::EndpointOnPanel, Some(68)),
                (FindingKind::EndpointInvalid, Some(69)),
            ],
            "neither paired, a twin may be past them, nor compared"
        );
        assert_eq!(scan.facts.endpoints.len(), MAX_ENDPOINTS);
        assert_eq!(scan.endpoint, Some(SocketAddr::from(([127, 0, 0, 1], 30200))));
    }

    #[test]
    fn a_free_port_is_not_reported_and_ports_are_left_alone_unless_asked() {
        // The system hands out a TCP port without looking at UDP: the pair must be free for both.
        let address = std::iter::repeat_with(|| {
            let free = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            free.local_addr().unwrap()
        })
        .find(|address| UdpSocket::bind(address).is_ok())
        .unwrap();
        let held = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let taken = held.local_addr().unwrap();
        let folder = Folder::new();
        let cfg = |address: SocketAddr| {
            format!(
                "endpoint_add_tcp \"{address}\"\nendpoint_add_udp \"{address}\"\n\
                 sv_licenseKey cfxk_ObserverLabFixture_k3y\n"
            )
        };
        let probing = Context {
            probe_ports: true,
            ..context()
        };

        let free = folder.scan_with(&cfg(address), &probing);
        let running = folder.scan_with(&cfg(taken), &context());

        assert_eq!(free.findings, []);
        assert_eq!(running.findings, [], "FXServer may hold its own ports");
    }

    #[test]
    fn an_address_this_host_does_not_have_is_not_reported_in_use() {
        let folder = Folder::new();
        let probing = Context {
            probe_ports: true,
            ..context()
        };

        let scan = folder.scan_with(
            "endpoint_add_tcp \"192.0.2.10:30150\"\nendpoint_add_udp \"192.0.2.10:30150\"\n\
             sv_licenseKey cfxk_ObserverLabFixture_k3y\n",
            &probing,
        );

        assert_eq!(scan.findings, []);
    }

    #[test]
    fn a_started_name_must_be_a_resource_a_category_or_a_system_resource() {
        let folder = Folder::new();
        folder.resource("chat").resource("[local]/garage");
        let build = folder.dir.path().join("build/citizen/system_resources");
        fs::create_dir_all(build.join("spawnmanager")).unwrap();
        let context = Context {
            system_resources: Some(build),
            ..context()
        };

        let scan = folder.scan_with(
            &format!(
                "{QUIET}ensure chat\nensure GARAGE\nensure [local]\nstart spawnmanager\nensure observer\n\
                 ensure bank\nrestart bank\nensure [gangs]\n"
            ),
            &context,
        );

        let missing: Vec<_> = scan
            .findings
            .iter()
            .filter(|finding| finding.kind == FindingKind::ResourceMissing)
            .map(|finding| (finding.line, finding.params.name.as_deref()))
            .collect();
        // The bridge takes a name drawn for each start: `observer` is a resource like any other.
        assert_eq!(
            missing,
            [
                (Some(8), Some("observer")),
                (Some(9), Some("bank")),
                (Some(11), Some("[gangs]"))
            ]
        );
    }

    #[test]
    fn before_a_build_is_chosen_the_system_resources_every_build_holds_are_not_missing() {
        let folder = Folder::new();
        let cfg = format!("{QUIET}ensure chat\nensure yarn\nensure webpack\nensure bank\n");
        let missing = |edition: Edition| {
            let context = Context { edition, ..context() };
            places(&folder.scan_with(&cfg, &context), FindingKind::ResourceMissing)
        };

        assert_eq!(missing(Edition::FivemLegacy), ["server.cfg:7"]);
        assert_eq!(missing(Edition::Redm), ["server.cfg:7"]);
        assert_eq!(
            missing(Edition::FivemEnhanced),
            ["server.cfg:5", "server.cfg:6", "server.cfg:7"],
            "cfx-server holds no yarn or webpack"
        );
    }

    #[test]
    fn findings_of_one_kind_stop_at_twenty() {
        let folder = Folder::new();
        let mut starts = String::new();
        for index in 0..25 {
            writeln!(starts, "ensure monitor\nensure gone_{index}").unwrap();
        }

        let scan = folder.scan(&format!("{QUIET}{starts}"));

        assert_eq!(places(&scan, FindingKind::StartsMonitor).len(), 20);
        assert_eq!(places(&scan, FindingKind::ResourceMissing).len(), 20);
        let more = scan
            .findings
            .iter()
            .find(|finding| finding.kind == FindingKind::ResourceMissingMore)
            .unwrap();
        assert_eq!(more.params.count, Some(5));
    }

    #[test]
    fn missing_names_are_counted_once_each_up_to_5000() {
        let folder = Folder::new();
        let mut starts = String::new();
        for index in 0..MAX_MISSING_NAMES + 100 {
            writeln!(starts, "ensure gone_{index}").unwrap();
        }

        let scan = folder.scan(&format!("{QUIET}{starts}{starts}"));

        let more = scan
            .findings
            .iter()
            .find(|finding| finding.kind == FindingKind::ResourceMissingMore)
            .unwrap();
        assert_eq!(
            more.params.count,
            u32::try_from(MAX_MISSING_NAMES - MAX_PER_KIND).ok()
        );
    }

    /// Each resource command as `(verb, name, file:line)`.
    fn commands(scan: &Scan) -> Vec<(ResourceVerb, &str, String)> {
        scan.resource_commands
            .iter()
            .map(|command| {
                (
                    command.verb,
                    command.name.as_str(),
                    format!("{}:{}", command.file, command.line),
                )
            })
            .collect()
    }

    #[test]
    fn resource_commands_are_listed_in_the_order_fxserver_runs_them_through_exec() {
        use ResourceVerb::{Ensure, Restart, Start, Stop};

        let folder = Folder::new();
        folder.file(
            "configs/resources.cfg",
            "start Chat\nSTOP chat\nexec configs/maps.cfg\nensure garage\n",
        );
        folder.file("configs/maps.cfg", "ensure [Maps]; restart Chat\n");

        let scan = folder.scan(&format!(
            "{QUIET}ensure mapmanager\nexec configs/resources.cfg\nEnsure \"lb-phone\" // ensure bank\n\
             /* stop lb-phone */ stop [maps]\n"
        ));

        assert_eq!(
            commands(&scan),
            [
                (Ensure, "mapmanager", "server.cfg:4".to_owned()),
                (Start, "Chat", "configs/resources.cfg:1".to_owned()),
                (Stop, "chat", "configs/resources.cfg:2".to_owned()),
                (Ensure, "[Maps]", "configs/maps.cfg:1".to_owned()),
                (Restart, "Chat", "configs/maps.cfg:1".to_owned()),
                (Ensure, "garage", "configs/resources.cfg:4".to_owned()),
                (Ensure, "lb-phone", "server.cfg:6".to_owned()),
                (Stop, "[maps]", "server.cfg:7".to_owned()),
            ],
            "names as written, the files exec reaches where they run"
        );
        assert!(scan.resource_commands_complete);
    }

    #[test]
    fn only_a_command_with_one_name_starts_or_stops_resources() {
        let folder = Folder::new();
        folder.resource("chat").resource("garage");

        let scan = folder.scan(&format!(
            "{QUIET}ensure\nensure chat garage\nstop \"\"\nrestart chat \"\"\nstarts chat\n\
             set ensure chat\n# ensure chat\nensure {}\nstart garage\n",
            "a".repeat(MAX_RESOURCE_NAME_CHARS + 1)
        ));

        assert_eq!(
            commands(&scan),
            [(ResourceVerb::Start, "garage", "server.cfg:12".to_owned())]
        );
        assert!(
            scan.resource_commands_complete,
            "nothing FXServer runs was left out"
        );
        assert_eq!(
            places(&scan, FindingKind::ResourceMissing),
            ["server.cfg:11"],
            "the findings read the first word as before"
        );
    }

    #[test]
    fn a_name_of_255_characters_is_kept() {
        let folder = Folder::new();
        let name = "a".repeat(MAX_RESOURCE_NAME_CHARS);

        let scan = folder.scan(&format!("{QUIET}stop {name}\n"));

        assert_eq!(
            commands(&scan),
            [(ResourceVerb::Stop, name.as_str(), "server.cfg:4".to_owned())]
        );
    }

    #[test]
    fn resource_commands_stop_at_their_memory_and_say_so() {
        let folder = Folder::new();
        let cfg_file = "c".repeat(2000);
        let mut cfg = String::new();
        for index in 0..3000 {
            writeln!(cfg, "ensure r{index:04}").unwrap();
        }
        let resources = server_data::walk(&folder.data());

        let scan = scan(&folder.data(), &cfg_file, &cfg, &resources, &context());

        let each = size_of::<ResourceCommand>() + "r0000".len() + cfg_file.len();
        let kept = MAX_RESOURCE_COMMAND_BYTES / each;
        assert!(kept < 3000);
        assert_eq!(scan.resource_commands.len(), kept);
        let last = &scan.resource_commands[kept - 1];
        assert_eq!(
            (last.name.as_str(), last.line),
            (format!("r{:04}", kept - 1).as_str(), u32::try_from(kept).unwrap())
        );
        assert!(!scan.resource_commands_complete);
    }

    #[test]
    fn a_file_left_unread_leaves_the_resource_commands_incomplete() {
        let folder = Folder::new();
        for depth in 1..=6 {
            folder.file(&format!("c{depth}.cfg"), &format!("exec c{}.cfg\n", depth + 1));
        }

        let read = folder.scan(&format!(
            "{QUIET}ensure chat\nexec server.cfg\nexec missing.cfg\n"
        ));
        let resource = folder.scan(&format!("{QUIET}ensure chat\nexec @chat/extra.cfg\n"));
        let deep = folder.scan(&format!("{QUIET}exec c1.cfg\n"));

        assert!(read.resource_commands_complete, "a missing file runs nothing");
        assert!(!resource.resource_commands_complete);
        assert!(!deep.resource_commands_complete);
        assert_eq!(commands(&resource).len(), 1);
    }

    #[test]
    fn a_wildcard_is_reached_through_loopback() {
        assert_eq!(
            reachable("0.0.0.0:30140"),
            Some("127.0.0.1:30140".parse().unwrap())
        );
        assert_eq!(reachable("[::]:30140"), Some("[::1]:30140".parse().unwrap()));
        assert_eq!(
            reachable("192.0.2.4:30140"),
            Some("192.0.2.4:30140".parse().unwrap())
        );
        assert_eq!(reachable("not an address"), None);
    }
}
