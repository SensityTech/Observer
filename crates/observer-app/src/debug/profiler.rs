//! Captures of FXServer's own profiler, asked from the panel: Observer has FXServer record a
//! number of ticks, waits for it to say the recording stopped, has it view the recording, and
//! reads the trace it then serves. The last captures are kept in memory, worked out; the trace
//! itself is not kept.

use std::collections::VecDeque;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, MutexGuard, PoisonError};
use std::time::Duration;

use jiff::Timestamp;
use observer_domain::audit::AuditAction;
use observer_domain::debug::{
    DebugProfiler, ProfileDetail, ProfileEventRow, ProfileResourceRow, ProfileSlowTick, ProfileSummary,
    ProfileThreadRow, ProfileTickResource, ProfilerFailed, ProfilerFailure, ProfilerRun, ProfilerStep,
    ProfilerTicks,
};
use observer_domain::error::ErrorCode;
use observer_domain::features::Feature;
use observer_fxserver::health::ProbeError;
use observer_fxserver::profile::{self, MAX_TICKS, MIN_TICKS, Profile, ProfileAccess, TraceError};
use observer_fxserver::stdin::{ProfilerLine, StdinError};
use observer_fxserver::supervisor::ControlError;
use serde_json::json;
use tokio::sync::broadcast::error::RecvError;
use tracing::warn;

use super::DebugCounts;
use crate::audit::Record;
use crate::servers::Servers;
use crate::supervision::control_error;
use crate::{Caller, Error};

const DEFAULT_TICKS: u32 = 200;
const KEPT: usize = 5;
/// FXServer ticks every 50 ms; a server that hitches takes longer, which is why it is profiled.
const TICK: Duration = Duration::from_millis(50);
/// What the recording may take past four times its ticks' worth before it is stopped.
const STOP_GRACE: Duration = Duration::from_secs(20);
/// After a stop Observer asked, FXServer still finishes the tick under way.
const AFTER_STOP: Duration = Duration::from_secs(2);
/// `profiler view` works the trace out on a thread of its own; a large one takes a while.
const VIEW_WAIT: Duration = Duration::from_secs(60);
const VIEW_POLL: Duration = Duration::from_millis(500);
const TRACE_TIMEOUT: Duration = Duration::from_secs(30);
/// FXServer's own threshold for a hitch of its main thread (`GameServer.cpp`).
const HITCH_US: u64 = 150_000;
const SLOW_TICK_RESOURCES: usize = 3;

/// The captures, the one under way, and why the last one failed.
#[derive(Default)]
pub(super) struct Captures {
    running: Option<ProfilerRun>,
    failed: Option<ProfilerFailed>,
    kept: VecDeque<Kept>,
    last_id: u32,
}

/// A capture, with the start of FXServer it was made in.
struct Kept {
    generation: u32,
    detail: Arc<ProfileDetail>,
}

impl Captures {
    fn keep(&mut self, generation: u32, detail: ProfileDetail) {
        self.kept.push_front(Kept {
            generation,
            detail: Arc::new(detail),
        });
        self.kept.truncate(KEPT);
    }

    /// The latest capture made in the start `generation`.
    pub(super) fn latest(&self, generation: u32) -> Option<Arc<ProfileDetail>> {
        self.kept
            .iter()
            .find(|kept| kept.generation == generation)
            .map(|kept| Arc::clone(&kept.detail))
    }
}

fn fingerprint(trace: Option<&[u8]>) -> Option<u64> {
    trace.map(|trace| {
        let mut hasher = DefaultHasher::new();
        trace.hash(&mut hasher);
        hasher.finish()
    })
}

fn median(ticks: &[u64]) -> u64 {
    let mut sorted = ticks.to_vec();
    sorted.sort_unstable();
    sorted.get(sorted.len() / 2).copied().unwrap_or(0)
}

