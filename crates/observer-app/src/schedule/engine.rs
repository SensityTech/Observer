//! The schedule's rules, with no I/O and no clock of their own: [`step`] takes what the schedule
//! knows, its settings, what happened and the time, and says what to do about it. The driver in
//! `schedule.rs` turns the effects into stdin lines, supervisor calls, store writes and audit
//! entries.

use std::collections::BTreeMap;

use jiff::tz::{AmbiguousOffset, TimeZone};
use jiff::{SignedDuration, Timestamp, Unit};
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::schedule::{
    Delayed, MIN_GAP_MINUTES, MemoryRestart, NextRestart, Occurrence, OneOffRequest, OneOffRestart,
    PlannedDelay, PlannedOneOff, PlannedSkip, RestartSource, ScheduleMode, SchedulePlan, ScheduleSettings,
    ScheduleStatus, Skipped, parse_time,
};
use observer_domain::server::ServerState;
use observer_fxserver::bridge::BridgeEvent;

/// A restart this late still happens at once; a later one is missed.
pub(crate) const GRACE: SignedDuration = SignedDuration::from_mins(5);
/// A `settled` this far ahead was written while the clock was wrong.
const SETTLED_AHEAD: SignedDuration = SignedDuration::from_hours(24);
const MAX_DELAY: SignedDuration = SignedDuration::from_hours(12);
pub(crate) const MAX_DELAY_MINUTES: u32 = 720;
pub(crate) const MAX_ONE_OFF_MINUTES: u32 = 1440;
const UPCOMING: usize = 5;
/// About what a restart takes: the start it makes comes that long after its time.
const RESTART_TAKES: SignedDuration = SignedDuration::from_secs(30);
/// Who the bridge's events name for what the schedule does by itself.
pub(crate) const OBSERVER: &str = "observer";
/// How long FXServer's memory stays past the limit before a restart is planned: one sample past it
/// may be a moment's load.
const MEMORY_HELD: SignedDuration = SignedDuration::from_mins(1);
/// Samples further apart than this do not make one stretch past the limit.
const MEMORY_GAP: SignedDuration = SignedDuration::from_secs(30);
/// How far ahead the restart the memory asks for is planned, so that resources and players hear of
/// it at the usual warnings.
pub(crate) const MEMORY_LEAD: SignedDuration = SignedDuration::from_mins(10);
/// A run past the limit sooner than this after its start holds that much by itself: restarting it
/// would only start another run that does the same.
pub(crate) const MEMORY_SETTLED: SignedDuration = SignedDuration::from_hours(1);
const MEGABYTE: u64 = 1024 * 1024;

/// The stored settings with the zone they resolve to, and the memory limit's timings.
#[derive(Debug, Clone)]
pub(crate) struct Settings {
    pub stored: ScheduleSettings,
    pub version: Option<i64>,
    pub zone: TimeZone,
    /// The zone's IANA name, which the status shows.
    pub zone_name: String,
    /// [`MEMORY_SETTLED`], but in the browser tests.
    pub memory_settled: SignedDuration,
    /// [`MEMORY_LEAD`], but in the browser tests.
    pub memory_lead: SignedDuration,
}

/// FXServer as the schedule needs to see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ServerView {
    pub state: ServerState,
    pub generation: u32,
    /// Set while a process runs.
    pub started_at: Option<Timestamp>,
    /// Who is online, when FXServer says.
    pub players: Option<u64>,
}

/// A restart the schedule means to make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    pub at: Timestamp,
    pub source: RestartSource,
    /// The schedule's own time for it, before any delay; a one-off's time.
    pub occurrence: Timestamp,
    /// Who planned the one-off, or delayed the occurrence.
    pub by: Option<String>,
    /// The occurrence skipped for the one-off.
    pub replaces: Option<Timestamp>,
    /// The next occurrence is wanted besides the one-off.
    pub keeps_next: bool,
    /// Why the one-off happens, for the players.
    pub message: Option<String>,
}

