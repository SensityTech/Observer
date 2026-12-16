//! What the Debug pages read: the events, the state bag writes and the outgoing HTTP requests
//! the server's resources count themselves, once the owner turned Debug on. Names, counts and
//! sizes over the last minutes, kept in memory: never what an event, a bag or a request carries.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::features::FeatureHold;

/// How far back a page looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum DebugWindow {
    #[serde(rename = "1m")]
    Minute,
    #[default]
    #[serde(rename = "5m")]
    FiveMinutes,
    #[serde(rename = "15m")]
    QuarterHour,
}

impl DebugWindow {
    pub const fn seconds(self) -> u32 {
        match self {
            Self::Minute => 60,
            Self::FiveMinutes => 300,
            Self::QuarterHour => 900,
        }
    }
}

/// `?window=` of the Debug routes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct DebugQuery {
    #[serde(default)]
    pub window: DebugWindow,
}

/// Where the counting stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DebugState {
    /// Turned off, or held off by the host: nothing runs, and the other Debug routes are refused.
    Off,
    /// On, but FXServer started before it was, or does not run: it counts from the next start.
    Waiting,
    /// The server that runs was started to count.
    Counting,
    /// On, but the build's scheduler was left as it was at this start: nothing is counted.
    Refused,
    /// On, but the server runs an edition whose builds have nothing to hook yet: FiveM Enhanced.
    NotInEdition,
}

/// What every Debug page says under its title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DebugStatus {
    pub state: DebugState,
    /// Whether FXServer runs now.
    pub running: bool,
    /// When the first report of this start came in.
    #[ts(as = "Option<String>")]
    pub since: Option<Timestamp>,
    /// How many resources report.
    pub reporting: u32,
    /// The started resources that do not: in JavaScript or C#, or with no script. The first
    /// hundred by name.
    pub silent: Vec<String>,
    pub silent_count: u32,
    /// Why the scheduler was left as it was, in the host's words.
    pub refused: Option<String>,
    /// What holds Debug off when the owner left it on.
    pub held: Option<FeatureHold>,
}

impl DebugStatus {
    pub fn off(held: Option<FeatureHold>) -> Self {
        Self {
            state: DebugState::Off,
            running: false,
            since: None,
            reporting: 0,
            silent: Vec::new(),
            silent_count: 0,
            refused: None,
            held,
        }
    }
}

/// Which way an event went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum EventWay {
    FromClients,
    ToClient,
    ToAll,
    /// Between the server's resources.
    Local,
    /// From the engine, such as `playerJoining`.
    FromEngine,
}

/// A count of events with the bytes they carried.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Flow {
    pub count: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EventTotals {
    pub to_clients: Flow,
    pub from_clients: Flow,
    /// Events received from the server's own resources.
    pub local: u64,
    /// In the handlers of the events received, in microseconds.
    pub handler_us: u64,
    /// Events clients sent that no resource opened to them.
    pub refused: u64,
    pub refused_players: u32,
}

/// The bytes that went to and came from clients in one slice of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TrafficPoint {
    #[ts(as = "String")]
    pub at: Timestamp,
    pub seconds: u32,
    pub to_clients: u64,
    pub from_clients: u64,
}

/// A client that sent an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct EventSender {
    pub player: u32,
    pub count: u64,
    pub bytes: u64,
}

