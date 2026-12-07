//! The threads' side of Debug: how long each resource's Lua threads ran between two waits, and
//! FXServer's hitches set beside the runs measured around them. The runs are placed in time from
//! a report each second, so a hitch is only ever said to have happened while a run went on.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use observer_domain::debug::{
    DebugWindow, HitchLink, HitchRow, HitchRun, HitchTotal, HitchVerdict, ThreadPoint, ThreadResourceRow,
    ThreadSiteRow, ThreadTotals,
};
use observer_fxserver::hook::Report;

use super::{Counts, Name, PAGE_ROWS, SLICE_SECONDS, Slice, row, small};

/// FXServer's main thread, whose tick runs the resources (`GameServer.cpp`): the one thread a
/// Lua run can hold up.
const LUA_THREAD: &str = "svMain";
/// The hitches remembered, over every thread.
const HITCHES: usize = 300;
const HITCH_ROWS: usize = 50;
const HITCH_RUNS: usize = 5;
/// How far a run and a hitch may stand apart and still be taken as one moment: the runs are
/// placed from the report that carried them, read up to a second late.
const TOLERANCE: SignedDuration = SignedDuration::from_secs(1);
/// A run of at least this many tenths of a hitch accounts for it.
const EXPLAINED_TENTHS: u64 = 8;
/// A resource that ran at least this many tenths of a hitch stalled with it.
const STALLED_TENTHS: u64 = 4;
/// That many resources stalled at once: the process froze, not a script.
const HOST_STALL: usize = 3;
/// What a window's clock may be off by before its times are not believed.
const SLACK_US: u64 = 100_000;

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct RunSum {
    runs: u64,
    busy_us: u64,
    own_us: u64,
    longest_us: u64,
    longest_own_us: u64,
    longest_at: Option<Timestamp>,
    over_floor: u64,
    awaits: u64,
    awaits_us: u64,
    floor_ms: u64,
    paused: bool,
    unreliable: bool,
}

#[derive(Debug, Clone, Default)]
pub(super) struct SiteSum {
    lines: Name,
    count: u64,
    busy_us: u64,
    own_us: u64,
    longest_us: u64,
    longest_own_us: u64,
    longest_at: Option<Timestamp>,
}

/// When a run that ended `end_ms` into a window of `window_ms` ended, the report read at `now`.
fn ended(now: Timestamp, window_ms: u64, end_ms: u64) -> Option<Timestamp> {
    let before = i64::try_from(window_ms.saturating_sub(end_ms)).ok()?;
    now.checked_sub(SignedDuration::from_millis(before)).ok()
}

