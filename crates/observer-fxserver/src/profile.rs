//! FXServer's own profiler, as Observer drives it and reads what it recorded.
//!
//! `profiler record <ticks>` records that many ticks of the resource manager and stops by itself,
//! saying `Stopped the recording` on the `cmd` channel; `profiler view` turns the buffer into a
//! Chrome trace that FXServer then serves on `/profileData.json` (`Profiler.cpp`,
//! `InfoHttpHandler.cpp`). In the trace, each tick is the scope `Resource Manager Tick`; a
//! resource entered is `<cause> (<resource>)`, its cause `tick` or `event:<name>`; and each run of
//! a Lua thread while recording is the scope `thread <file>[<first>..<last>]`
//! (`LuaScriptRuntime.cpp`). Times are microseconds from the start of the recording.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fmt;
use std::net::SocketAddr;
use std::time::Duration;

use hyper::StatusCode;
use serde::Deserialize;

use crate::console::{ConsoleLine, LineKind, on_channel, plain};
use crate::health::{self, ProbeError};

/// What a capture may ask for: a tick is about 50 ms, so a few seconds to half a minute.
pub const MIN_TICKS: u32 = 20;
pub const MAX_TICKS: u32 = 600;
/// The trace of the busiest server Observer would read; past it the trace is refused.
pub const MAX_TRACE: usize = 192 * 1024 * 1024;
/// The path the trace is served on, the profiler's token in its query.
pub const TRACE_PATH: &str = "/profileData.json";
/// What FXServer says on the `cmd` channel once a recording stopped, by itself or asked.
pub const STOPPED: &str = "Stopped the recording";

const TICK_SCOPE: &str = "Resource Manager Tick";
const TICK_CAUSE: &str = "tick";
const EVENT_CAUSE: &str = "event:";
const THREAD_SCOPE: &str = "thread ";
const SLOWEST: usize = 10;
const SLOWEST_RESOURCES: usize = 3;
const MAX_ROWS: usize = 500;
const MAX_NAME: usize = 200;

/// Whether FXServer said on `line` that the recording of start `generation` stopped.
pub fn stopped(line: &ConsoleLine, generation: u32) -> bool {
    line.generation == generation
        && line.kind == LineKind::Stdout
        && on_channel(&plain(&line.text), "cmd").is_some_and(|text| text.trim_end() == STOPPED)
}

/// Where the trace of a run is read: the address the probes use, and the token the run was given.
#[derive(Clone)]
pub struct ProfileAccess {
    /// The start it belongs to.
    pub generation: u32,
    address: SocketAddr,
    token: String,
}

impl fmt::Debug for ProfileAccess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProfileAccess")
            .field("generation", &self.generation)
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

impl ProfileAccess {
    pub(crate) const fn new(generation: u32, address: SocketAddr, token: String) -> Self {
        Self {
            generation,
            address,
            token,
        }
    }

    /// The trace FXServer serves, as it is: `None` before any `profiler view`, which FXServer
    /// answers with `[]` and a 404. The token can only go in the query: FXServer reads it there.
    pub async fn trace(&self, limit: Duration) -> Result<Option<Vec<u8>>, ProbeError> {
        let path = format!("{TRACE_PATH}?token={}", self.token);
        let request = health::get(self.address, &path, &[], MAX_TRACE);
        let (status, body) = tokio::time::timeout(limit, request)
            .await
            .map_err(|_| ProbeError::TimedOut)??;
        match status {
            StatusCode::OK => Ok(Some(body.to_vec())),
            StatusCode::NOT_FOUND => Ok(None),
            StatusCode::UNAUTHORIZED => Err(ProbeError::Unauthorized),
            status => Err(ProbeError::Status(status.as_u16())),
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TraceError {
    #[error("the trace is not JSON FXServer's profiler writes: {0}")]
    Invalid(String),
    #[error("the trace holds no tick")]
    Empty,
}

#[derive(Deserialize)]
struct Trace<'a> {
    #[serde(rename = "traceEvents", borrow)]
    events: Vec<Event<'a>>,
}

#[derive(Deserialize)]
struct Event<'a> {
    #[serde(borrow)]
    ph: &'a str,
    #[serde(borrow, default)]
    name: std::borrow::Cow<'a, str>,
    #[serde(default)]
    ts: u64,
    #[serde(default)]
    tid: i64,
}

/// What one span of the trace was.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Span {
    Tick,
    /// A resource entered, for its tick or one of its events.
    Resource {
        resource: String,
        event: Option<String>,
    },
    Thread(String),
    /// A scope a script named itself.
    Scope,
}