/// An event in one way, over the resources that sent or received it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EventRow {
    pub name: String,
    pub way: EventWay,
    /// The first three by traffic.
    pub resources: Vec<String>,
    pub resource_count: u32,
    pub count: u64,
    pub bytes: u64,
    /// The largest single payload.
    pub largest: u64,
    pub handler_us: u64,
    /// Who sent it most, for an event from clients: five at most.
    pub senders: Vec<EventSender>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EventResourceRow {
    pub resource: String,
    pub to_clients: Flow,
    pub from_clients: Flow,
    /// Events received from the server's resources and from the engine.
    pub local: u64,
    pub handler_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct EventPlayerRow {
    pub player: u32,
    pub count: u64,
    pub bytes: u64,
    /// The event they sent most.
    pub top: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RefusedRow {
    pub name: String,
    /// Null when the scheduler did not say who.
    pub player: Option<u32>,
    pub resource: String,
    pub count: u64,
}

/// `GET /api/debug/events`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct DebugEvents {
    pub status: DebugStatus,
    /// The window's length.
    pub seconds: u32,
    pub totals: EventTotals,
    pub series: Vec<TrafficPoint>,
    /// By traffic, the first two hundred.
    pub events: Vec<EventRow>,
    pub resources: Vec<EventResourceRow>,
    pub players: Vec<EventPlayerRow>,
    pub refused: Vec<RefusedRow>,
    /// A resource or Observer kept less than there was.
    pub truncated: bool,
}

/// The bag a write went to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BagKind {
    Global,
    Player,
    Entity,
    LocalEntity,
    Other,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BagTotals {
    pub writes: u64,
    pub bytes: u64,
    /// Of the writes that went out to clients.
    pub replicated_bytes: u64,
    pub keys: u32,
    pub resources: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BagRow {
    pub key: String,
    pub kind: BagKind,
    pub resources: Vec<String>,
    pub resource_count: u32,
    pub count: u64,
    pub bytes: u64,
    pub largest: u64,
    /// How many of the writes went out to clients.
    pub replicated: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BagResourceRow {
    pub resource: String,
    pub count: u64,
    pub bytes: u64,
    pub replicated_bytes: u64,
    pub keys: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LargestWrite {
    /// The bag's own name, such as `player:41`.
    pub bag: String,
    pub key: String,
    pub resource: String,
    pub bytes: u64,
    pub replicated: bool,
}

/// `GET /api/debug/bags`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct DebugBags {
    pub status: DebugStatus,
    pub seconds: u32,
    pub totals: BagTotals,
    pub keys: Vec<BagRow>,
    pub resources: Vec<BagResourceRow>,
    pub largest: Vec<LargestWrite>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HttpTotals {
    pub requests: u64,
    /// Of the request bodies.
    pub bytes: u64,
    pub hosts: u32,
    pub resources: u32,
    /// The hosts no resource had called before, and nobody said they know.
    pub new_hosts: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HttpRow {
    pub host: String,
    pub method: String,
    pub resource: String,
    pub count: u64,
    pub bytes: u64,
    /// When this resource first called this host, as far as Observer saw.
    #[ts(as = "Option<String>")]
    pub first_called: Option<Timestamp>,
    /// First called after Observer's day of learning, and not marked as known since.
    pub new: bool,
}

/// `GET /api/debug/http`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DebugHttp {
    pub status: DebugStatus,
    pub seconds: u32,
    pub totals: HttpTotals,
    pub requests: Vec<HttpRow>,
    /// Until when every host is taken as known: the first day Debug counted.
    #[ts(as = "Option<String>")]
    pub learning_until: Option<Timestamp>,
    pub truncated: bool,
}

/// `POST /api/debug/http/known`: the owner knows why this resource calls this host.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct KnownHost {
    pub resource: String,
    pub host: String,
}

/// What the resources' threads ran over the window. Times in microseconds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ThreadTotals {
    /// Runs: what one thread did between two waits.
    pub runs: u64,
    pub busy_us: u64,
    /// Without what ran in other resources meanwhile.
    pub own_us: u64,
    pub longest_us: u64,
    /// What ran before awaited calls yielded.
    pub awaits_us: u64,
    /// The resources whose threads were timed.
    pub resources: u32,
    /// The resources that waited so often that their timing paused.
    pub paused: u32,
}

/// The threads' time in one slice of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ThreadPoint {
    #[ts(as = "String")]
    pub at: Timestamp,
    pub seconds: u32,
    pub busy_us: u64,
    pub own_us: u64,
    pub longest_us: u64,
    /// The hitches of FXServer's main thread.
    pub hitches: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ThreadResourceRow {
    pub resource: String,
    pub runs: u64,
    pub busy_us: u64,
    pub own_us: u64,
    pub longest_us: u64,
    pub longest_own_us: u64,
    /// When the longest run ended, to the second or so.
    #[ts(as = "Option<String>")]
    pub longest_at: Option<Timestamp>,
    /// The runs past the floor.
    pub over_floor: u64,
    pub awaits: u64,
    pub awaits_us: u64,
    pub paused: bool,
    /// False when a report of the resource held times its window could not: it backs no verdict.
    pub reliable: bool,
}

/// Where a resource's threads waited after running past the floor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ThreadSiteRow {
    pub resource: String,
    /// `file.lua:line` of the wait; `?` for a file whose lines were stripped; `?thread` for a
    /// thread's last run up to its return; `?call` for an event handler or an export call up to
    /// its first wait; empty when no frame of the resource was found.
    pub site: String,
    /// `first-last`, the lines of the function that waited; empty when unknown.
    pub lines: String,
    pub count: u64,
    pub busy_us: u64,
    pub own_us: u64,
    pub longest_us: u64,
    pub longest_own_us: u64,
    #[ts(as = "Option<String>")]
    pub longest_at: Option<Timestamp>,
    /// The longest hitch of the main thread while the longest run went on.
    pub hitch: Option<HitchLink>,
}

/// What the runs measured around a hitch can say of it. Never that a run caused it: the runs are
/// placed in time to about a second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HitchVerdict {
    /// One run long enough to account for it went on at that moment.
    Explained,
    /// Runs went on, none long enough alone.
    Concurrent,
    /// Several resources stalled at once: the process itself froze, not a script.
    HostStall,
    /// No run was measured then: JavaScript, C#, a thread that never waits, or the engine.
    Unexplained,
    /// The thread runs no Lua.
    NotLua,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct HitchLink {
    #[ts(as = "String")]
    pub at: Timestamp,
    pub ms: u64,
    pub verdict: HitchVerdict,
}

/// A run measured around a hitch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HitchRun {
    pub resource: String,
    pub site: String,
    pub lines: String,
    pub busy_us: u64,
    pub own_us: u64,
}

