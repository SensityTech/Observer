//! What each resource costs the server, for the Resources page: its Lua threads' own time over the
//! last five minutes, and its own time in the latest capture of FXServer's profiler made in the run
//! that is up. Both are server time a second; the page says which one it shows.

use std::cmp::Reverse;
use std::collections::HashMap;

use jiff::Timestamp;
use observer_domain::debug::{CostCapture, DebugCosts, DebugState, DebugWindow, ProfileDetail, ResourceCost};

use super::{Counts, DebugCounts};

const WINDOW: DebugWindow = DebugWindow::FiveMinutes;
const MICROS: u64 = 1_000_000;

/// `total_us` spread over `span_us`, in microseconds a second.
fn per_second(total_us: u64, span_us: u64) -> u64 {
    let rate = u128::from(total_us) * u128::from(MICROS) / u128::from(span_us.max(1));
    u64::try_from(rate).unwrap_or(u64::MAX)
}

/// One resource's threads over the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Measured {
    own_us: u64,
    paused: bool,
    reliable: bool,
}

impl Counts {
    /// The threads of each resource the hook times, over the window as of `now`. One timed in this
    /// start whose threads did not run in the window ran for nothing.
    fn measured(&self, now: Timestamp) -> HashMap<String, Measured> {
        let mut measured: HashMap<String, Measured> = self
            .timed
            .iter()
            .map(|resource| {
                let idle = Measured {
                    own_us: 0,
                    paused: false,
                    reliable: true,
                };
                (resource.clone(), idle)
            })
            .collect();
        for (resource, sum) in self.runs_by_resource(now, WINDOW) {
            let ran = Measured {
                own_us: sum.own_us(),
                paused: sum.paused(),
                reliable: sum.reliable(),
            };
            measured.insert(resource.to_string(), ran);
        }
        measured
    }
}

/// The figure the page shows and sorts by: the threads' when the hook times them, else the
/// capture's.
fn shown(cost: &ResourceCost) -> u64 {
    cost.threads_us.or(cost.capture_us).unwrap_or(0)
}

fn rows(
    measured: HashMap<String, Measured>,
    seconds: u32,
    capture: Option<&ProfileDetail>,
) -> Vec<ResourceCost> {
    let mut rows: HashMap<String, ResourceCost> = measured
        .into_iter()
        .map(|(resource, threads)| {
            let cost = ResourceCost {
                resource: resource.clone(),
                threads_us: Some(per_second(threads.own_us, u64::from(seconds) * MICROS)),
                paused: threads.paused,
                reliable: threads.reliable,
                capture_us: None,
            };
            (resource, cost)
        })
        .collect();
    if let Some(capture) = capture {
        for row in &capture.resources {
            rows.entry(row.resource.clone())
                .or_insert_with(|| ResourceCost {
                    resource: row.resource.clone(),
                    threads_us: None,
                    paused: false,
                    reliable: true,
                    capture_us: None,
                })
                .capture_us = Some(per_second(row.own_us, capture.summary.span_us));
        }
    }
    let mut rows: Vec<ResourceCost> = rows.into_values().collect();
    rows.sort_by(|a, b| (Reverse(shown(a)), &a.resource).cmp(&(Reverse(shown(b)), &b.resource)));
    rows
}

impl DebugCounts {
    /// What each resource of the run that is up costs the server, as far as it was measured.
    pub fn costs(&self) -> DebugCosts {
        let status = self.status();
        let now = self.inner.clock.now();
        let generation = self.inner.supervisor.status().borrow().generation;
        let capture = if status.running {
            self.captures().latest(generation)
        } else {
            None
        };
        let (measured, seconds) = {
            let counts = self.counts();
            let counting =
                status.running && status.state == DebugState::Counting && counts.generation == generation;
            let measured = if counting {
                counts.measured(now)
            } else {
                HashMap::new()
            };
            (measured, counts.covered(now, WINDOW))
        };
        DebugCosts {
            window: WINDOW,
            seconds,
            capture: capture.as_ref().map(|capture| CostCapture {
                id: capture.summary.id,
                at: capture.summary.at,
                ticks: capture.summary.ticks,
                span_us: capture.summary.span_us,
            }),
            resources: rows(measured, seconds, capture.as_deref()),
            status,
        }
    }
}

#[cfg(test)]
mod tests {
    use observer_domain::debug::{ProfileResourceRow, ProfileSummary};
    use observer_fxserver::hook::{EventCount, Report, Runs, Way};

    use super::*;

    fn at(time: &str) -> Timestamp {
        format!("2026-12-07T{time}Z").parse().unwrap()
    }

