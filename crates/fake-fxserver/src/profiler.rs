//! FXServer's profiler as `Profiler.cpp` answers it: `profiler record <ticks>` records that many
//! ticks and says `Stopped the recording`, `profiler record stop` ends it sooner, and
//! `profiler view` turns what was recorded into the Chrome trace `/profileData.json` serves. The
//! trace is made up: each started resource ticks for 200 µs, and with `fake_debug_demo`, `garage`
//! runs one thread for 240 ms every twenty ticks and `chat` handles `playerJoining` once.

use serde_json::{Value, json};

use crate::console::{self, CMD};

const TICK_US: u64 = 50_000;
const RESOURCE_US: u64 = 200;
const GARAGE_STALL_US: u64 = 240_000;
/// The browser thread of `Profiler.cpp`, where resources and scopes go.
const SCRIPTS: u64 = 2;

#[derive(Default)]
pub struct Profiler {
    /// Ticks left to record, while recording.
    left: Option<u32>,
    recorded: u32,
}

impl Profiler {
    /// `profiler <args>`, as the console's `profiler` command reads them.
    pub fn command(&mut self, args: &[String], resources: &[String], demo: bool) -> Option<String> {
        match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            ["record", "stop"] => {
                if self.left.take().is_some() {
                    console::line(CMD, "Stopped the recording");
                }
            }
            ["record", ticks] if self.left.is_none() => match ticks.parse::<i64>() {
                Ok(ticks) if ticks > 0 => {
                    self.left = Some(u32::try_from(ticks).unwrap_or(u32::MAX));
                    self.recorded = 0;
                    console::line(CMD, "Started recording");
                }
                _ => console::line(
                    CMD,
                    "Invalid argument to `profiler record` expected 'start', 'stop' or an integer",
                ),
            },
            ["record", _] => console::line(CMD, "A recording is already taking place"),
            ["view"] => {
                if self.left.is_some() {
                    console::line(CMD, "Cannot view: profiler is active.");
                } else {
                    console::line(CMD, "Building profile results");
                    return Some(self.trace(resources, demo).to_string());
                }
            }
            ["status"] => console::line(
                CMD,
                if self.left.is_some() {
                    "Recording: Yes"
                } else {
                    "Recording: No"
                },
            ),
            _ => console::line(
                CMD,
                "`profiler` not found. See `profiler help` for available commands",
            ),
        }
        None
    }

    /// One tick of the resource manager.
    pub fn tick(&mut self) {
        let Some(left) = self.left.as_mut() else {
            return;
        };
        self.recorded += 1;
        *left -= 1;
        if *left == 0 {
            self.left = None;
            console::line(CMD, "Stopped the recording");
        }
    }

    fn trace(&self, resources: &[String], demo: bool) -> Value {
        let span = |phase: &str, name: &str, ts: u64| json!({ "cat": "blink.user_timing", "name": name, "ph": phase, "ts": ts, "pid": 1, "tid": SCRIPTS });
        let mut events = vec![
            json!({ "cat": "__metadata", "name": "process_name", "ph": "M", "ts": 0, "pid": 1, "tid": 1, "args": { "name": "Browser" } }),
        ];
        let mut at = 0;
        for tick in 0..self.recorded {
            let start = at;
            events.push(json!({ "cat": "disabled-by-default-devtools.timeline.frame", "name": "BeginFrame", "s": "t", "ph": "I", "ts": start, "pid": 1, "tid": 1 }));
            events.push(span("B", "Resource Manager Tick", at));
            for resource in resources {
                let name = format!("tick ({resource})");
                events.push(span("B", &name, at));
                at += RESOURCE_US;
                if demo && resource == "garage" && tick % 20 == 10 {
                    let thread = "thread garage/server/main.lua[60..140]";
                    events.push(span("B", thread, at));
                    at += GARAGE_STALL_US;
                    events.push(span("E", thread, at));
                }
                events.push(span("E", &name, at));
            }
            if demo && tick == 3 && resources.iter().any(|resource| resource == "chat") {
                let name = "event:playerJoining (chat)";
                events.push(span("B", name, at));
                at += 900;
                events.push(span("E", name, at));
            }
            events.push(span("E", "Resource Manager Tick", at));
            events.push(json!({ "cat": "disabled-by-default-devtools.timeline.frame", "name": "DrawFrame", "s": "t", "ph": "I", "ts": at, "pid": 1, "tid": 1 }));
            at = at.max(start + TICK_US);
        }
        json!({ "traceEvents": events })
    }
}