/// A thread of FXServer whose tick came late, as FXServer reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct HitchRow {
    /// When Observer read it: the end of the stall.
    #[ts(as = "String")]
    pub at: Timestamp,
    /// `svMain`, `svNetwork` or `svSync`.
    pub thread: String,
    pub ms: u64,
    pub verdict: HitchVerdict,
    /// The longest runs measured around it, by own time: five at most.
    pub runs: Vec<HitchRun>,
    /// How many resources ran long at that moment.
    pub stalled: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HitchTotal {
    pub thread: String,
    pub count: u32,
    pub longest_ms: u64,
    /// Observer forgot some of this window's: the count is a floor.
    pub truncated: bool,
}

/// `GET /api/debug/threads`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DebugThreads {
    pub status: DebugStatus,
    pub seconds: u32,
    /// Below it, a run is only in the totals.
    pub floor_ms: u64,
    pub totals: ThreadTotals,
    pub series: Vec<ThreadPoint>,
    /// By own time, the first two hundred.
    pub resources: Vec<ThreadResourceRow>,
    /// By longest run, the first two hundred.
    pub sites: Vec<ThreadSiteRow>,
    /// The main thread's first, newest first: fifty at most.
    pub hitches: Vec<HitchRow>,
    /// Every thread's, counted before `hitches` was cut.
    pub hitch_totals: Vec<HitchTotal>,
    pub truncated: bool,
}

/// What a capture of FXServer's profiler may ask for, and asks when nothing is said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProfilerTicks {
    pub min: u32,
    pub max: u32,
    pub default: u32,
}

/// Where the capture under way stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ProfilerStep {
    /// FXServer records, and stops by itself after the ticks asked.
    Recording,
    /// FXServer turns the recording into a trace, which Observer then reads.
    Reading,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProfilerRun {
    pub step: ProfilerStep,
    pub ticks: u32,
    #[ts(as = "String")]
    pub started_at: Timestamp,
    pub by: String,
}

/// Why a capture gave nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ProfilerFailure {
    /// FXServer stopped or started again during the capture.
    ServerRestarted,
    /// FXServer served no new trace in time.
    NoTrace,
    /// FXServer's HTTP endpoint could not be reached, or refused Observer's token.
    Unreachable,
    /// What FXServer served is not a trace of its profiler, or holds no tick.
    Unreadable,
    /// The trace was larger than Observer reads.
    TooLarge,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProfilerFailed {
    #[ts(as = "String")]
    pub at: Timestamp,
    pub by: String,
    pub failure: ProfilerFailure,
}