impl Slice {
    /// Adds how long one resource's threads ran, read at `now`.
    pub(super) fn threads(&mut self, resource: &Name, report: &Report, now: Timestamp) {
        let Some(runs) = report.runs else {
            return;
        };
        let window_us = report.window_ms.saturating_mul(1000) + SLACK_US;
        // A resource runs one thread at a time: its runs cannot outlast the window they closed in.
        let unreliable = report.window_ms == 0 || runs.own_us > window_us || runs.longest_us > window_us;
        if let Some(sum) = row(&mut self.runs, Arc::clone(resource), &mut self.cut) {
            sum.runs += runs.count;
            sum.busy_us += runs.busy_us;
            sum.own_us += runs.own_us;
            if runs.longest_us > sum.longest_us {
                sum.longest_us = runs.longest_us;
                sum.longest_own_us = runs.longest_own_us;
                sum.longest_at = ended(now, report.window_ms, runs.longest_end_ms);
            }
            sum.over_floor += runs.over_floor;
            sum.awaits += runs.awaits;
            sum.awaits_us += runs.awaits_busy_us;
            sum.floor_ms = sum.floor_ms.max(runs.floor_ms);
            sum.paused |= runs.paused;
            sum.unreliable |= unreliable;
        }
        for site in &report.sites {
            let key = (Arc::clone(resource), site.site.as_str().into());
            if let Some(sum) = row(&mut self.sites, key, &mut self.cut) {
                if sum.lines.is_empty() {
                    sum.lines = site.lines.as_str().into();
                }
                sum.count += site.count;
                sum.busy_us += site.busy_us;
                sum.own_us += site.own_us;
                if site.longest_us > sum.longest_us {
                    sum.longest_us = site.longest_us;
                    sum.longest_own_us = site.longest_own_us;
                    sum.longest_at = ended(now, report.window_ms, site.longest_end_ms);
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
struct Hitch {
    at: Timestamp,
    thread: Name,
    ms: u64,
}

/// The hitches FXServer reported since the start, the latest [`HITCHES`].
#[derive(Debug, Default)]
pub(super) struct Hitches {
    list: VecDeque<Hitch>,
    /// By thread, the latest one forgotten for room.
    forgotten: HashMap<Name, Timestamp>,
}

impl Hitches {
    pub(super) fn add(&mut self, at: Timestamp, thread: &str, ms: u64) {
        if self.list.len() >= HITCHES
            && let Some(old) = self.list.pop_front()
        {
            self.forgotten.insert(old.thread, old.at);
        }
        self.list.push_back(Hitch {
            at,
            thread: thread.into(),
            ms,
        });
    }
}

/// A run measured in the window, to set beside a hitch.
#[derive(Debug, Clone)]
struct Candidate {
    resource: Name,
    site: Name,
    lines: Name,
    busy_us: u64,
    own_us: u64,
    ended: Timestamp,
    reliable: bool,
}

fn overlaps(hitch: &Hitch, run: &Candidate) -> bool {
    let busy = SignedDuration::from_micros(i64::try_from(run.busy_us).unwrap_or(i64::MAX));
    let stall = SignedDuration::from_millis(i64::try_from(hitch.ms).unwrap_or(i64::MAX));
    let (Ok(run_start), Ok(hitch_start)) = (run.ended.checked_sub(busy), hitch.at.checked_sub(stall)) else {
        return false;
    };
    run_start
        .checked_sub(TOLERANCE)
        .is_ok_and(|start| start <= hitch.at)
        && run
            .ended
            .checked_add(TOLERANCE)
            .is_ok_and(|end| end >= hitch_start)
}

fn share(own_us: u64, hitch_ms: u64, tenths: u64) -> bool {
    own_us.saturating_mul(10) >= hitch_ms.saturating_mul(1000 * tenths)
}

/// What the runs around `hitch` can say of it, with the longest of them.
fn judge(hitch: &Hitch, candidates: &[Candidate]) -> (HitchVerdict, Vec<HitchRun>, u32) {
    if &*hitch.thread != LUA_THREAD {
        return (HitchVerdict::NotLua, Vec::new(), 0);
    }
    let mut around: Vec<&Candidate> = candidates
        .iter()
        .filter(|run| run.reliable && overlaps(hitch, run))
        .collect();
    around.sort_by(|a, b| {
        (Reverse(a.own_us), &a.resource, &a.site).cmp(&(Reverse(b.own_us), &b.resource, &b.site))
    });
    let Some(best) = around.first() else {
        return (HitchVerdict::Unexplained, Vec::new(), 0);
    };
    let stalled: HashSet<&Name> = around
        .iter()
        .filter(|run| share(run.own_us, hitch.ms, STALLED_TENTHS))
        .map(|run| &run.resource)
        .collect();
    let verdict = if stalled.len() >= HOST_STALL {
        HitchVerdict::HostStall
    } else if share(best.own_us, hitch.ms, EXPLAINED_TENTHS) {
        HitchVerdict::Explained
    } else {
        HitchVerdict::Concurrent
    };
    let runs = around
        .iter()
        .take(HITCH_RUNS)
        .map(|run| HitchRun {
            resource: run.resource.to_string(),
            site: run.site.to_string(),
            lines: run.lines.to_string(),
            busy_us: run.busy_us,
            own_us: run.own_us,
        })
        .collect();
    (verdict, runs, small(stalled.len()))
}

/// The main thread's longest hitch while `run` went on, if any.
fn link(run: &Candidate, hitches: &[&Hitch]) -> Option<HitchLink> {
    if !run.reliable {
        return None;
    }
    let hitch = hitches
        .iter()
        .filter(|hitch| &*hitch.thread == LUA_THREAD && overlaps(hitch, run))
        .max_by_key(|hitch| (hitch.ms, hitch.at))?;
    Some(HitchLink {
        at: hitch.at,
        ms: hitch.ms,
        verdict: if share(run.own_us, hitch.ms, EXPLAINED_TENTHS) {
            HitchVerdict::Explained
        } else {
            HitchVerdict::Concurrent
        },
    })
}

/// The main thread's hitches first, newest first, then the other threads' to fill the rows: a
/// flood of network hitches never hides the one a script can be set beside.
fn chosen<'a>(hitches: &[&'a Hitch]) -> Vec<&'a Hitch> {
    let mut newest: Vec<&Hitch> = hitches.to_vec();
    newest.sort_by_key(|hitch| Reverse(hitch.at));
    let mut rows: Vec<&Hitch> = newest
        .iter()
        .copied()
        .filter(|hitch| &*hitch.thread == LUA_THREAD)
        .take(HITCH_ROWS)
        .collect();
    let room = HITCH_ROWS - rows.len();
    rows.extend(
        newest
            .iter()
            .copied()
            .filter(|hitch| &*hitch.thread != LUA_THREAD)
            .take(room),
    );
    rows.sort_by_key(|hitch| Reverse(hitch.at));
    rows
}

fn totals_of(hitches: &[&Hitch], forgotten: &HashMap<Name, Timestamp>, from: Timestamp) -> Vec<HitchTotal> {
    let mut totals: HashMap<&Name, HitchTotal> = HashMap::new();
    for hitch in hitches {
        let total = totals.entry(&hitch.thread).or_insert_with(|| HitchTotal {
            thread: hitch.thread.to_string(),
            count: 0,
            longest_ms: 0,
            truncated: false,
        });
        total.count += 1;
        total.longest_ms = total.longest_ms.max(hitch.ms);
    }
    for (thread, at) in forgotten {
        if *at >= from {
            totals
                .entry(thread)
                .or_insert_with(|| HitchTotal {
                    thread: thread.to_string(),
                    count: 0,
                    longest_ms: 0,
                    truncated: false,
                })
                .truncated = true;
        }
    }
    let mut totals: Vec<HitchTotal> = totals.into_values().collect();
    totals.sort_by(|a, b| (a.thread != LUA_THREAD, &a.thread).cmp(&(b.thread != LUA_THREAD, &b.thread)));
    totals
}

impl RunSum {
    pub(super) const fn own_us(&self) -> u64 {
        self.own_us
    }

    pub(super) const fn paused(&self) -> bool {
        self.paused
    }

    pub(super) const fn reliable(&self) -> bool {
        !self.unreliable
    }

    fn merge(&mut self, other: &Self) {
        self.runs += other.runs;
        self.busy_us += other.busy_us;
        self.own_us += other.own_us;
        if other.longest_us > self.longest_us {
            self.longest_us = other.longest_us;
            self.longest_own_us = other.longest_own_us;
            self.longest_at = other.longest_at;
        }
        self.over_floor += other.over_floor;
        self.awaits += other.awaits;
        self.awaits_us += other.awaits_us;
        self.paused |= other.paused;
        self.unreliable |= other.unreliable;
    }
}

impl SiteSum {
    fn merge(&mut self, other: &Self) {
        if self.lines.is_empty() {
            self.lines = Arc::clone(&other.lines);
        }
        self.count += other.count;
        self.busy_us += other.busy_us;
        self.own_us += other.own_us;
        if other.longest_us > self.longest_us {
            self.longest_us = other.longest_us;
            self.longest_own_us = other.longest_own_us;
            self.longest_at = other.longest_at;
        }
    }
}

/// By longest run, each with the main thread's hitch it went on during.
fn site_rows(
    sites: HashMap<(Name, Name), SiteSum>,
    resources: &HashMap<Name, RunSum>,
    hitches: &[&Hitch],
) -> Vec<ThreadSiteRow> {
    let mut rows: Vec<ThreadSiteRow> = sites
        .into_iter()
        .map(|((resource, site), sum)| {
            let reliable = resources.get(&resource).is_none_or(|runs| !runs.unreliable);
            let hitch = sum.longest_at.and_then(|ended| {
                let run = Candidate {
                    resource: Arc::clone(&resource),
                    site: Arc::clone(&site),
                    lines: Arc::clone(&sum.lines),
                    busy_us: sum.longest_us,
                    own_us: sum.longest_own_us,
                    ended,
                    reliable,
                };
                link(&run, hitches)
            });
            ThreadSiteRow {
                resource: resource.to_string(),
                site: site.to_string(),
                lines: sum.lines.to_string(),
                count: sum.count,
                busy_us: sum.busy_us,
                own_us: sum.own_us,
                longest_us: sum.longest_us,
                longest_own_us: sum.longest_own_us,
                longest_at: sum.longest_at,
                hitch,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        (Reverse(a.longest_us), &a.resource, &a.site).cmp(&(Reverse(b.longest_us), &b.resource, &b.site))
    });
    rows.truncate(PAGE_ROWS);
    rows
}

/// By own time.
fn resource_rows(resources: HashMap<Name, RunSum>) -> Vec<ThreadResourceRow> {
    let mut rows: Vec<ThreadResourceRow> = resources
        .into_iter()
        .map(|(resource, sum)| ThreadResourceRow {
            resource: resource.to_string(),
            runs: sum.runs,
            busy_us: sum.busy_us,
            own_us: sum.own_us,
            longest_us: sum.longest_us,
            longest_own_us: sum.longest_own_us,
            longest_at: sum.longest_at,
            over_floor: sum.over_floor,
            awaits: sum.awaits,
            awaits_us: sum.awaits_us,
            paused: sum.paused,
            reliable: !sum.unreliable,
        })
        .collect();
    rows.sort_by(|a, b| {
        (Reverse(a.own_us), Reverse(a.longest_us), &a.resource).cmp(&(
            Reverse(b.own_us),
            Reverse(b.longest_us),
            &b.resource,
        ))
    });
    rows.truncate(PAGE_ROWS);
    rows
}

pub(super) struct Threads {
    pub floor_ms: u64,
    pub totals: ThreadTotals,
    pub series: Vec<ThreadPoint>,
    pub resources: Vec<ThreadResourceRow>,
    pub sites: Vec<ThreadSiteRow>,
    pub hitches: Vec<HitchRow>,
    pub hitch_totals: Vec<HitchTotal>,
}

impl Counts {
    /// Each resource's runs over `window`, as of `now`.
    pub(super) fn runs_by_resource(&self, now: Timestamp, window: DebugWindow) -> HashMap<Name, RunSum> {
        let mut resources: HashMap<Name, RunSum> = HashMap::new();
        for slice in self.window(now, window) {
            for (resource, sum) in &slice.runs {
                resources.entry(Arc::clone(resource)).or_default().merge(sum);
            }
        }
        resources
    }

    pub(super) fn threads(&self, now: Timestamp, window: DebugWindow) -> Threads {
        let from = now
            .checked_sub(SignedDuration::from_secs(i64::from(window.seconds())))
            .unwrap_or(now);
        let hitches: Vec<&Hitch> = self
            .hitches
            .list
            .iter()
            .filter(|hitch| hitch.at > from && hitch.at <= now)
            .collect();

        let mut floor_ms = 0;
        let resources = self.runs_by_resource(now, window);
        let mut sites: HashMap<(Name, Name), SiteSum> = HashMap::new();
        let mut candidates = Vec::new();
        let mut series = Vec::new();
        for slice in self.window(now, window) {
            let opens = slice.index * i64::from(SLICE_SECONDS);
            if self.whole(slice, now) {
                let lua_hitches = hitches
                    .iter()
                    .filter(|hitch| {
                        &*hitch.thread == LUA_THREAD
                            && (opens..opens + i64::from(SLICE_SECONDS)).contains(&hitch.at.as_second())
                    })
                    .count();
                series.push(ThreadPoint {
                    at: Timestamp::from_second(opens).unwrap_or(now),
                    seconds: SLICE_SECONDS,
                    busy_us: slice.runs.values().map(|sum| sum.busy_us).sum(),
                    own_us: slice.runs.values().map(|sum| sum.own_us).sum(),
                    longest_us: slice.runs.values().map(|sum| sum.longest_us).max().unwrap_or(0),
                    hitches: small(lua_hitches),
                });
            }
            for sum in slice.runs.values() {
                floor_ms = floor_ms.max(sum.floor_ms);
            }
            for ((resource, site), sum) in &slice.sites {
                if let Some(ended) = sum.longest_at {
                    candidates.push(Candidate {
                        resource: Arc::clone(resource),
                        site: Arc::clone(site),
                        lines: Arc::clone(&sum.lines),
                        busy_us: sum.longest_us,
                        own_us: sum.longest_own_us,
                        ended,
                        reliable: slice.runs.get(resource).is_none_or(|runs| !runs.unreliable),
                    });
                }
                sites
                    .entry((Arc::clone(resource), Arc::clone(site)))
                    .or_default()
                    .merge(sum);
            }
        }

        let totals = ThreadTotals {
            runs: resources.values().map(|sum| sum.runs).sum(),
            busy_us: resources.values().map(|sum| sum.busy_us).sum(),
            own_us: resources.values().map(|sum| sum.own_us).sum(),
            longest_us: resources.values().map(|sum| sum.longest_us).max().unwrap_or(0),
            awaits_us: resources.values().map(|sum| sum.awaits_us).sum(),
            resources: small(resources.len()),
            paused: small(resources.values().filter(|sum| sum.paused).count()),
        };

        let sites = site_rows(sites, &resources, &hitches);
        let resources = resource_rows(resources);

        let hitch_rows = chosen(&hitches)
            .into_iter()
            .map(|hitch| {
                let (verdict, runs, stalled) = judge(hitch, &candidates);
                HitchRow {
                    at: hitch.at,
                    thread: hitch.thread.to_string(),
                    ms: hitch.ms,
                    verdict,
                    runs,
                    stalled,
                }
            })
            .collect();

        Threads {
            floor_ms,
            totals,
            series,
            resources,
            sites,
            hitches: hitch_rows,
            hitch_totals: totals_of(&hitches, &self.hitches.forgotten, from),
        }
    }
}

#[cfg(test)]
mod tests {
    use observer_fxserver::hook::{Runs, Site};

    use super::*;

    fn at(time: &str) -> Timestamp {
        format!("2026-11-10T{time}Z").parse().unwrap()
    }

    fn runs(count: u64, own_us: u64, longest_us: u64, longest_end_ms: u64) -> Runs {
        Runs {
            count,
            busy_us: own_us,
            own_us,
            longest_us,
            longest_own_us: longest_us,
            longest_end_ms,
            over_floor: 1,
            floor_ms: 8,
            ..Runs::default()
        }
    }

    fn site(site: &str, longest_us: u64, longest_end_ms: u64) -> Site {
        Site {
            site: site.to_owned(),
            lines: "10-40".to_owned(),
            count: 1,
            busy_us: longest_us,
            own_us: longest_us,
            longest_us,
            longest_own_us: longest_us,
            longest_end_ms,
        }
    }

    fn report(resource: &str, runs: Runs, sites: Vec<Site>) -> Report {
        Report {
            resource: resource.to_owned(),
            runs: Some(runs),
            sites,
            window_ms: 1000,
            ..Report::default()
        }
    }

    #[test]
    fn runs_are_totalled_by_resource_with_where_the_longest_waited_and_when_it_ended() {
        let mut counts = Counts::default();
        counts.add(
            at("10:00:01"),
            1,
            report("chat", runs(40, 2000, 300, 900), Vec::new()),
        );
        counts.add(
            at("10:00:02"),
            1,
            report(
                "garage",
                runs(12, 260_000, 240_000, 600),
                vec![site("garage/sv.lua:88", 240_000, 600)],
            ),
        );
        counts.add(
            at("10:00:03"),
            1,
            Report {
                runs: Some(Runs {
                    awaits: 3,
                    awaits_busy_us: 900,
                    ..runs(5, 10_000, 9000, 100)
                }),
                ..report(
                    "garage",
                    Runs::default(),
                    vec![site("garage/sv.lua:88", 9000, 100)],
                )
            },
        );

        let threads = counts.threads(at("10:00:30"), DebugWindow::Minute);

        assert_eq!(threads.floor_ms, 8);
        assert_eq!((threads.totals.runs, threads.totals.resources), (57, 2));
        assert_eq!(threads.totals.own_us, 272_000);
        assert_eq!(threads.totals.longest_us, 240_000);
        assert_eq!(threads.totals.awaits_us, 900);
        let garage = &threads.resources[0];
        assert_eq!(
            (garage.resource.as_str(), garage.runs, garage.own_us),
            ("garage", 17, 270_000)
        );
        assert_eq!(
            garage.longest_at,
            Some(at("10:00:01.6")),
            "0.4 s before the report was read"
        );
        assert_eq!((garage.awaits, garage.reliable), (3, true));
        assert_eq!(threads.sites.len(), 1);
        let place = &threads.sites[0];
        assert_eq!(
            (place.site.as_str(), place.lines.as_str()),
            ("garage/sv.lua:88", "10-40")
        );
        assert_eq!((place.count, place.longest_us), (2, 240_000));
        assert_eq!(place.hitch, None, "no hitch was reported");
    }

    #[test]
    fn a_main_thread_hitch_is_set_beside_the_runs_that_went_on_then() {
        let mut counts = Counts::default();
        counts.add(
            at("10:00:02"),
            1,
            report(
                "garage",
                runs(3, 240_000, 240_000, 900),
                vec![site("garage/sv.lua:88", 240_000, 900)],
            ),
        );
        counts.add(
            at("10:00:02"),
            1,
            report(
                "chat",
                runs(3, 20_000, 20_000, 900),
                vec![site("chat/sv.lua:5", 20_000, 900)],
            ),
        );
        counts.add(
            at("10:00:21"),
            1,
            report("chat", runs(1, 100, 100, 10), Vec::new()),
        );
        counts.hitch(at("10:00:02"), 1, "svMain", 260);
        counts.hitch(at("10:00:20"), 1, "svMain", 180);
        counts.hitch(at("10:00:21"), 1, "svNetwork", 400);

        let threads = counts.threads(at("10:00:30"), DebugWindow::Minute);

        let verdicts: Vec<(&str, u64, HitchVerdict)> = threads
            .hitches
            .iter()
            .map(|hitch| (hitch.thread.as_str(), hitch.ms, hitch.verdict))
            .collect();
        assert_eq!(
            verdicts,
            [
                ("svNetwork", 400, HitchVerdict::NotLua),
                ("svMain", 180, HitchVerdict::Unexplained),
                ("svMain", 260, HitchVerdict::Explained),
            ]
        );
        let explained = &threads.hitches[2];
        assert_eq!(explained.runs[0].resource, "garage");
        assert_eq!(explained.runs[0].site, "garage/sv.lua:88");
        assert_eq!((explained.runs.len(), explained.stalled), (2, 1));
        let link = threads.sites[0].hitch.unwrap();
        assert_eq!((link.ms, link.verdict), (260, HitchVerdict::Explained));
        assert_eq!(threads.sites[1].hitch.unwrap().verdict, HitchVerdict::Concurrent);
        let points: Vec<u32> = threads.series.iter().map(|point| point.hitches).collect();
        assert_eq!(points, [1], "the slice the counting began in is not whole");
        assert_eq!(threads.hitch_totals[0].thread, "svMain");
        assert_eq!(
            (threads.hitch_totals[0].count, threads.hitch_totals[0].longest_ms),
            (2, 260)
        );
    }

    #[test]
    fn several_resources_stalled_at_once_point_at_the_process_and_no_run_alone_is_concurrent() {
        let mut counts = Counts::default();
        for resource in ["a", "b", "c"] {
            let place = format!("{resource}/sv.lua:1");
            counts.add(
                at("10:00:02"),
                1,
                report(
                    resource,
                    runs(1, 150_000, 150_000, 900),
                    vec![site(&place, 150_000, 900)],
                ),
            );
        }
        counts.add(
            at("10:00:12"),
            1,
            report(
                "d",
                runs(1, 50_000, 50_000, 900),
                vec![site("d/sv.lua:1", 50_000, 900)],
            ),
        );
        counts.hitch(at("10:00:02"), 1, "svMain", 300);
        counts.hitch(at("10:00:12"), 1, "svMain", 300);

        let threads = counts.threads(at("10:00:30"), DebugWindow::Minute);

        assert_eq!(threads.hitches[0].verdict, HitchVerdict::Concurrent);
        assert_eq!(threads.hitches[1].verdict, HitchVerdict::HostStall);
        assert_eq!(threads.hitches[1].stalled, 3);
    }

    #[test]
    fn a_report_whose_times_outrun_its_window_backs_no_verdict() {
        let mut counts = Counts::default();
        counts.add(
            at("10:00:02"),
            1,
            report(
                "odd",
                runs(1, 5_000_000, 5_000_000, 900),
                vec![site("odd/sv.lua:1", 5_000_000, 900)],
            ),
        );
        counts.hitch(at("10:00:02"), 1, "svMain", 300);

        let threads = counts.threads(at("10:00:30"), DebugWindow::Minute);

        assert!(!threads.resources[0].reliable);
        assert_eq!(threads.hitches[0].verdict, HitchVerdict::Unexplained);
        assert_eq!(threads.sites[0].hitch, None);
    }

    #[test]
    fn the_main_threads_hitches_are_listed_before_a_flood_of_the_others_and_a_forgotten_one_is_said() {
        let mut counts = Counts::default();
        counts.hitch(at("10:00:00"), 1, "svMain", 200);
        for second in 1..=HITCHES {
            let time = at("10:00:00") + SignedDuration::from_secs(i64::try_from(second).unwrap());
            counts.hitch(time, 1, "svNetwork", 160);
        }

        let threads = counts.threads(at("10:06:00"), DebugWindow::QuarterHour);

        assert_eq!(threads.hitches.len(), HITCH_ROWS);
        assert!(
            threads.hitches.iter().all(|hitch| hitch.thread == "svNetwork"),
            "the main thread's was forgotten"
        );
        let main = threads
            .hitch_totals
            .iter()
            .find(|total| total.thread == "svMain")
            .unwrap();
        assert_eq!((main.count, main.truncated), (0, true));
        let network = threads
            .hitch_totals
            .iter()
            .find(|total| total.thread == "svNetwork")
            .unwrap();
        assert_eq!(
            (network.count, network.truncated),
            (u32::try_from(HITCHES).unwrap(), false)
        );

        counts.hitch(at("10:06:01"), 1, "svMain", 170);
        let threads = counts.threads(at("10:06:02"), DebugWindow::QuarterHour);
        assert_eq!(
            threads.hitches.last().map(|hitch| hitch.thread.as_str()),
            Some("svNetwork")
        );
        assert_eq!(threads.hitches[0].thread, "svMain", "the newest first");
        counts.hitch(at("10:06:03"), 2, "svSync", 120);
        let threads = counts.threads(at("10:06:04"), DebugWindow::QuarterHour);
        assert_eq!(threads.hitches.len(), 1, "a new start forgets the one before");
    }
}
