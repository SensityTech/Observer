//! What the bridge keeps for the server's resources to read, and the commits of the server folder
//! they hear of. The state of the server, its next restart, maintenance and the allowlist go to
//! the bridge once the server is online, whole, and again at each change; the bridge raises
//! `observer:stateChanged`. The SFTP commits of one login go out a few seconds of them at a time,
//! as `observer:filesChanged`. Both are best effort: a server that is not running hears nothing,
//! and nothing is kept for it.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use observer_domain::admission::AdmissionStatus;
use observer_domain::schedule::{RestartSource, ScheduleStatus};
use observer_fxserver::bridge::{
    self, AllowlistState, BridgeAction, ContractState, FilesHead, FolderChange, HealthState,
    MaintenanceState, ServerHealth, UpcomingRestart,
};
use observer_fxserver::supervisor::{Event, EventKind, State, Status, Supervisor};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until};
use tokio_util::sync::CancellationToken;
use tracing::warn;

use crate::{FileChange, Supervision};

/// Changes that come together, as a maintenance turned on with its name, go out as one.
const SETTLE: Duration = Duration::from_millis(250);
/// A login's commits go out once it has committed nothing for this long,
const QUIET: Duration = Duration::from_secs(3);
/// or this long after the first of them,
const LONGEST: Duration = Duration::from_secs(15);
/// or once there are this many.
const MOST_CHANGES: usize = 1000;

pub struct ContractSetup {
    pub supervision: Supervision,
    pub schedule: watch::Receiver<ScheduleStatus>,
    pub admission: watch::Receiver<AdmissionStatus>,
    /// Every server's commits: those of other servers are passed over.
    pub files: broadcast::Receiver<FileChange>,
}

/// The task that feeds the bridge; [`ContractTask::close`] ends it.
pub struct ContractTask {
    stop: CancellationToken,
    task: JoinHandle<()>,
}

impl ContractTask {
    pub async fn close(self) {
        self.stop.cancel();
        if let Err(error) = self.task.await {
            warn!(%error, "the task that feeds the bridge failed");
        }
    }
}

/// Starts feeding the bridge of the server `setup.supervision` runs.
pub fn start(setup: ContractSetup) -> ContractTask {
    let supervisor = setup.supervision.supervisor().clone();
    let feed = Feed {
        server: setup.supervision.server_id(),
        status: supervisor.status(),
        events: supervisor.events(),
        supervisor,
        schedule: setup.schedule,
        admission: setup.admission,
        files: Some(setup.files),
        pushed: None,
        push_at: Some(Instant::now()),
        batches: Batches::default(),
    };
    let stop = CancellationToken::new();
    let task = tokio::spawn(feed.run(stop.clone()));
    ContractTask { stop, task }
}

struct Feed {
    server: Arc<str>,
    supervisor: Supervisor,
    status: watch::Receiver<Status>,
    events: broadcast::Receiver<Event>,
    schedule: watch::Receiver<ScheduleStatus>,
    admission: watch::Receiver<AdmissionStatus>,
    /// `None` once the file service is gone.
    files: Option<broadcast::Receiver<FileChange>>,
    /// What the bridge of the running server holds, as far as Observer told it.
    pushed: Option<ContractState>,
    push_at: Option<Instant>,
    batches: Batches,
}

impl Feed {
    async fn run(mut self, stop: CancellationToken) {
        loop {
            let wake = [self.push_at, self.batches.due_at()].into_iter().flatten().min();
            tokio::select! {
                () = stop.cancelled() => return,
                changed = self.status.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    self.settle();
                }
                changed = self.schedule.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    self.settle();
                }
                changed = self.admission.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    self.settle();
                }
                event = self.events.recv() => match event {
                    // A bridge started anew holds nothing it was told, and one may have started
                    // among the events missed.
                    Ok(Event { kind: EventKind::BridgeReady, .. }) | Err(RecvError::Lagged(_)) => {
                        self.pushed = None;
                        self.settle();
                    }
                    Ok(_) => {}
                    Err(RecvError::Closed) => return,
                },
                change = recv(self.files.as_mut()) => match change {
                    Ok(change) if change.server == *self.server => self.batches.add(change, Instant::now()),
                    Ok(_) => {}
                    Err(RecvError::Lagged(missed)) => {
                        warn!(missed, "commits of the server folder went by without the resources hearing of them");
                    }
                    Err(RecvError::Closed) => self.files = None,
                },
                () = wake_at(wake) => {
                    let now = Instant::now();
                    if self.push_at.is_some_and(|at| at <= now) {
                        self.push_at = None;
                        self.push().await;
                    }
                    for (login, batch) in self.batches.due(now) {
                        self.announce(login, batch).await;
                    }
                }
            }
        }
    }

    fn settle(&mut self) {
        if self.push_at.is_none() {
            self.push_at = Some(Instant::now() + SETTLE);
        }
    }

    /// Tells the bridge the state when it moved, or when the bridge holds none.
    async fn push(&mut self) {
        // One channel read at a time: two held at once wait for good when their senders wait
        // on each other's readers.
        let status = self.status.borrow().clone();
        let schedule = self.schedule.borrow().clone();
        let admission = self.admission.borrow().clone();
        let state = contract_state(&status, &schedule, &admission);
        let Some(state) = state else {
            self.pushed = None;
            return;
        };
        if self.pushed.as_ref() == Some(&state) {
            return;
        }
        // A server that stops meanwhile is told at its next start.
        if self
            .supervisor
            .act(BridgeAction::State(state.clone()))
            .await
            .is_ok()
        {
            self.pushed = Some(state);
        }
    }

    async fn announce(&self, login: String, batch: Batch) {
        let head = FilesHead {
            server: self.server.to_string(),
            by: login,
            since: batch.since.as_millisecond(),
            at: batch.at.as_millisecond(),
        };
        let event = bridge::files_changed(&head, &batch.changes);
        // A server that is not running has no resource to tell.
        let _ = self.supervisor.announce(event).await;
    }
}