/// One capture, as listed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProfileSummary {
    pub id: u32,
    #[ts(as = "String")]
    pub at: Timestamp,
    pub by: String,
    /// The ticks asked.
    pub asked: u32,
    /// The ticks recorded, which may be fewer than asked when the recording was stopped.
    pub ticks: u32,
    /// From the first tick's start to the last one's end.
    pub span_us: u64,
    pub median_tick_us: u64,
    pub longest_tick_us: u64,
    /// The ticks longer than FXServer's 150 ms hitch threshold.
    pub slow_ticks: u32,
    /// The resource that ran longest, by own time.
    pub busiest: Option<String>,
}

/// `GET /api/debug/profiler`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DebugProfiler {
    /// Whether FXServer runs now, with its bridge up: a capture needs both.
    pub running: bool,
    pub ticks: ProfilerTicks,
    pub capture: Option<ProfilerRun>,
    /// Why the last capture gave nothing, until another one starts.
    pub failed: Option<ProfilerFailed>,
    /// Newest first, kept in memory: the last five.
    pub captures: Vec<ProfileSummary>,
}

/// `POST /api/debug/profiler`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ProfileRequest {
    pub ticks: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProfileResourceRow {
    pub resource: String,
    /// Without the other resources it ran, through an event it triggered.
    pub own_us: u64,
    pub ticks_us: u64,
    pub events_us: u64,
    /// The longest stay in it at once.
    pub longest_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProfileEventRow {
    pub resource: String,
    pub event: String,
    pub count: u64,
    pub total_us: u64,
    pub longest_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProfileThreadRow {
    pub resource: String,
    /// As FXServer names it: `<file>[<first>..<last>]`, or the name a script gave it.
    pub thread: String,
    pub runs: u64,
    pub total_us: u64,
    pub longest_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProfileTickResource {
    pub resource: String,
    pub own_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProfileSlowTick {
    /// Counted from 0, in the order they ran.
    pub index: u32,
    /// From the start of the recording.
    pub start_us: u64,
    pub duration_us: u64,
    /// The resources that ran longest in it: three at most.
    pub resources: Vec<ProfileTickResource>,
}

/// `GET /api/debug/profiler/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProfileDetail {
    pub summary: ProfileSummary,
    /// Each tick's length, in the order they ran.
    pub ticks_us: Vec<u64>,
    /// By own time, the first five hundred.
    pub resources: Vec<ProfileResourceRow>,
    pub events: Vec<ProfileEventRow>,
    pub threads: Vec<ProfileThreadRow>,
    /// The ten longest ticks.
    pub slowest: Vec<ProfileSlowTick>,
    /// Spans the trace opened and never closed, or the other way round.
    pub unmatched: u64,
}

/// `GET /api/debug/costs`: the server time each resource takes, for the Resources page, from what
/// Debug measures. A resource nothing measured is left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DebugCosts {
    pub status: DebugStatus,
    /// The window the threads' times are taken over.
    pub window: DebugWindow,
    /// The seconds of it that were counted.
    pub seconds: u32,
    /// The latest capture of FXServer's profiler made in the run that is up.
    pub capture: Option<CostCapture>,
    /// The most first: by the threads' time when measured, else by the capture's.
    pub resources: Vec<ResourceCost>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CostCapture {
    pub id: u32,
    #[ts(as = "String")]
    pub at: Timestamp,
    pub ticks: u32,
    pub span_us: u64,
}

/// Server time a second, in microseconds, by each way of measuring it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResourceCost {
    pub resource: String,
    /// Its Lua threads' own time over the window. Zero for a resource whose threads are timed and
    /// did not run; null for one the hook does not time.
    pub threads_us: Option<u64>,
    /// The timing paused for a while: the threads ran at least that long.
    pub paused: bool,
    /// False when a report held more time than its window could.
    pub reliable: bool,
    /// Its own time over the capture, every runtime of it: null when absent from the capture.
    pub capture_us: Option<u64>,
}