/// What the panel reads of a capture, from what [`profile::read`] worked out.
fn detail(id: u32, at: Timestamp, by: String, asked: u32, profile: Profile) -> ProfileDetail {
    let ticks = u32::try_from(profile.ticks_us.len()).unwrap_or(u32::MAX);
    let summary = ProfileSummary {
        id,
        at,
        by,
        asked,
        ticks,
        span_us: profile.span_us,
        median_tick_us: median(&profile.ticks_us),
        longest_tick_us: profile.ticks_us.iter().copied().max().unwrap_or(0),
        slow_ticks: u32::try_from(profile.ticks_us.iter().filter(|us| **us > HITCH_US).count())
            .unwrap_or(u32::MAX),
        busiest: profile.resources.first().map(|row| row.resource.clone()),
    };
    ProfileDetail {
        summary,
        ticks_us: profile.ticks_us,
        resources: profile
            .resources
            .into_iter()
            .map(|row| ProfileResourceRow {
                resource: row.resource,
                own_us: row.own_us,
                ticks_us: row.ticks_us,
                events_us: row.events_us,
                longest_us: row.longest_us,
            })
            .collect(),
        events: profile
            .events
            .into_iter()
            .map(|row| ProfileEventRow {
                resource: row.resource,
                event: row.event,
                count: row.time.count,
                total_us: row.time.total_us,
                longest_us: row.time.longest_us,
            })
            .collect(),
        threads: profile
            .threads
            .into_iter()
            .map(|row| ProfileThreadRow {
                resource: row.resource,
                thread: row.thread,
                runs: row.time.count,
                total_us: row.time.total_us,
                longest_us: row.time.longest_us,
            })
            .collect(),
        slowest: profile
            .slowest
            .into_iter()
            .map(|tick| ProfileSlowTick {
                index: tick.index,
                start_us: tick.start_us,
                duration_us: tick.duration_us,
                resources: tick
                    .resources
                    .into_iter()
                    .take(SLOW_TICK_RESOURCES)
                    .map(|(resource, own_us)| ProfileTickResource { resource, own_us })
                    .collect(),
            })
            .collect(),
        unmatched: profile.unmatched,
    }
}

const fn failure_of(error: &ProbeError) -> ProfilerFailure {
    match error {
        ProbeError::Invalid(_) => ProfilerFailure::TooLarge,
        _ => ProfilerFailure::Unreachable,
    }
}

impl DebugCounts {
    pub(super) fn captures(&self) -> MutexGuard<'_, Captures> {
        self.inner.profiler.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The capture under way, why the last one failed, and the last captures.
    pub fn profiler(&self) -> DebugProfiler {
        let running = {
            let status = self.inner.supervisor.status();
            let status = status.borrow();
            status.pid.is_some()
        };
        let captures = self.captures();
        DebugProfiler {
            running,
            ticks: ProfilerTicks {
                min: MIN_TICKS,
                max: MAX_TICKS,
                default: DEFAULT_TICKS,
            },
            capture: captures.running.clone(),
            failed: captures.failed.clone(),
            captures: captures
                .kept
                .iter()
                .map(|kept| kept.detail.summary.clone())
                .collect(),
        }
    }

    pub fn profile(&self, id: u32) -> Result<Arc<ProfileDetail>, Error> {
        self.captures()
            .kept
            .iter()
            .find(|kept| kept.detail.summary.id == id)
            .map(|kept| Arc::clone(&kept.detail))
            .ok_or_else(|| ErrorCode::NotFound.into())
    }