    fn ran(resource: &str, own_us: u64) -> Report {
        Report {
            resource: resource.to_owned(),
            runs: Some(Runs {
                count: 1,
                busy_us: own_us,
                own_us,
                longest_us: own_us,
                longest_own_us: own_us,
                floor_ms: 8,
                ..Runs::default()
            }),
            window_ms: 1000,
            ..Report::default()
        }
    }

    fn counted_only(resource: &str) -> Report {
        Report {
            resource: resource.to_owned(),
            events: vec![EventCount {
                way: Way::Received,
                name: "playerJoining".to_owned(),
                count: 1,
                bytes: 10,
                largest: 10,
                handler_us: 40,
            }],
            window_ms: 1000,
            ..Report::default()
        }
    }

    fn capture(span_us: u64, resources: &[(&str, u64)]) -> ProfileDetail {
        ProfileDetail {
            summary: ProfileSummary {
                id: 2,
                at: at("10:00:00"),
                by: "ada".to_owned(),
                asked: 200,
                ticks: 200,
                span_us,
                median_tick_us: 1000,
                longest_tick_us: 2000,
                slow_ticks: 0,
                busiest: None,
            },
            ticks_us: Vec::new(),
            resources: resources
                .iter()
                .map(|(resource, own_us)| ProfileResourceRow {
                    resource: (*resource).to_owned(),
                    own_us: *own_us,
                    ticks_us: *own_us,
                    events_us: 0,
                    longest_us: *own_us,
                })
                .collect(),
            events: Vec::new(),
            threads: Vec::new(),
            slowest: Vec::new(),
            unmatched: 0,
        }
    }

    #[test]
    fn a_resource_costs_its_threads_own_time_a_second_and_one_timed_that_did_not_run_costs_nothing() {
        let mut counts = Counts::default();
        counts.add(at("10:00:01"), 1, ran("garage", 240_000));
        counts.add(at("10:00:02"), 1, ran("chat", 600));
        counts.add(at("10:00:03"), 1, counted_only("chat"));
        counts.add(at("10:00:04"), 1, counted_only("js-hud"));
        // Five minutes later, the first runs are out of the window; chat is still timed.
        counts.add(at("10:05:30"), 1, ran("garage", 30_000));
        let now = at("10:05:40");

        let rows = rows(counts.measured(now), 300, None);

        let shown: Vec<(&str, Option<u64>)> = rows
            .iter()
            .map(|row| (row.resource.as_str(), row.threads_us))
            .collect();
        assert_eq!(
            shown,
            [("garage", Some(100)), ("chat", Some(0))],
            "js-hud never reported a run: nothing measures it"
        );
    }

    #[test]
    fn the_capture_fills_in_what_the_threads_do_not_time_and_the_threads_come_first() {
        let mut counts = Counts::default();
        counts.add(at("10:00:01"), 1, ran("garage", 3_000));
        let capture = capture(10_000_000, &[("js-hud", 50_000), ("garage", 40_000)]);

        let rows = rows(counts.measured(at("10:00:02")), 1, Some(&capture));

        let shown: Vec<(&str, Option<u64>, Option<u64>)> = rows
            .iter()
            .map(|row| (row.resource.as_str(), row.threads_us, row.capture_us))
            .collect();
        assert_eq!(
            shown,
            [
                ("js-hud", None, Some(5_000)),
                ("garage", Some(3_000), Some(4_000)),
            ],
            "sorted by the threads' figure when there is one, the capture's otherwise"
        );
    }

    #[test]
    fn a_paused_or_doubtful_timing_is_said_with_the_figure() {
        let mut counts = Counts::default();
        let mut paused = ran("traffic", 900);
        if let Some(runs) = paused.runs.as_mut() {
            runs.paused = true;
        }
        counts.add(at("10:00:01"), 1, paused);
        // Five seconds of runs in a report of one second.
        counts.add(at("10:00:01"), 1, ran("garage", 5_000_000));

        let rows = rows(counts.measured(at("10:00:02")), 1, None);

        let flags: Vec<(&str, bool, bool)> = rows
            .iter()
            .map(|row| (row.resource.as_str(), row.paused, row.reliable))
            .collect();
        assert_eq!(flags, [("garage", false, false), ("traffic", true, true)]);
    }

    #[test]
    fn a_rate_is_taken_over_the_span_whatever_its_size() {
        assert_eq!(per_second(240_000, 2_000_000), 120_000);
        assert_eq!(
            per_second(5, 0),
            5_000_000,
            "an empty span counts as one microsecond"
        );
        assert_eq!(per_second(u64::MAX, 1), u64::MAX);
    }
}