impl Span {
    fn of(name: &str) -> Self {
        if name == TICK_SCOPE {
            return Self::Tick;
        }
        if let Some(thread) = name.strip_prefix(THREAD_SCOPE) {
            return Self::Thread(short(thread));
        }
        if let Some((cause, rest)) = name.rsplit_once(" (")
            && let Some(resource) = rest.strip_suffix(')')
            && !resource.is_empty()
        {
            if cause == TICK_CAUSE {
                return Self::Resource {
                    resource: short(resource),
                    event: None,
                };
            }
            if let Some(event) = cause.strip_prefix(EVENT_CAUSE) {
                return Self::Resource {
                    resource: short(resource),
                    event: Some(short(event)),
                };
            }
        }
        Self::Scope
    }
}

fn short(text: &str) -> String {
    text.chars().take(MAX_NAME).collect()
}

/// Time under a key: how often, how long in all, the longest once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Timed {
    pub count: u64,
    pub total_us: u64,
    pub longest_us: u64,
}

impl Timed {
    fn add(&mut self, us: u64) {
        self.count += 1;
        self.total_us += us;
        self.longest_us = self.longest_us.max(us);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResourceTime {
    pub resource: String,
    /// Without the other resources it ran: an event it triggered that they handle.
    pub own_us: u64,
    /// Its ticks, of all it ran itself.
    pub ticks_us: u64,
    /// Its event handlers, of all it ran itself.
    pub events_us: u64,
    /// The longest stay in it at once.
    pub longest_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventTime {
    pub resource: String,
    pub event: String,
    pub time: Timed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadTime {
    pub resource: String,
    /// The thread as FXServer names it: `<file>[<first>..<last>]`, or the name a script gave it.
    pub thread: String,
    /// Each run of it, without the other resources it ran.
    pub time: Timed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlowTick {
    /// Counted from 0, in the order they ran.
    pub index: u32,
    pub start_us: u64,
    pub duration_us: u64,
    /// The resources that ran longest in it, by own time.
    pub resources: Vec<(String, u64)>,
}

/// What a recording says, worked out from its trace.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Profile {
    /// Each tick's length, in the order they ran.
    pub ticks_us: Vec<u64>,
    /// From the first tick's start to the last one's end.
    pub span_us: u64,
    /// By own time.
    pub resources: Vec<ResourceTime>,
    /// By time in all.
    pub events: Vec<EventTime>,
    pub threads: Vec<ThreadTime>,
    pub slowest: Vec<SlowTick>,
    /// Spans the trace opened and never closed, or closed and never opened.
    pub unmatched: u64,
}

struct Open {
    span: Span,
    start: u64,
    /// The time of the resources entered inside it, for an own time.
    nested_resources: u64,
    /// The resource it runs in, for a thread or a scope.
    resource: Option<String>,
}

#[derive(Default)]
struct Walk {
    ticks: Vec<(u64, u64)>,
    tick_resources: HashMap<String, u64>,
    slowest: Vec<SlowTick>,
    resources: HashMap<String, ResourceTime>,
    events: HashMap<(String, String), Timed>,
    threads: HashMap<(String, String), Timed>,
    unmatched: u64,
}

impl Walk {
    fn close(&mut self, open: Open, end: u64, parent: Option<&mut Open>) {
        let total = end.saturating_sub(open.start);
        match open.span {
            Span::Tick => {
                let index = u32::try_from(self.ticks.len()).unwrap_or(u32::MAX);
                self.ticks.push((open.start, total));
                let mut resources: Vec<(String, u64)> =
                    std::mem::take(&mut self.tick_resources).into_iter().collect();
                resources.sort_by(|a, b| (Reverse(a.1), &a.0).cmp(&(Reverse(b.1), &b.0)));
                resources.truncate(SLOWEST_RESOURCES);
                self.slowest.push(SlowTick {
                    index,
                    start_us: open.start,
                    duration_us: total,
                    resources,
                });
                self.slowest
                    .sort_by_key(|tick| (Reverse(tick.duration_us), tick.index));
                self.slowest.truncate(SLOWEST);
            }
            Span::Resource { resource, event } => {
                let own = total.saturating_sub(open.nested_resources);
                *self.tick_resources.entry(resource.clone()).or_default() += own;
                let time = self
                    .resources
                    .entry(resource.clone())
                    .or_insert_with(|| ResourceTime {
                        resource: resource.clone(),
                        ..ResourceTime::default()
                    });
                time.own_us += own;
                time.longest_us = time.longest_us.max(total);
                match event {
                    Some(event) => {
                        time.events_us += own;
                        self.events.entry((resource, event)).or_default().add(own);
                    }
                    None => time.ticks_us += own,
                }
                if let Some(parent) = parent {
                    parent.nested_resources += total;
                }
            }
            Span::Thread(thread) => {
                let resource = open.resource.unwrap_or_default();
                let own = total.saturating_sub(open.nested_resources);
                self.threads.entry((resource, thread)).or_default().add(own);
                if let Some(parent) = parent {
                    parent.nested_resources += open.nested_resources;
                }
            }
            Span::Scope => {
                if let Some(parent) = parent {
                    parent.nested_resources += open.nested_resources;
                }
            }
        }
    }
}

/// Reads the trace `profiler view` made. Every thread of the trace is walked on its own stack;
/// only the spans above matter, and the frame markers and counters are passed by.
pub fn read(trace: &[u8]) -> Result<Profile, TraceError> {
    let trace: Trace<'_> =
        serde_json::from_slice(trace).map_err(|error| TraceError::Invalid(error.to_string()))?;
    let mut walk = Walk::default();
    let mut stacks: HashMap<i64, Vec<Open>> = HashMap::new();
    for event in trace.events {
        match event.ph {
            "B" => {
                let stack = stacks.entry(event.tid).or_default();
                let span = Span::of(&event.name);
                let resource = match &span {
                    Span::Resource { resource, .. } => Some(resource.clone()),
                    _ => stack.iter().rev().find_map(|open| match &open.span {
                        Span::Resource { resource, .. } => Some(resource.clone()),
                        _ => None,
                    }),
                };
                stack.push(Open {
                    span,
                    start: event.ts,
                    nested_resources: 0,
                    resource,
                });
            }
            "E" => {
                let stack = stacks.entry(event.tid).or_default();
                let Some(open) = stack.pop() else {
                    walk.unmatched += 1;
                    continue;
                };
                walk.close(open, event.ts, stack.last_mut());
            }
            _ => {}
        }
    }
    walk.unmatched += stacks.values().map(|stack| stack.len() as u64).sum::<u64>();
    if walk.ticks.is_empty() {
        return Err(TraceError::Empty);
    }
    Ok(walk.into_profile())
}

impl Walk {
    fn into_profile(self) -> Profile {
        let first = self.ticks.iter().map(|(start, _)| *start).min().unwrap_or(0);
        let last = self
            .ticks
            .iter()
            .map(|(start, length)| start + length)
            .max()
            .unwrap_or(0);
        let mut resources: Vec<ResourceTime> = self.resources.into_values().collect();
        resources.sort_by(|a, b| (Reverse(a.own_us), &a.resource).cmp(&(Reverse(b.own_us), &b.resource)));
        resources.truncate(MAX_ROWS);
        let mut events: Vec<EventTime> = self
            .events
            .into_iter()
            .map(|((resource, event), time)| EventTime {
                resource,
                event,
                time,
            })
            .collect();
        events.sort_by(|a, b| {
            (Reverse(a.time.total_us), &a.resource, &a.event).cmp(&(
                Reverse(b.time.total_us),
                &b.resource,
                &b.event,
            ))
        });
        events.truncate(MAX_ROWS);
        let mut threads: Vec<ThreadTime> = self
            .threads
            .into_iter()
            .map(|((resource, thread), time)| ThreadTime {
                resource,
                thread,
                time,
            })
            .collect();
        threads.sort_by(|a, b| {
            (Reverse(a.time.total_us), &a.resource, &a.thread).cmp(&(
                Reverse(b.time.total_us),
                &b.resource,
                &b.thread,
            ))
        });
        threads.truncate(MAX_ROWS);
        Profile {
            ticks_us: self.ticks.iter().map(|(_, length)| *length).collect(),
            span_us: last.saturating_sub(first),
            resources,
            events,
            threads,
            slowest: self.slowest,
            unmatched: self.unmatched,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    /// The browser thread of `Profiler.cpp`, where resources and scopes go.
    const SCRIPTS: i64 = 2;

    fn begin(name: &str, ts: u64) -> Value {
        json!({ "cat": "blink.user_timing", "name": name, "ph": "B", "ts": ts, "pid": 1, "tid": SCRIPTS })
    }

    fn end(name: &str, ts: u64) -> Value {
        json!({ "cat": "blink.user_timing", "name": name, "ph": "E", "ts": ts, "pid": 1, "tid": SCRIPTS })
    }

    fn frame(name: &str, ts: u64) -> Value {
        json!({ "cat": "disabled-by-default-devtools.timeline.frame", "name": name, "ph": "I", "s": "t", "ts": ts, "pid": 1, "tid": 1 })
    }

    /// Two ticks as `profiler view` writes them: the second has garage's thread run 240 ms, and
    /// an event garage triggers that chat handles inside it.
    fn trace() -> Vec<u8> {
        let events = vec![
            json!({ "cat": "__metadata", "name": "process_name", "ph": "M", "ts": 0, "pid": 1, "tid": 1, "args": { "name": "Browser" } }),
            frame("BeginFrame", 0),
            begin(TICK_SCOPE, 0),
            begin("tick (chat)", 100),
            end("tick (chat)", 400),
            begin("tick (garage)", 500),
            end("tick (garage)", 1500),
            end(TICK_SCOPE, 2000),
            frame("DrawFrame", 2000),
            frame("BeginFrame", 50_000),
            begin(TICK_SCOPE, 50_000),
            begin("tick (garage)", 50_100),
            begin("thread garage/server/main.lua[60..140]", 50_200),
            begin("event:garage:sync (chat)", 60_000),
            end("event:garage:sync (chat)", 70_000),
            end("thread garage/server/main.lua[60..140]", 290_200),
            end("tick (garage)", 290_300),
            begin("event:playerJoining (logs)", 291_000),
            end("event:playerJoining (logs)", 291_500),
            end(TICK_SCOPE, 292_000),
            frame("DrawFrame", 292_000),
            json!({ "cat": "disabled-by-default-devtools.screenshot", "name": "Screenshot", "ph": "O", "id": 1, "ts": 292_000, "pid": 1, "tid": 1, "args": { "snapshot": "…" } }),
        ];
        serde_json::to_vec(&json!({ "traceEvents": events })).unwrap()
    }

    #[test]
    fn a_trace_is_read_into_ticks_resources_events_and_threads() {
        let profile = read(&trace()).unwrap();

        assert_eq!(profile.ticks_us, [2000, 242_000]);
        assert_eq!(profile.span_us, 292_000);
        assert_eq!(profile.unmatched, 0);
        let garage = &profile.resources[0];
        assert_eq!(garage.resource, "garage");
        assert_eq!(garage.own_us, 1000 + 240_200 - 10_000, "chat's handler is chat's");
        assert_eq!((garage.ticks_us, garage.events_us), (garage.own_us, 0));
        assert_eq!(garage.longest_us, 240_200);
        let chat = profile
            .resources
            .iter()
            .find(|row| row.resource == "chat")
            .unwrap();
        assert_eq!(
            (chat.own_us, chat.ticks_us, chat.events_us),
            (10_300, 300, 10_000)
        );
        assert_eq!(profile.events[0].resource, "chat");
        assert_eq!(profile.events[0].event, "garage:sync");
        assert_eq!(
            profile.events[0].time,
            Timed {
                count: 1,
                total_us: 10_000,
                longest_us: 10_000
            }
        );
        assert_eq!(profile.events[1].event, "playerJoining");
        assert_eq!(profile.threads.len(), 1);
        let thread = &profile.threads[0];
        assert_eq!(
            (thread.resource.as_str(), thread.thread.as_str()),
            ("garage", "garage/server/main.lua[60..140]")
        );
        assert_eq!(
            thread.time,
            Timed {
                count: 1,
                total_us: 230_000,
                longest_us: 230_000
            },
            "less chat's handler"
        );
        assert_eq!(profile.slowest[0].index, 1);
        assert_eq!(profile.slowest[0].duration_us, 242_000);
        assert_eq!(
            profile.slowest[0].resources,
            [
                ("garage".to_owned(), 230_200),
                ("chat".to_owned(), 10_000),
                ("logs".to_owned(), 500)
            ]
        );
    }

    #[test]
    fn a_span_never_closed_or_never_opened_is_counted_apart() {
        let events = vec![
            begin(TICK_SCOPE, 0),
            end("tick (stray)", 10),
            end(TICK_SCOPE, 20),
            begin(TICK_SCOPE, 30),
            begin("tick (cut)", 40),
        ];
        let body = serde_json::to_vec(&json!({ "traceEvents": events })).unwrap();

        let profile = read(&body).unwrap();

        assert_eq!(profile.ticks_us, [10], "the stray end closed the tick early");
        assert_eq!(profile.unmatched, 1 + 2);
    }

    #[test]
    fn a_trace_without_a_tick_or_that_is_no_trace_is_refused() {
        let empty = serde_json::to_vec(&json!({ "traceEvents": [frame("BeginFrame", 0)] })).unwrap();

        assert_eq!(read(&empty), Err(TraceError::Empty));
        assert!(
            matches!(read(b"[]"), Err(TraceError::Invalid(_))),
            "what FXServer serves before a view"
        );
        assert!(matches!(read(b"Unauthorized"), Err(TraceError::Invalid(_))));
    }

    fn printed(generation: u32, kind: LineKind, text: &str) -> ConsoleLine {
        ConsoleLine {
            seq: 1,
            ts_ms: 0,
            generation,
            kind,
            actor: None,
            text: text.to_owned(),
            flags: crate::console::LineFlags::default(),
        }
    }

    #[test]
    fn the_end_of_a_recording_is_what_fxserver_says_on_its_cmd_channel_for_this_start() {
        let said = "[38;5;171m[                 cmd] [0m[0mStopped the recording";

        assert!(stopped(&printed(4, LineKind::Stdout, said), 4));
        assert!(
            !stopped(&printed(3, LineKind::Stdout, said), 4),
            "an earlier start"
        );
        assert!(!stopped(&printed(4, LineKind::Command, said), 4));
        assert!(!stopped(
            &printed(4, LineKind::Stdout, "[  script:chat] Stopped the recording"),
            4
        ));
        assert!(!stopped(
            &printed(4, LineKind::Stdout, "[ cmd] Stopping the recording"),
            4
        ));
    }

    #[test]
    fn a_resource_or_event_name_is_read_from_the_last_parenthesis() {
        assert_eq!(
            Span::of("event:chat:message (hello) (chat)"),
            Span::Resource {
                resource: "chat".to_owned(),
                event: Some("chat:message (hello)".to_owned())
            }
        );
        assert_eq!(Span::of("my own scope"), Span::Scope);
        assert_eq!(Span::of("tick ()"), Span::Scope);
        assert_eq!(Span::of("sideways (garage)"), Span::Scope);
    }
}