async fn recv(files: Option<&mut broadcast::Receiver<FileChange>>) -> Result<FileChange, RecvError> {
    match files {
        Some(files) => files.recv().await,
        None => std::future::pending().await,
    }
}

async fn wake_at(at: Option<Instant>) {
    match at {
        Some(at) => sleep_until(at).await,
        None => std::future::pending().await,
    }
}

/// The state the bridge holds for the resources, while the server is up; `None` otherwise, as
/// Observer tells a starting or a stopping server nothing.
fn contract_state(
    status: &Status,
    schedule: &ScheduleStatus,
    admission: &AdmissionStatus,
) -> Option<ContractState> {
    let state = match status.state {
        State::Online => HealthState::Online,
        State::Degraded => HealthState::Degraded,
        _ => return None,
    };
    let problems = if state == HealthState::Degraded {
        status.problems.iter().map(|&problem| problem.into()).collect()
    } else {
        Vec::new()
    };
    let server = ServerHealth {
        state,
        since: status.since_ms,
        started_at: status.started_ms?,
        problems,
    };
    let next_restart = schedule.next.as_ref().map(|next| {
        let mut warnings = schedule.settings.warnings.clone();
        warnings.sort_unstable_by_key(|&minutes| std::cmp::Reverse(minutes));
        warnings.dedup();
        UpcomingRestart {
            at: next.at.as_millisecond(),
            reason: next.source,
            warnings,
            by: next.by.clone(),
            delayed_from: next.delayed_from.map(Timestamp::as_millisecond),
            message: schedule
                .one_off
                .as_ref()
                .filter(|_| next.source == RestartSource::OneOff)
                .and_then(|one_off| one_off.message.clone()),
        }
    });
    let maintenance = &admission.maintenance;
    Some(ContractState {
        server,
        next_restart,
        maintenance: MaintenanceState {
            on: maintenance.on,
            at: maintenance
                .since
                .filter(|_| maintenance.on)
                .map(Timestamp::as_millisecond),
            by: maintenance.by.clone().filter(|_| maintenance.on),
        },
        allowlist: AllowlistState {
            on: admission.allowlist.enabled,
        },
    })
}

/// One login's commits not told yet.
#[derive(Debug)]
struct Batch {
    opened: Instant,
    last: Instant,
    since: Timestamp,
    at: Timestamp,
    changes: Vec<FolderChange>,
}

impl Batch {
    fn due_at(&self) -> Instant {
        if self.changes.len() >= MOST_CHANGES {
            return self.last;
        }
        (self.last + QUIET).min(self.opened + LONGEST)
    }
}

/// The commits of each login, until they go out.
#[derive(Debug, Default)]
struct Batches(HashMap<String, Batch>);

impl Batches {
    fn add(&mut self, change: FileChange, now: Instant) {
        let batch = self.0.entry(change.login).or_insert_with(|| Batch {
            opened: now,
            last: now,
            since: change.at,
            at: change.at,
            changes: Vec::new(),
        });
        batch.last = now;
        batch.at = batch.at.max(change.at);
        batch.changes.push(change.change);
    }

    fn due_at(&self) -> Option<Instant> {
        self.0.values().map(Batch::due_at).min()
    }

    /// The batches due by `now`, oldest first.
    fn due(&mut self, now: Instant) -> Vec<(String, Batch)> {
        let logins: Vec<String> = self
            .0
            .iter()
            .filter(|(_, batch)| batch.due_at() <= now)
            .map(|(login, _)| login.clone())
            .collect();
        let mut due: Vec<(String, Batch)> = logins
            .into_iter()
            .filter_map(|login| self.0.remove_entry(&login))
            .collect();
        due.sort_by_key(|(_, batch)| batch.opened);
        due
    }
}

#[cfg(test)]
mod tests;