impl Target {
    /// Who the restart is made by: Observer for the schedule's own, the planner for a one-off.
    pub(crate) fn made_by(&self) -> &str {
        match (self.source, &self.by) {
            (RestartSource::OneOff, Some(by)) => by,
            _ => OBSERVER,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AutoSkip {
    at: Timestamp,
    started_at: Timestamp,
}

fn dropped(target: Target, reason: DropReason, restored: Option<Timestamp>) -> Effect {
    Effect::OneOffDropped {
        one_off: PlannedOneOff {
            at: target.at,
            by: target.made_by().to_owned(),
            replaces: target.replaces,
            keeps_next: target.keeps_next,
            message: target.message,
        },
        reason,
        restored,
    }
}

/// FXServer's memory past the limit, from `since` to the latest sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MemoryOver {
    since: Timestamp,
    last: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Asked {
    generation: u32,
    target: Target,
}

/// Everything the schedule knows. Only the plan outlives Observer; the rest is rebuilt from what
/// FXServer does next.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct State {
    pub plan: SchedulePlan,
    server: Option<ServerView>,
    /// The generation of the run being watched.
    run: Option<u32>,
    /// The run the one-off belongs to. `None` gives it to the next run seen, which is what a
    /// plan read back after Observer restarted needs.
    one_off_run: Option<u32>,
    auto_skip: Option<AutoSkip>,
    /// The restart of the last step: once its time passes, it fires or is given up on.
    armed: Option<Target>,
    /// The smallest tier sent or passed for each `at`, in this run.
    warned: BTreeMap<Timestamp, u32>,
    /// The restart asked of the supervisor, until the run it starts shows up.
    asked: Option<Asked>,
    /// The time of the last step. What came due since, during a stall, a sleep or a clock jump,
    /// is caught up with at the next one; nothing from before Observer started is.
    caught_up: Option<Timestamp>,
    memory_over: Option<MemoryOver>,
    /// The run the memory already planned a restart of: a run gets one, which staff may cancel.
    memory_run: Option<u32>,
    /// The one-off the memory planned, while it is the plan's.
    memory_one_off: Option<(Timestamp, MemoryRestart)>,
}

impl State {
    pub(crate) fn restored(plan: SchedulePlan) -> Self {
        Self {
            plan,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Input {
    /// A deadline came, or the longest sleep ended.
    Tick,
    /// New settings were saved.
    Settings {
        by: String,
    },
    Server(ServerView),
    Skip {
        by: String,
    },
    Restore {
        by: String,
    },
    Delay {
        minutes: u32,
        by: String,
    },
    /// Already resolved to an instant by [`resolve_one_off`].
    OneOff {
        at: Timestamp,
        /// As [`OneOffRequest`] has them.
        replace_next: Option<bool>,
        message: Option<String>,
        by: String,
    },
    CancelOneOff {
        by: String,
    },
    /// The restart asked of the supervisor did not happen.
    RestartRefused {
        reason: Miss,
    },
    /// A sample of FXServer's private memory.
    Memory {
        bytes: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Miss {
    /// Observer saw the time pass too late: the host slept, or the clock jumped.
    Late { by: SignedDuration },
    /// Something else was already stopping or restarting FXServer.
    ServerBusy { state: Option<ServerState> },
    /// This host refuses the stored launch settings.
    LaunchInvalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DropReason {
    ServerRestarted,
    ServerStopped,
}

/// What a user's action did, for its audit entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Applied {
    Skipped {
        at: Timestamp,
    },
    Restored {
        at: Timestamp,
    },
    Delayed {
        occurrence: Timestamp,
        at: Timestamp,
        previous_at: Timestamp,
    },
    Planned {
        at: Timestamp,
        /// The time of the one planned before, when this one has another.
        previous_at: Option<Timestamp>,
        /// The occurrence of the schedule skipped for it.
        replaces: Option<Timestamp>,
        message: Option<String>,
    },
    Cancelled {
        at: Timestamp,
        /// The occurrence that was skipped for it, back in the schedule.
        restored: Option<Timestamp>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Effect {
    Announce(BridgeEvent),
    Restart(Target),
    /// The plan changed: it is written before anything else is done.
    Persist,
    Applied(Applied),
    Missed {
        target: Target,
        reason: Miss,
    },
    AutoSkipped {
        /// When it would have happened: later than `occurrence`, its own time, once someone moved it.
        at: Timestamp,
        occurrence: Timestamp,
        started_at: Timestamp,
    },
    /// The schedule's restart came while no one was online.
    EmptySkipped(Target),
    /// FXServer's memory stayed past the limit: a restart of the run is planned.
    MemoryPlanned {
        at: Timestamp,
        memory: MemoryRestart,
        previous_at: Option<Timestamp>,
    },
    OneOffDropped {
        one_off: PlannedOneOff,
        reason: DropReason,
        /// The occurrence that was skipped for it, back in the schedule.
        restored: Option<Timestamp>,
    },
    /// What a settings change took away: a skip or a delay of an occurrence it removed.
    Dropped {
        skip: Option<PlannedSkip>,
        delay: Option<PlannedDelay>,
    },
    /// `settled` was too far ahead to trust, and was dropped.
    SettledAhead(Timestamp),
    /// The action did not apply; the state is as it was.
    Refused(ApiError),
}

/// How a user's action changed the next restart, for resources that heard of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    Moved,
    Removed,
}

/// Applies `input`, then catches up with `now`: a due restart fires or is given up on, passed
/// skips are forgotten, the due warning goes out.
pub(crate) fn step(
    mut state: State,
    settings: &Settings,
    input: Input,
    now: Timestamp,
) -> (State, Vec<Effect>) {
    let before = state.clone();
    let previous = state.armed.clone();
    let mut effects = Vec::new();

    if let Some(settled) = state
        .plan
        .settled
        .filter(|settled| *settled > now + SETTLED_AHEAD)
    {
        state.plan.settled = None;
        effects.push(Effect::SettledAhead(settled));
    }
    let settings_change = matches!(input, Input::Settings { .. });
    if settings_change {
        // A time the change adds behind now is not owed a restart.
        state.caught_up = Some(now);
    }
    let applied = match input {
        Input::Tick => Ok(None),
        Input::Settings { by } => Ok(Some((by, Change::Removed, None))),
        Input::Server(view) => {
            state.observe(view, settings, now, &mut effects);
            Ok(None)
        }
        Input::Skip { by } => state
            .skip(settings, now, &by)
            .map(|applied| Some((by, Change::Removed, Some(applied)))),
        Input::Restore { by } => state
            .restore(settings, now)
            .map(|applied| Some((by, Change::Moved, Some(applied)))),
        Input::Delay { minutes, by } => state
            .delay(settings, now, minutes, &by)
            .map(|applied| Some((by, Change::Moved, Some(applied)))),
        Input::OneOff {
            at,
            replace_next,
            message,
            by,
        } => state
            .plan_one_off(settings, now, at, replace_next, message, &by)
            .map(|applied| Some((by, Change::Moved, Some(applied)))),
        Input::CancelOneOff { by } => state
            .cancel_one_off(now)
            .map(|applied| Some((by, Change::Removed, Some(applied)))),
        Input::RestartRefused { reason } => {
            if let Some(asked) = state.asked.take() {
                state.miss(asked.target, reason, now, &mut effects);
            }
            Ok(None)
        }
        Input::Memory { bytes } => Ok(state
            .watch_memory(settings, bytes, now, &mut effects)
            .then(|| (OBSERVER.to_owned(), Change::Moved, None))),
    };
    let change = match applied {
        Ok(change) => change,
        Err(error) => return (before, vec![Effect::Refused(error)]),
    };
    if let Some((_, _, Some(applied))) = &change {
        effects.push(Effect::Applied(applied.clone()));
    }

    let (skip, delay) = state.drop_stale(settings);
    if settings_change && (skip.is_some() || delay.is_some()) {
        effects.push(Effect::Dropped { skip, delay });
    }
    state.catch_up(settings, now, &mut effects);
    if let (Some(previous), Some((by, change, _))) = (previous, change) {
        state.tell_of_change(&previous, &by, change, &mut effects);
    }
    state.warn(settings, now, &mut effects);
    state.caught_up = Some(now);
    if state.plan != before.plan {
        effects.push(Effect::Persist);
    }
    (state, effects)
}

/// The next instant something is due: a warning tier, the restart itself, a skip to forget.
/// Always after `now`.
pub(crate) fn deadline(state: &State, settings: &Settings, now: Timestamp) -> Option<Timestamp> {
    let mut due = Vec::new();
    if let Some(target) = &state.armed {
        due.push(target.at);
        let below = state.warned.get(&target.at).copied().unwrap_or(u32::MAX);
        due.extend(
            settings
                .stored
                .warnings
                .iter()
                .filter(|&&tier| tier < below)
                .map(|&tier| target.at - minutes(tier)),
        );
    }
    due.extend(state.skip_ends());
    due.extend(state.auto_skip.map(|skip| state.due(skip.at)));
    due.into_iter().filter(|at| *at > now).min()
}

/// The `server.schedule` topic's value.
pub(crate) fn status(state: &State, settings: &Settings, now: Timestamp) -> ScheduleStatus {
    let upcoming = state
        .candidates(settings, now)
        .into_iter()
        .take(match settings.stored.mode {
            ScheduleMode::FixedTimes => UPCOMING,
            ScheduleMode::Interval => 1,
        })
        .map(|candidate| Occurrence {
            at: candidate.occurrence,
            time: candidate.time,
            skipped: candidate.skipped,
            delayed: candidate.delayed,
        })
        .collect();
    ScheduleStatus {
        settings: settings.stored.clone(),
        version: settings.version,
        zone: settings.zone_name.clone(),
        next: state.armed.as_ref().map(|target| NextRestart {
            at: target.at,
            source: target.source,
            by: target.by.clone(),
            delayed_from: (target.source == RestartSource::Schedule && target.occurrence != target.at)
                .then_some(target.occurrence),
        }),
        upcoming,
        one_off: state.plan.one_off.as_ref().map(|one_off| OneOffRestart {
            at: one_off.at,
            by: one_off.by.clone(),
            memory: state
                .memory_one_off
                .filter(|(at, _)| *at == one_off.at && one_off.by == OBSERVER)
                .map(|(_, memory)| memory),
            replaces: one_off
                .replaces
                .or_else(|| state.skipped_by_start(settings, one_off)),
            message: one_off.message.clone(),
        }),
    }
}

/// When a single restart asked for in minutes, or at a wall time, happens: the first such time in
/// `zone` at least a minute ahead, today or tomorrow, either pass of a time the clock change
/// repeats. Minutes count to the nearest second. Asked for neither, it keeps the time of the one
/// `planned`.
pub(crate) fn resolve_one_off(
    request: &OneOffRequest,
    planned: Option<Timestamp>,
    zone: &TimeZone,
    now: Timestamp,
) -> Result<Timestamp, ApiError> {
    match (request.in_minutes, request.at.as_deref()) {
        (Some(count), None) if (1..=MAX_ONE_OFF_MINUTES).contains(&count) => {
            let at = now + minutes(count);
            Ok(at.round(Unit::Second).unwrap_or(at))
        }
        (None, Some(time)) => {
            let minute = parse_time(time).ok_or(ErrorCode::InvalidRequest)?;
            let earliest = now + SignedDuration::from_mins(1);
            let today = now.to_zoned_datetime(zone.clone()).date();
            let mut date = today.yesterday().unwrap_or(today);
            for _ in 0..4 {
                if let Some(at) = wall_passes(date, minute, zone)
                    .into_iter()
                    .flatten()
                    .find(|at| *at >= earliest)
                {
                    return Ok(at);
                }
                date = date.tomorrow().unwrap_or(date);
            }
            Err(ErrorCode::InvalidRequest.into())
        }
        (None, None) => planned.ok_or_else(|| ErrorCode::NoOneOff.into()),
        _ => Err(ErrorCode::InvalidRequest.into()),
    }
}

/// One occurrence of the schedule as the plan sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Candidate {
    occurrence: Timestamp,
    /// When it happens: its own time, or the one it was delayed to.
    at: Timestamp,
    time: Option<String>,
    skipped: Option<Skipped>,
    delayed: Option<Delayed>,
}

impl State {
    fn observe(&mut self, view: ServerView, settings: &Settings, now: Timestamp, effects: &mut Vec<Effect>) {
        if matches!(view.state, ServerState::Stopped | ServerState::CrashLoop) {
            // A restart asked of the supervisor that ends here never started its run: a stop
            // overtook it, or its start failed. The next start is someone else's.
            self.asked = None;
            if self.one_off_run.is_some() {
                self.drop_one_off(DropReason::ServerStopped, now, effects);
            }
        }
        if let Some(started_at) = view.started_at
            && self.run != Some(view.generation)
        {
            let asked = self.asked.take_if(|asked| view.generation > asked.generation);
            let keeps_next = asked.as_ref().is_some_and(|asked| {
                asked.target.source == RestartSource::Schedule || asked.target.keeps_next
            });
            // A restart that came due while a single one was under way is the one its start skips.
            let after = asked.map_or(started_at, |asked| asked.target.at);
            self.run = Some(view.generation);
            self.warned.clear();
            if self.plan.one_off.is_some() {
                match self.one_off_run {
                    None => self.one_off_run = Some(view.generation),
                    Some(generation) if generation != view.generation => {
                        self.drop_one_off(DropReason::ServerRestarted, now, effects);
                    }
                    Some(_) => {}
                }
            }
            self.auto_skip = if keeps_next {
                None
            } else {
                self.recent_start(settings, after, started_at)
            };
            if let Some(skip) = self.auto_skip {
                effects.push(Effect::AutoSkipped {
                    at: self.due(skip.at),
                    occurrence: skip.at,
                    started_at: skip.started_at,
                });
            }
        }
        self.server = Some(view);
    }

    /// Before `auto_skip` is worked out: what it was planned in place of is then skipped, or not, as
    /// any restart that comes soon after a start.
    fn drop_one_off(&mut self, reason: DropReason, now: Timestamp, effects: &mut Vec<Effect>) {
        self.one_off_run = None;
        if let Some(one_off) = self.plan.one_off.take() {
            let restored = self.give_back(one_off.replaces, now);
            effects.push(Effect::OneOffDropped {
                one_off,
                reason,
                restored,
            });
        }
    }

    /// The restart of the schedule due first after `after`, when it comes too soon after
    /// `started_at`, a start the schedule did not make.
    fn recent_start(&self, settings: &Settings, after: Timestamp, started_at: Timestamp) -> Option<AutoSkip> {
        let stored = &settings.stored;
        if !stored.enabled || stored.mode != ScheduleMode::FixedTimes || stored.skip_after_start == 0 {
            return None;
        }
        let at = fixed_occurrences(&stored.times, &settings.zone, after, 2)
            .into_iter()
            .map(|(at, _)| at)
            .chain(self.delayed_past(after))
            .min_by_key(|at| (self.due(*at), *at))?;
        let soon = self.due(at).duration_since(started_at) < minutes(stored.skip_after_start);
        // One skipped for the one-off comes back with it: this start then skips it too.
        let replaced = self.plan.one_off.as_ref().and_then(|one_off| one_off.replaces);
        let skipped = self.plan_skips(at) && replaced != Some(at);
        let settled = self.plan.settled.is_some_and(|settled| at <= settled);
        (soon && !skipped && !settled).then_some(AutoSkip { at, started_at })
    }

    /// The occurrence the start a one-off makes will skip, and that the last start did not skip
    /// already, while the one-off is what comes next.
    fn skipped_by_start(&self, settings: &Settings, one_off: &PlannedOneOff) -> Option<Timestamp> {
        let next = self
            .armed
            .as_ref()
            .is_some_and(|target| target.source == RestartSource::OneOff);
        if !next || one_off.keeps_next {
            return None;
        }
        self.recent_start(settings, one_off.at, one_off.at + RESTART_TAKES)
            .map(|skip| skip.at)
            .filter(|at| self.auto_skip.is_none_or(|skip| skip.at != *at))
    }

    /// The occurrence whose own time is past at `at`, and that was delayed to later than `at`.
    fn delayed_past(&self, at: Timestamp) -> Option<Timestamp> {
        self.plan
            .delay
            .as_ref()
            .filter(|delay| delay.occurrence <= at && at < delay.to)
            .map(|delay| delay.occurrence)
    }

    /// When `occurrence` happens: at its own time, or at the one it was delayed to.
    fn due(&self, occurrence: Timestamp) -> Timestamp {
        self.plan
            .delay
            .as_ref()
            .filter(|delay| delay.occurrence == occurrence)
            .map_or(occurrence, |delay| delay.to)
    }

    fn plan_skips(&self, occurrence: Timestamp) -> bool {
        self.plan.skip.as_ref().is_some_and(|skip| skip.at == occurrence)
    }

    fn skip(&mut self, settings: &Settings, now: Timestamp, by: &str) -> Result<Applied, ApiError> {
        let first = self
            .candidates(settings, now)
            .into_iter()
            .find(|candidate| !matches!(candidate.skipped, Some(Skipped::RecentStart { .. })))
            .ok_or(ErrorCode::NothingToSkip)?;
        self.skip_occurrence(first.occurrence, by)?;
        Ok(Applied::Skipped { at: first.occurrence })
    }

    /// One at a time. A delay is kept with the skip: restoring brings the restart back at its
    /// delayed time.
    fn skip_occurrence(&mut self, occurrence: Timestamp, by: &str) -> Result<(), ApiError> {
        if self.plan.skip.is_some() {
            return Err(ErrorCode::AlreadySkipped.into());
        }
        self.plan.skip = Some(PlannedSkip {
            at: occurrence,
            by: by.to_owned(),
        });
        Ok(())
    }

    fn restore(&mut self, settings: &Settings, now: Timestamp) -> Result<Applied, ApiError> {
        let at = self
            .unskip(now)
            .or_else(|| self.skipped_by_start(settings, self.plan.one_off.as_ref()?))
            .ok_or(ErrorCode::NothingToRestore)?;
        if let Some(one_off) = &mut self.plan.one_off {
            one_off.keeps_next = true;
        }
        self.auto_skip.take_if(|skip| skip.at == at);
        Ok(Applied::Restored { at })
    }

    /// Takes the skip back while the restart it skips is still ahead.
    fn unskip(&mut self, now: Timestamp) -> Option<Timestamp> {
        let ends = self.skip_ends()?;
        self.plan.skip.take_if(|_| ends > now).map(|skip| skip.at)
    }

    /// Brings back the restart a one-off that will not happen was planned in place of, unless the
    /// last start skips it anyway.
    fn give_back(&mut self, replaced: Option<Timestamp>, now: Timestamp) -> Option<Timestamp> {
        let skip = self.plan.skip.as_ref()?;
        if Some(skip.at) != replaced {
            return None;
        }
        self.unskip(now)
            .filter(|at| self.auto_skip.is_none_or(|skip| skip.at != *at))
    }

    /// When the restart someone skipped would have happened.
    fn skip_ends(&self) -> Option<Timestamp> {
        self.plan.skip.as_ref().map(|skip| self.due(skip.at))
    }

    fn delay(
        &mut self,
        settings: &Settings,
        now: Timestamp,
        count: u32,
        by: &str,
    ) -> Result<Applied, ApiError> {
        if !(1..=MAX_DELAY_MINUTES).contains(&count) {
            return Err(ErrorCode::InvalidRequest.into());
        }
        let next = self
            .target(settings, now)
            .filter(|target| target.source == RestartSource::Schedule)
            .ok_or(ErrorCode::NothingToDelay)?;
        let to = next.at + minutes(count);
        let mut limit = next.occurrence + MAX_DELAY;
        if let Some(following) = self.following(settings, next.occurrence) {
            limit = limit.min(following - SignedDuration::from_mins(1));
        }
        if to > limit {
            let left = limit.duration_since(next.at).as_mins().max(0);
            return Err(ApiError::new(ErrorCode::DelayTooLong).with("maxMinutes", left));
        }
        self.plan.delay = Some(PlannedDelay {
            occurrence: next.occurrence,
            to,
            by: by.to_owned(),
        });
        Ok(Applied::Delayed {
            occurrence: next.occurrence,
            at: to,
            previous_at: next.at,
        })
    }

    fn plan_one_off(
        &mut self,
        settings: &Settings,
        now: Timestamp,
        at: Timestamp,
        replace_next: Option<bool>,
        message: Option<String>,
        by: &str,
    ) -> Result<Applied, ApiError> {
        let view = self
            .server
            .as_ref()
            .filter(|view| !matches!(view.state, ServerState::Stopped | ServerState::CrashLoop))
            .ok_or(ErrorCode::ServerNotRunning)?;
        // The run that stops, or hangs and is being killed, is the one the one-off would belong
        // to: its end would drop it.
        if matches!(view.state, ServerState::Stopping | ServerState::Hung) {
            return Err(ErrorCode::ServerStopping.into());
        }
        self.one_off_run = view.started_at.map(|_| view.generation);
        let previous = self.plan.one_off.take();
        let mut replaces = previous.as_ref().and_then(|previous| previous.replaces);
        let mut keeps_next = previous.as_ref().is_some_and(|previous| previous.keeps_next);
        if let Some(replace_next) = replace_next {
            self.give_back(replaces, now);
            if !replace_next {
                self.auto_skip.take_if(|skip| replaces == Some(skip.at));
            }
            keeps_next = !replace_next;
            replaces = if replace_next {
                self.skip_for_one_off(settings, now, by)?
            } else {
                None
            };
        }
        // The one after would restart the server first, and take the one-off with it.
        if let Some(following) = replaces.and_then(|replaced| self.following(settings, replaced)) {
            let limit = following - SignedDuration::from_mins(1);
            if at > limit {
                let left = limit.duration_since(now).as_mins().max(0);
                return Err(ApiError::new(ErrorCode::OneOffTooLate).with("maxMinutes", left));
            }
        }
        let message = message
            .or_else(|| previous.as_ref().and_then(|previous| previous.message.clone()))
            .filter(|message| !message.is_empty());
        // Left at its time, it stays the one of who planned it, Observer included.
        let (previous_at, by) = match previous {
            Some(previous) if previous.at == at => (None, previous.by),
            previous => (previous.map(|previous| previous.at), by.to_owned()),
        };
        self.plan.one_off = Some(PlannedOneOff {
            at,
            by,
            replaces,
            keeps_next,
            message: message.clone(),
        });
        Ok(Applied::Planned {
            at,
            previous_at,
            replaces,
            message,
        })
    }

    /// Skips the schedule's next restart for a one-off; `None` when it has none, or when that one
    /// will not happen anyway.
    fn skip_for_one_off(
        &mut self,
        settings: &Settings,
        now: Timestamp,
        by: &str,
    ) -> Result<Option<Timestamp>, ApiError> {
        let Some(next) = self
            .candidates(settings, now)
            .into_iter()
            .next()
            .filter(|next| next.skipped.is_none())
        else {
            return Ok(None);
        };
        self.skip_occurrence(next.occurrence, by)?;
        Ok(Some(next.occurrence))
    }

    fn cancel_one_off(&mut self, now: Timestamp) -> Result<Applied, ApiError> {
        let one_off = self.plan.one_off.take().ok_or(ErrorCode::NoOneOff)?;
        self.one_off_run = None;
        Ok(Applied::Cancelled {
            at: one_off.at,
            restored: self.give_back(one_off.replaces, now),
        })
    }

    /// Drops a skip or a delay whose occurrence the schedule no longer has.
    fn drop_stale(&mut self, settings: &Settings) -> (Option<PlannedSkip>, Option<PlannedDelay>) {
        let skip_stale = self
            .plan
            .skip
            .as_ref()
            .is_some_and(|skip| !self.produced(settings, skip.at));
        let delay_stale = self
            .plan
            .delay
            .as_ref()
            .is_some_and(|delay| !self.produced(settings, delay.occurrence));
        (
            self.plan.skip.take_if(|_| skip_stale),
            self.plan.delay.take_if(|_| delay_stale),
        )
    }

    fn catch_up(&mut self, settings: &Settings, now: Timestamp, effects: &mut Vec<Effect>) {
        loop {
            match self.target(settings, now) {
                Some(target) if target.at <= now => self.resolve(settings, target, now, effects),
                target => {
                    self.armed = target;
                    break;
                }
            }
        }
        // A skip lasts until the restart it skipped would have happened, or another restart
        // settled its occurrence.
        let ends = self.skip_ends();
        let settled = self.plan.settled;
        if let Some(skip) = self.plan.skip.take_if(|skip| {
            ends.is_some_and(|ends| ends <= now) || settled.is_some_and(|settled| skip.at <= settled)
        }) {
            self.settle(skip.at);
        }
        let ends = self.auto_skip.map(|skip| self.due(skip.at));
        if let Some(skip) = self.auto_skip.take_if(|_| ends.is_some_and(|ends| ends <= now)) {
            self.settle(skip.at);
        }
        // A one-off stands in for a restart only while that one is skipped: restored, gone from the
        // schedule or past its time, it is no longer the one-off's to give back.
        let skipped = self.plan.skip.as_ref().map(|skip| skip.at);
        if let Some(one_off) = &mut self.plan.one_off {
            one_off.replaces.take_if(|replaced| Some(*replaced) != skipped);
        }
        // What a restart settled was delayed for is done.
        let settled = self.plan.settled;
        self.plan
            .delay
            .take_if(|delay| settled.is_some_and(|settled| delay.occurrence <= settled));
    }

    /// A restart whose time came: it fires, or it is given up on.
    fn resolve(&mut self, settings: &Settings, target: Target, now: Timestamp, effects: &mut Vec<Effect>) {
        match target.source {
            RestartSource::Schedule => {
                self.settle(target.occurrence);
                self.plan
                    .delay
                    .take_if(|delay| delay.occurrence == target.occurrence);
            }
            RestartSource::OneOff => {
                self.plan.one_off = None;
                self.one_off_run = None;
            }
        }
        let state = self.server.as_ref().map(|view| view.state);
        let late = now.duration_since(target.at);
        match state {
            None | Some(ServerState::Stopped | ServerState::CrashLoop) => {
                if target.source == RestartSource::OneOff {
                    let restored = self.give_back(target.replaces, now);
                    effects.push(dropped(target, DropReason::ServerStopped, restored));
                }
            }
            // A restart is under way already: what this one was for is done.
            _ if self.asked.is_some() => {
                if target.source == RestartSource::OneOff {
                    effects.push(dropped(target, DropReason::ServerRestarted, None));
                }
            }
            _ if late > GRACE => self.miss(target, Miss::Late { by: late }, now, effects),
            Some(ServerState::Online | ServerState::Degraded) if self.empty_skips(settings, &target) => {
                self.take_back(&target, effects);
                effects.push(Effect::EmptySkipped(target));
            }
            Some(ServerState::Online | ServerState::Degraded) => {
                // Nothing that was due by now fires after this restart. One delayed past a single
                // restart is not due yet: it happens, unless the start skips it.
                let ahead = self
                    .delayed_past(now)
                    .filter(|_| target.source == RestartSource::OneOff);
                self.settle(ahead.map_or(now, |at| at - SignedDuration::from_millis(1)));
                self.asked = Some(Asked {
                    generation: self.server.as_ref().map_or(0, |view| view.generation),
                    target: target.clone(),
                });
                effects.push(Effect::Restart(target));
            }
            Some(state) => self.miss(target, Miss::ServerBusy { state: Some(state) }, now, effects),
        }
    }

    fn miss(&mut self, target: Target, reason: Miss, now: Timestamp, effects: &mut Vec<Effect>) {
        self.give_back(target.replaces, now);
        self.take_back(&target, effects);
        effects.push(Effect::Missed { target, reason });
    }

    /// Resources that heard of a restart that will not happen hear that it is off.
    fn take_back(&mut self, target: &Target, effects: &mut Vec<Effect>) {
        if self.announced(target.at) && self.online() {
            self.warned.remove(&target.at);
            effects.push(Effect::Announce(BridgeEvent::RestartSkipped {
                at: target.at.as_millisecond(),
                by: OBSERVER.to_owned(),
                reason: target.source,
            }));
        }
    }

    /// Whether the schedule's restart is skipped for want of anyone to restart it for. A count
    /// FXServer has not given keeps it.
    fn empty_skips(&self, settings: &Settings, target: &Target) -> bool {
        settings.stored.skip_when_empty
            && target.source == RestartSource::Schedule
            && self.server.as_ref().and_then(|view| view.players) == Some(0)
    }

    /// Plans a restart of a settled run once its memory stayed past the limit for [`MEMORY_HELD`],
    /// unless one comes within the lead anyway. Whether it planned one, in place of the next.
    fn watch_memory(
        &mut self,
        settings: &Settings,
        bytes: u64,
        now: Timestamp,
        effects: &mut Vec<Effect>,
    ) -> bool {
        let limit = settings.stored.memory_limit_mb;
        let run = self.run;
        let young = self
            .started_at()
            .is_none_or(|started_at| now.duration_since(started_at) < settings.memory_settled);
        if limit == 0
            || !self.online()
            || run.is_none()
            || young
            || self.memory_run == run
            || bytes <= u64::from(limit) * MEGABYTE
        {
            self.memory_over = None;
            return false;
        }
        let since = self
            .memory_over
            .filter(|over| now.duration_since(over.last) <= MEMORY_GAP)
            .map_or(now, |over| over.since);
        self.memory_over = Some(MemoryOver { since, last: now });
        let at = now + settings.memory_lead;
        let at = at.round(Unit::Second).unwrap_or(at);
        let sooner = self.armed.as_ref().is_some_and(|armed| armed.at <= at);
        if now.duration_since(since) < MEMORY_HELD || sooner || self.asked.is_some() {
            return false;
        }
        self.memory_over = None;
        self.memory_run = run;
        self.one_off_run = run;
        let memory = MemoryRestart {
            bytes,
            limit_mb: limit,
        };
        self.memory_one_off = Some((at, memory));
        let previous = self.plan.one_off.take();
        self.plan.one_off = Some(PlannedOneOff {
            at,
            by: OBSERVER.to_owned(),
            replaces: previous.as_ref().and_then(|previous| previous.replaces),
            keeps_next: previous.as_ref().is_some_and(|previous| previous.keeps_next),
            message: None,
        });
        effects.push(Effect::MemoryPlanned {
            at,
            memory,
            previous_at: previous.map(|previous| previous.at),
        });
        true
    }

    fn settle(&mut self, at: Timestamp) {
        if self.plan.settled.is_none_or(|settled| settled < at) {
            self.plan.settled = Some(at);
        }
    }

    /// Resources heard of the restart that was next before a user's action: they hear what
    /// became of it. They then count it gone, so should it come back, by a restore or a settings
    /// change, its warnings go out again.
    fn tell_of_change(&mut self, previous: &Target, by: &str, change: Change, effects: &mut Vec<Effect>) {
        let resolved = effects.iter().any(|effect| {
            matches!(effect, Effect::Restart(target) | Effect::Missed { target, .. } if target.at == previous.at)
        });
        let current = self.armed.as_ref();
        if resolved
            || !self.announced(previous.at)
            || !self.online()
            || current.is_some_and(|current| current.at == previous.at)
        {
            return;
        }
        let event = match (change, current) {
            (Change::Moved, Some(current)) => BridgeEvent::RestartRescheduled {
                at: current.at.as_millisecond(),
                previous_at: previous.at.as_millisecond(),
                by: by.to_owned(),
                reason: current.source,
                message: current.message.clone(),
            },
            _ => BridgeEvent::RestartSkipped {
                at: previous.at.as_millisecond(),
                by: by.to_owned(),
                reason: previous.source,
            },
        };
        self.warned.remove(&previous.at);
        effects.push(Effect::Announce(event));
    }

    fn announced(&self, at: Timestamp) -> bool {
        self.warned.contains_key(&at)
    }

    fn online(&self) -> bool {
        self.server
            .as_ref()
            .is_some_and(|view| matches!(view.state, ServerState::Online | ServerState::Degraded))
    }

    fn warn(&mut self, settings: &Settings, now: Timestamp, effects: &mut Vec<Effect>) {
        self.warned.retain(|at, _| *at + GRACE > now);
        let Some(target) = self.armed.clone() else {
            return;
        };
        let at = target.at;
        // The run a restart is about to end has nothing to hear of the next one.
        if !self.online() || self.asked.is_some() {
            return;
        }
        let left = at.duration_since(now);
        let seconds = u64::try_from((left.as_millis().max(0) + 500) / 1000).unwrap_or(u64::MAX);
        let below = self.warned.get(&at).copied().unwrap_or(u32::MAX);
        // Due by the seconds it announces, not the exact time left: a restart half a second past a
        // tier would otherwise go out as the tier above, then as its own, both saying the same.
        let Some(tier) = settings
            .stored
            .warnings
            .iter()
            .copied()
            .filter(|&tier| tier < below && seconds <= u64::from(tier) * 60)
            .min()
        else {
            return;
        };
        self.warned.insert(at, tier);
        effects.push(Effect::Announce(BridgeEvent::RestartScheduled {
            at: at.as_millisecond(),
            seconds_remaining: seconds,
            reason: target.source,
            message: target.message,
        }));
    }

    /// The next restart: the one-off, or the schedule's first occurrence neither skipped nor
    /// settled, at its delayed time when delayed. The one-off wins a tie.
    fn target(&self, settings: &Settings, now: Timestamp) -> Option<Target> {
        let schedule = self
            .candidates(settings, now)
            .into_iter()
            .find(|candidate| candidate.skipped.is_none())
            .map(|candidate| Target {
                at: candidate.at,
                source: RestartSource::Schedule,
                occurrence: candidate.occurrence,
                by: candidate.delayed.map(|delayed| delayed.by),
                replaces: None,
                keeps_next: false,
                message: None,
            });
        let one_off = self.plan.one_off.as_ref().map(|one_off| Target {
            at: one_off.at,
            source: RestartSource::OneOff,
            occurrence: one_off.at,
            by: Some(one_off.by.clone()),
            replaces: one_off.replaces,
            keeps_next: one_off.keeps_next,
            message: one_off.message.clone(),
        });
        match (schedule, one_off) {
            (Some(schedule), Some(one_off)) if schedule.at < one_off.at => Some(schedule),
            (schedule, one_off) => one_off.or(schedule),
        }
    }

    /// The occurrences that may still happen, in the order they would: those after `settled` and
    /// the last step, the ones that came due since included, and the armed or delayed one even
    /// when its own time is past.
    fn candidates(&self, settings: &Settings, now: Timestamp) -> Vec<Candidate> {
        let stored = &settings.stored;
        if !stored.enabled {
            return Vec::new();
        }
        let since = self.caught_up.map_or(now, |caught_up| caught_up.min(now));
        let floor = self.plan.settled.map_or(since, |settled| settled.max(since));
        let count = UPCOMING + 2;
        let mut found = match stored.mode {
            ScheduleMode::FixedTimes => fixed_occurrences(&stored.times, &settings.zone, floor, count),
            ScheduleMode::Interval => self
                .started_at()
                .map(|started_at| interval_occurrences(started_at, stored.interval_minutes, floor, count))
                .unwrap_or_default(),
        };
        let pending = [
            self.armed
                .as_ref()
                .filter(|armed| armed.source == RestartSource::Schedule)
                .map(|armed| armed.occurrence),
            self.plan.delay.as_ref().map(|delay| delay.occurrence),
        ];
        for occurrence in pending.into_iter().flatten() {
            let settled = self.plan.settled.is_some_and(|settled| occurrence <= settled);
            if occurrence <= floor && !settled && !found.iter().any(|(at, _)| *at == occurrence) {
                found.extend(self.occurrence_at(settings, occurrence));
            }
        }
        let mut candidates: Vec<Candidate> = found
            .into_iter()
            .map(|(occurrence, time)| {
                let delay = self
                    .plan
                    .delay
                    .as_ref()
                    .filter(|delay| delay.occurrence == occurrence);
                let manual = self.plan.skip.as_ref().filter(|skip| skip.at == occurrence);
                let recent = self
                    .auto_skip
                    .filter(|skip| skip.at == occurrence && stored.mode == ScheduleMode::FixedTimes);
                Candidate {
                    occurrence,
                    at: delay.map_or(occurrence, |delay| delay.to),
                    time,
                    skipped: manual
                        .map(|skip| Skipped::Manual { by: skip.by.clone() })
                        .or(recent.map(|skip| Skipped::RecentStart {
                            started_at: skip.started_at,
                        })),
                    delayed: delay.map(|delay| Delayed {
                        to: delay.to,
                        by: delay.by.clone(),
                    }),
                }
            })
            .collect();
        candidates.sort_by_key(|candidate| (candidate.at, candidate.occurrence));
        candidates
    }

    /// Whether the schedule, as set now, has an occurrence at `at`.
    fn produced(&self, settings: &Settings, at: Timestamp) -> bool {
        self.occurrence_at(settings, at).is_some()
    }

    /// The schedule's occurrence at `at`, with the time it comes from, if it has one.
    fn occurrence_at(&self, settings: &Settings, at: Timestamp) -> Option<(Timestamp, Option<String>)> {
        let stored = &settings.stored;
        if !stored.enabled {
            return None;
        }
        let before = at - SignedDuration::from_nanos(1);
        let first = match stored.mode {
            ScheduleMode::FixedTimes => fixed_occurrences(&stored.times, &settings.zone, before, 1),
            ScheduleMode::Interval => {
                interval_occurrences(self.started_at()?, stored.interval_minutes, before, 1)
            }
        };
        first.into_iter().next().filter(|(first, _)| *first == at)
    }

    /// The occurrence after `occurrence`, which a delay must stay before.
    fn following(&self, settings: &Settings, occurrence: Timestamp) -> Option<Timestamp> {
        let stored = &settings.stored;
        let next = match stored.mode {
            ScheduleMode::FixedTimes => fixed_occurrences(&stored.times, &settings.zone, occurrence, 1),
            ScheduleMode::Interval => {
                interval_occurrences(self.started_at()?, stored.interval_minutes, occurrence, 1)
            }
        };
        next.first().map(|(at, _)| *at)
    }

    fn started_at(&self) -> Option<Timestamp> {
        self.server.as_ref().and_then(|view| view.started_at)
    }
}

/// The first `count` instants after `after` at which one of `times` falls in `zone`, with the
/// time each comes from. A time a clock change skips happens as much later as the change lasts; a
/// time it repeats happens on its first pass. A time the change moves onto another, or to less than
/// [`MIN_GAP_MINUTES`] from it, is dropped that day: the other one restarts the server then.
pub(crate) fn fixed_occurrences(
    times: &[String],
    zone: &TimeZone,
    after: Timestamp,
    count: usize,
) -> Vec<(Timestamp, Option<String>)> {
    let minutes: Vec<(i32, &String)> = times
        .iter()
        .filter_map(|time| Some((parse_time(time)?, time)))
        .collect();
    if minutes.is_empty() || count == 0 {
        return Vec::new();
    }
    // From the day before, so that a time just before `after` can still drop one the clock
    // change moved next to it; one day more for the one that may be dropped.
    let days = count.div_ceil(minutes.len()) + 3;
    let start = after.to_zoned_datetime(zone.clone()).date();
    let mut date = start.yesterday().unwrap_or(start);
    let mut found: Vec<(Timestamp, bool, &String)> = Vec::new();
    for _ in 0..days {
        for &(minute, time) in &minutes {
            if let Some(at) = wall_time(date, minute, zone) {
                let moved = local_time(at, zone) != *time;
                found.push((at, moved, time));
            }
        }
        date = match date.tomorrow() {
            Ok(next) => next,
            Err(_) => break,
        };
    }
    found.sort_unstable();
    let gap = SignedDuration::from_mins(i64::from(MIN_GAP_MINUTES));
    let mut kept: Vec<(Timestamp, bool, &String)> = Vec::with_capacity(found.len());
    for occurrence in found {
        match kept.last_mut() {
            Some(last) if occurrence.0.duration_since(last.0) < gap => {
                // The one the clock change did not move stays.
                if last.1 && !occurrence.1 {
                    *last = occurrence;
                }
            }
            _ => kept.push(occurrence),
        }
    }
    kept.into_iter()
        .filter(|(at, _, _)| *at > after)
        .take(count)
        .map(|(at, _, time)| (at, Some(time.clone())))
        .collect()
}

/// `started_at + k × interval`, k ≥ 1, in real time, the first `count` after `after`.
fn interval_occurrences(
    started_at: Timestamp,
    interval_minutes: u32,
    after: Timestamp,
    count: usize,
) -> Vec<(Timestamp, Option<String>)> {
    let interval = minutes(interval_minutes).as_nanos();
    if interval <= 0 {
        return Vec::new();
    }
    let elapsed = after.duration_since(started_at).as_nanos();
    let first = if elapsed < 0 { 1 } else { elapsed / interval + 1 };
    (0..count)
        .filter_map(|index| {
            let k = first + i128::try_from(index).ok()?;
            let offset = i64::try_from(k * interval).ok()?;
            started_at
                .checked_add(SignedDuration::from_nanos(offset))
                .ok()
                .map(|at| (at, None))
        })
        .collect()
}

fn wall_time(date: jiff::civil::Date, minute: i32, zone: &TimeZone) -> Option<Timestamp> {
    wall_passes(date, minute, zone)[0]
}

/// The instants a wall time names on `date`: its first pass, then its second when the clock
/// change repeats it. A time the change skips happens as much later as the change lasts.
fn wall_passes(date: jiff::civil::Date, minute: i32, zone: &TimeZone) -> [Option<Timestamp>; 2] {
    let (Ok(hour), Ok(minute)) = (i8::try_from(minute / 60), i8::try_from(minute % 60)) else {
        return [None, None];
    };
    let passes = zone.to_ambiguous_timestamp(date.at(hour, minute, 0, 0));
    match passes.offset() {
        AmbiguousOffset::Fold { .. } => [passes.compatible().ok(), passes.later().ok()],
        _ => [passes.compatible().ok(), None],
    }
}

fn local_time(at: Timestamp, zone: &TimeZone) -> String {
    let zoned = at.to_zoned_datetime(zone.clone());
    format!("{:02}:{:02}", zoned.hour(), zoned.minute())
}

fn minutes(count: u32) -> SignedDuration {
    SignedDuration::from_mins(i64::from(count))
}

#[cfg(test)]
mod tests;