    /// Has FXServer record `ticks`, held between [`MIN_TICKS`] and [`MAX_TICKS`], as `caller`: one
    /// capture at a time, audited before anything is written. The capture goes on by itself.
    pub async fn record(&self, caller: &Caller, ticks: u32) -> Result<DebugProfiler, Error> {
        if !self.inner.features.runs(Feature::Debug) {
            return Err(ErrorCode::FeatureDisabled.into());
        }
        let ticks = ticks.clamp(MIN_TICKS, MAX_TICKS);
        let access = self
            .inner
            .supervisor
            .profile_access()
            .await
            .map_err(control_error)?;
        let now = self.inner.clock.now();
        {
            let mut captures = self.captures();
            if captures.running.is_some() {
                return Err(ErrorCode::Conflict.into());
            }
            captures.running = Some(ProfilerRun {
                step: ProfilerStep::Recording,
                ticks,
                started_at: now,
                by: caller.username.clone(),
            });
            captures.failed = None;
        }
        let started = self.begin(caller, ticks, now).await;
        let lines = match started {
            Ok(lines) => lines,
            Err(error) => {
                self.captures().running = None;
                return Err(error);
            }
        };
        tokio::spawn(
            self.clone()
                .capture(access, ticks, caller.username.clone(), now, lines),
        );
        Ok(self.profiler())
    }

    /// Audits the capture and writes its first line, once the console is followed.
    async fn begin(
        &self,
        caller: &Caller,
        ticks: u32,
        now: Timestamp,
    ) -> Result<tokio::sync::broadcast::Receiver<Arc<observer_fxserver::console::ConsoleLine>>, Error> {
        let record = Record::by(caller, AuditAction::ProfilerRecorded)
            .target(Servers::DEFAULT)
            .details(json!({ "ticks": ticks }));
        self.inner.db.write(move |tx| record.write(tx, now)).await?;
        let lines = self.inner.console.follow();
        match self
            .inner
            .supervisor
            .profiler(ProfilerLine::Record(ticks), &caller.username)
            .await
        {
            Ok(()) | Err(ControlError::Stdin(StdinError::Pending)) => Ok(lines),
            Err(error) => Err(control_error(error)),
        }
    }

    async fn capture(
        self,
        access: ProfileAccess,
        ticks: u32,
        by: String,
        started_at: Timestamp,
        lines: tokio::sync::broadcast::Receiver<Arc<observer_fxserver::console::ConsoleLine>>,
    ) {
        let outcome = self.captured(&access, ticks, &by, lines).await;
        let at = self.inner.clock.now();
        let mut captures = self.captures();
        captures.running = None;
        match outcome {
            Ok(profile) => {
                captures.last_id += 1;
                let id = captures.last_id;
                captures.keep(access.generation, detail(id, started_at, by, ticks, profile));
            }
            Err(failure) => {
                warn!(?failure, "a capture of FXServer's profiler gave nothing");
                captures.failed = Some(ProfilerFailed { at, by, failure });
            }
        }
    }

    async fn captured(
        &self,
        access: &ProfileAccess,
        ticks: u32,
        by: &str,
        mut lines: tokio::sync::broadcast::Receiver<Arc<observer_fxserver::console::ConsoleLine>>,
    ) -> Result<Profile, ProfilerFailure> {
        // What FXServer served before: a trace that is still that one is not this capture's yet.
        let before = fingerprint(access.trace(TRACE_TIMEOUT).await.ok().flatten().as_deref());
        let deadline = TICK * ticks * 4 + STOP_GRACE;
        let stopped = tokio::time::timeout(deadline, async {
            loop {
                match lines.recv().await {
                    Ok(line) if profile::stopped(&line, access.generation) => return true,
                    Ok(line) if line.generation != access.generation => return false,
                    Ok(_) | Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => return false,
                }
            }
        })
        .await;
        match stopped {
            Ok(true) => {}
            Ok(false) => return Err(ProfilerFailure::ServerRestarted),
            Err(_) => {
                if self
                    .inner
                    .supervisor
                    .profiler(ProfilerLine::Stop, by)
                    .await
                    .is_err()
                {
                    return Err(ProfilerFailure::ServerRestarted);
                }
                tokio::time::sleep(AFTER_STOP).await;
                // What was recorded until then is kept: fewer ticks than asked.
            }
        }
        self.reading();
        self.view(access, by, before).await
    }

    fn reading(&self) {
        if let Some(run) = self.captures().running.as_mut() {
            run.step = ProfilerStep::Reading;
        }
    }

    /// Has FXServer view the recording, and reads the trace once it is a new one.
    async fn view(
        &self,
        access: &ProfileAccess,
        by: &str,
        before: Option<u64>,
    ) -> Result<Profile, ProfilerFailure> {
        if self
            .inner
            .supervisor
            .profiler(ProfilerLine::View, by)
            .await
            .is_err()
        {
            return Err(ProfilerFailure::ServerRestarted);
        }
        let read = async {
            loop {
                tokio::time::sleep(VIEW_POLL).await;
                let trace = access
                    .trace(TRACE_TIMEOUT)
                    .await
                    .map_err(|error| failure_of(&error))?;
                if let Some(trace) = trace
                    && fingerprint(Some(&trace)) != before
                {
                    return profile::read(&trace).map_err(|error| match error {
                        TraceError::Invalid(_) | TraceError::Empty => ProfilerFailure::Unreadable,
                    });
                }
            }
        };
        tokio::time::timeout(VIEW_WAIT, read)
            .await
            .unwrap_or(Err(ProfilerFailure::NoTrace))
    }
}

#[cfg(test)]
mod tests {
    use observer_fxserver::profile::{EventTime, ResourceTime, SlowTick, ThreadTime, Timed};

    use super::*;

    #[test]
    fn a_capture_is_summed_up_by_its_median_tick_its_longest_and_its_slow_ticks() {
        let profile = Profile {
            ticks_us: vec![2000, 242_000, 3000, 151_000, 1000],
            span_us: 400_000,
            resources: vec![ResourceTime {
                resource: "garage".to_owned(),
                own_us: 240_000,
                ticks_us: 240_000,
                events_us: 0,
                longest_us: 240_000,
            }],
            events: vec![EventTime {
                resource: "chat".to_owned(),
                event: "playerJoining".to_owned(),
                time: Timed {
                    count: 1,
                    total_us: 900,
                    longest_us: 900,
                },
            }],
            threads: vec![ThreadTime {
                resource: "garage".to_owned(),
                thread: "garage/server/main.lua[60..140]".to_owned(),
                time: Timed {
                    count: 1,
                    total_us: 230_000,
                    longest_us: 230_000,
                },
            }],
            slowest: vec![SlowTick {
                index: 1,
                start_us: 50_000,
                duration_us: 242_000,
                resources: vec![("garage".to_owned(), 230_000)],
            }],
            unmatched: 0,
        };
        let at: Timestamp = "2026-12-06T14:00:00Z".parse().unwrap();

        let detail = detail(3, at, "ada".to_owned(), 200, profile);

        let summary = &detail.summary;
        assert_eq!(
            (summary.id, summary.asked, summary.ticks),
            (3, 200, 5),
            "stopped before all"
        );
        assert_eq!(summary.span_us, 400_000);
        assert_eq!((summary.median_tick_us, summary.longest_tick_us), (3000, 242_000));
        assert_eq!(summary.slow_ticks, 2, "past 150 ms");
        assert_eq!(summary.busiest.as_deref(), Some("garage"));
        assert_eq!(detail.threads[0].runs, 1);
        assert_eq!(detail.events[0].event, "playerJoining");
        assert_eq!(detail.slowest[0].resources[0].own_us, 230_000);
    }

    #[test]
    fn only_the_last_five_captures_are_kept_newest_first() {
        let mut captures = Captures::default();
        let at: Timestamp = "2026-12-06T14:00:00Z".parse().unwrap();
        let profile = Profile {
            ticks_us: vec![1000],
            ..Profile::default()
        };
        for id in 1..=7 {
            captures.keep(id / 4, detail(id, at, "ada".to_owned(), 200, profile.clone()));
        }

        let ids: Vec<u32> = captures.kept.iter().map(|kept| kept.detail.summary.id).collect();

        assert_eq!(ids, [7, 6, 5, 4, 3]);
        let latest = |generation| captures.latest(generation).map(|detail| detail.summary.id);
        assert_eq!(latest(1), Some(7), "made in the start that runs");
        assert_eq!(latest(0), Some(3), "an earlier start's");
        assert_eq!(latest(2), None);
    }
}
