//! The topics a socket can follow, each with the permission it needs, its snapshot and where its
//! events come from. A new topic is a new arm here; the socket does the rest.

use std::pin::Pin;
use std::sync::Arc;

use futures_util::Stream;
use futures_util::stream;
use observer_app::nodes::Hub;
use observer_app::{Caller, ConsoleLines, Error, Features, Followed, LogFollower, Watching};
use observer_domain::audit::AuditEntry;
use observer_domain::diagnostics::DiagnosticsEvent;
use observer_domain::features::Feature;
use observer_domain::live::{AuditSnapshot, ObserverStatus, Topic, TopicEvent, TopicSnapshot};
use observer_domain::logs::LogAlerts;
use observer_domain::metrics::{LiveSample, MetricsSnapshot};
use observer_domain::permissions::Permissions;
use observer_domain::server::ConsoleBatch;
use tokio::sync::broadcast::{self, error::RecvError};
use tokio::sync::watch;

use observer_domain::error::ErrorCode;

use crate::{AppState, Scope};

pub(crate) type Events = Pin<Box<dyn Stream<Item = Delivery> + Send>>;

pub(crate) enum Delivery {
    Event(Box<TopicEvent>),
    /// Events were lost before they reached the socket: the client must start over.
    Missed,
}

/// A topic as one socket follows it.
pub(crate) struct Feed {
    pub snapshot: TopicSnapshot,
    /// `None` for a topic that only has a snapshot.
    pub events: Option<Events>,
}

/// Whether `held` lets a user follow `topic`. FXServer's state is the dashboard's, and also what
/// the console and the server controls go by to show whether they can act.
pub(crate) fn allows(topic: Topic, held: Permissions) -> bool {
    let any = |permissions: &[Permissions]| permissions.iter().any(|&permission| held.contains(permission));
    match topic {
        Topic::Status | Topic::MetricsLive => any(&[Permissions::DASHBOARD_VIEW]),
        Topic::ServerStatus => any(&[
            Permissions::DASHBOARD_VIEW,
            Permissions::CONSOLE_VIEW,
            Permissions::SERVER_CONTROL,
        ]),
        Topic::Audit => any(&[Permissions::AUDIT_VIEW]),
        Topic::Console => any(&[Permissions::CONSOLE_VIEW]),
        Topic::ServerSchedule => any(&[
            Permissions::DASHBOARD_VIEW,
            Permissions::SCHEDULE_MANAGE,
            Permissions::SERVER_CONTROL,
        ]),
        Topic::ServerArtifacts => any(&[Permissions::DASHBOARD_VIEW, Permissions::ARTIFACTS_VIEW]),
        // The alert list names programs and modules, never a command line or a path.
        Topic::ServerAlerts => any(&[Permissions::DASHBOARD_VIEW, Permissions::DIAGNOSTICS_VIEW]),
        Topic::ServerDiagnostics => any(&[Permissions::DIAGNOSTICS_VIEW]),
        Topic::ServerChanges => any(&[Permissions::CHANGES_VIEW]),
        Topic::ServerMap => any(&[Permissions::PLAYERS_MAP]),
        // Names, versions and states: what the dashboard's start already shows one by one.
        Topic::ServerResources => any(&[Permissions::DASHBOARD_VIEW, Permissions::RESOURCES_CONTROL]),
        Topic::ServerEntities => any(&[Permissions::ENTITIES_VIEW]),
        // An alert carries a line the account reads, as the lines' own topic would.
        Topic::ServerLogs | Topic::ServerLogAlerts => any(&[Permissions::LOGS_VIEW]),
        Topic::ServerLogsPrivate => any(&[Permissions::LOGS_PRIVATE]),
        Topic::ServerClothing => any(&[Permissions::CLOTHING_VIEW]),
        Topic::ServerRecordings => any(&[Permissions::RECORDINGS_VIEW]),
        // As `GET /nodes`: every account sees which nodes there are, as it sees the servers.
        Topic::Nodes => true,
        // Counts and a switch, no player: the rail and the status card show them everywhere.
        Topic::ServerAdmission => any(&[
            Permissions::DASHBOARD_VIEW,
            Permissions::PLAYERS_VIEW,
            Permissions::SERVER_CONTROL,
        ]),
    }
}

/// Whether `topic` follows one server rather than Observer itself.
pub(crate) fn of_server(topic: Topic) -> bool {
    !matches!(topic, Topic::Status | Topic::Audit | Topic::Nodes)
}

/// Whether the feature `topic` belongs to runs; the topics of no feature always do.
pub(crate) fn runs(topic: Topic, features: &Features) -> bool {
    Feature::of_topic(topic).is_none_or(|feature| features.runs(feature))
}

/// Opens a topic for one socket. Its events are subscribed to before its snapshot is taken, so
/// that nothing falls between the two. `since` resumes the console after the line of that number.
#[expect(clippy::too_many_lines, reason = "one arm per topic, read best as one match")]
pub(crate) async fn open(
    topic: Topic,
    since: Option<u64>,
    state: &AppState,
    server: Option<&Scope>,
    caller: &Caller,
) -> Result<Feed, Error> {
    let scope = || server.ok_or_else(|| Error::from(ErrorCode::ServerNotFound));
    match topic {
        Topic::Status => Ok(Feed {
            snapshot: TopicSnapshot::Status(ObserverStatus {
                version: state.build.version.to_owned(),
                started_at: state.live.started_at,
            }),
            events: None,
        }),
        Topic::Audit => {
            let entries = state.audit.follow();
            let latest_id = state.audit.latest_id().await?;
            Ok(Feed {
                snapshot: TopicSnapshot::Audit(AuditSnapshot { latest_id }),
                events: Some(audit_events(entries, latest_id)),
            })
        }
        Topic::ServerStatus => Ok(followed(
            scope()?.supervision.status(),
            TopicSnapshot::ServerStatus,
            TopicEvent::ServerStatus,
        )),
        Topic::ServerSchedule => Ok(followed(
            scope()?.schedule.status(),
            TopicSnapshot::ServerSchedule,
            TopicEvent::ServerSchedule,
        )),
        Topic::ServerArtifacts => Ok(followed(
            scope()?.artifacts.status(),
            |status| TopicSnapshot::ServerArtifacts(Box::new(status)),
            |status| TopicEvent::ServerArtifacts(Box::new(status)),
        )),
        Topic::Console => {
            let (snapshot, lines) = scope()?.supervision.console(since);
            Ok(Feed {
                snapshot: TopicSnapshot::Console(snapshot),
                events: Some(console_events(lines)),
            })
        }
        Topic::MetricsLive => {
            let (latest, samples) = scope()?.metrics()?.live();
            Ok(Feed {
                snapshot: TopicSnapshot::MetricsLive(MetricsSnapshot { latest }),
                events: Some(metrics_events(samples)),
            })
        }
        Topic::ServerAlerts => Ok(followed(
            scope()?.diagnostics()?.alerts(),
            TopicSnapshot::ServerAlerts,
            TopicEvent::ServerAlerts,
        )),
        Topic::ServerDiagnostics => {
            let (snapshot, events) = scope()?.diagnostics()?.follow().await?;
            Ok(Feed {
                snapshot: TopicSnapshot::ServerDiagnostics(snapshot),
                events: Some(diagnostics_events(events)),
            })
        }
        Topic::ServerMap => {
            let (snapshot, live, watching) = scope()?.map()?.watch();
            Ok(Feed {
                snapshot: TopicSnapshot::ServerMap(snapshot),
                events: Some(watched_events(live, watching, TopicEvent::ServerMap)),
            })
        }
        Topic::ServerAdmission => Ok(followed(
            scope()?.admission.status(),
            TopicSnapshot::ServerAdmission,
            TopicEvent::ServerAdmission,
        )),
        Topic::ServerLogs => log_feed(scope()?, false, caller).await,
        Topic::ServerLogsPrivate => log_feed(scope()?, true, caller).await,
        Topic::ServerLogAlerts => log_alerts(scope()?, caller).await,
        Topic::ServerEntities => {
            let (snapshot, live, watching) = scope()?.entities()?.watch();
            Ok(Feed {
                snapshot: TopicSnapshot::ServerEntities(snapshot),
                events: Some(watched_events(live, watching, TopicEvent::ServerEntities)),
            })
        }
        Topic::ServerChanges => Ok(followed(
            scope()?.changes()?.live(),
            TopicSnapshot::ServerChanges,
            TopicEvent::ServerChanges,
        )),
        Topic::ServerResources => Ok(followed(
            scope()?.supervision.resources(),
            TopicSnapshot::ServerResources,
            TopicEvent::ServerResources,
        )),
        Topic::ServerClothing => Ok(followed(
            scope()?.clothing()?.live(),
            TopicSnapshot::ServerClothing,
            TopicEvent::ServerClothing,
        )),
        Topic::ServerRecordings => Ok(followed(
            scope()?.recordings.live(),
            TopicSnapshot::ServerRecordings,
            TopicEvent::ServerRecordings,
        )),
        Topic::Nodes => nodes_feed(state.hub()?.clone(), caller).await,
    }
}

async fn nodes_feed(hub: Hub, caller: &Caller) -> Result<Feed, Error> {
    let mut changes = hub.changes();
    changes.borrow_and_update();
    let list = hub.list(caller).await?;
    Ok(Feed {
        snapshot: TopicSnapshot::Nodes(list),
        events: Some(node_events(hub, caller.clone(), changes)),
    })
}

/// The whole list again at each change of a node. Changes that come while a list is read are
/// seen by the next one.
fn node_events(hub: Hub, caller: Caller, changes: watch::Receiver<u64>) -> Events {
    Box::pin(stream::unfold(
        (hub, caller, changes),
        |(hub, caller, mut changes)| async move {
            changes.changed().await.ok()?;
            changes.borrow_and_update();
            let delivery = match hub.list(&caller).await {
                Ok(list) => Delivery::Event(Box::new(TopicEvent::Nodes(list))),
                Err(_) => Delivery::Missed,
            };
            Some((delivery, (hub, caller, changes)))
        },
    ))
}

/// Each change of the records as it is made. A socket that falls behind starts over from a new
/// snapshot.
fn diagnostics_events(events: broadcast::Receiver<DiagnosticsEvent>) -> Events {
    Box::pin(stream::unfold(events, |mut events| async move {
        let delivery = match events.recv().await {
            Ok(event) => Delivery::Event(Box::new(TopicEvent::ServerDiagnostics(event))),
            Err(RecvError::Lagged(_)) => Delivery::Missed,
            Err(RecvError::Closed) => return None,
        };
        Some((delivery, events))
    }))
}

/// The alerts of the channels `caller` reads, from now on.
async fn log_alerts(server: &Scope, caller: &Caller) -> Result<Feed, Error> {
    Ok(Feed {
        snapshot: TopicSnapshot::ServerLogAlerts(LogAlerts::default()),
        events: Some(log_events(server.logs()?.follow_alerts(caller).await?, false)),
    })
}

/// The newest line, then the lines of the private channels when `private`, of the others
/// otherwise, as far as `caller` reads them.
async fn log_feed(server: &Scope, private: bool, caller: &Caller) -> Result<Feed, Error> {
    let (snapshot, batches) = server.logs()?.follow(private, caller).await?;
    Ok(Feed {
        snapshot: if private {
            TopicSnapshot::ServerLogsPrivate(snapshot)
        } else {
            TopicSnapshot::ServerLogs(snapshot)
        },
        events: Some(log_events(batches, private)),
    })
}

/// Each batch of lines as it is written. A socket that falls behind starts over from a page.
fn log_events(follower: LogFollower, private: bool) -> Events {
    Box::pin(stream::unfold(follower, move |mut follower| async move {
        let delivery = match follower.next().await? {
            Followed::Lines(batch) => Delivery::Event(Box::new(if private {
                TopicEvent::ServerLogsPrivate(batch)
            } else {
                TopicEvent::ServerLogs(batch)
            })),
            Followed::Alerts(alerts) => Delivery::Event(Box::new(TopicEvent::ServerLogAlerts(alerts))),
            Followed::Missed => Delivery::Missed,
        };
        Some((delivery, follower))
    }))
}

/// Each sample as it is taken. One that falls more than a few samples behind starts over from the
/// newest.
fn metrics_events(samples: broadcast::Receiver<LiveSample>) -> Events {
    Box::pin(stream::unfold(samples, |mut samples| async move {
        let delivery = match samples.recv().await {
            Ok(sample) => Delivery::Event(Box::new(TopicEvent::MetricsLive(sample))),
            Err(RecvError::Lagged(_)) => Delivery::Missed,
            Err(RecvError::Closed) => return None,
        };
        Some((delivery, samples))
    }))
}

/// A status as it stands, then the whole of it each time it changes.
fn followed<T>(
    mut status: watch::Receiver<T>,
    snapshot: fn(T) -> TopicSnapshot,
    event: fn(T) -> TopicEvent,
) -> Feed
where
    T: Clone + Send + Sync + 'static,
{
    let current = status.borrow_and_update().clone();
    Feed {
        snapshot: snapshot(current),
        events: Some(status_events(status, event)),
    }
}

/// The whole status each time it changes. A client too slow to see every change only misses the
/// ones a newer status already replaced.
fn status_events<T>(status: watch::Receiver<T>, event: fn(T) -> TopicEvent) -> Events
where
    T: Clone + Send + Sync + 'static,
{
    Box::pin(stream::unfold(status, move |mut status| async move {
        status.changed().await.ok()?;
        let current = status.borrow_and_update().clone();
        Some((Delivery::Event(Box::new(event(current))), status))
    }))
}

/// The changes of a view the server reads for only while someone looks, holding the guard that
/// keeps it reading: it goes with the subscription.
fn watched_events<T>(live: watch::Receiver<T>, watching: Watching, event: fn(T) -> TopicEvent) -> Events
where
    T: Clone + Send + Sync + 'static,
{
    Box::pin(stream::unfold(
        (live, watching),
        move |(mut live, watching)| async move {
            live.changed().await.ok()?;
            let current = live.borrow_and_update().clone();
            Some((Delivery::Event(Box::new(event(current))), (live, watching)))
        },
    ))
}

fn console_events(lines: ConsoleLines) -> Events {
    Box::pin(stream::unfold(lines, |mut lines| async move {
        let delivery = match lines.next().await? {
            Ok(lines) => Delivery::Event(Box::new(TopicEvent::Console(ConsoleBatch { lines }))),
            Err(_) => Delivery::Missed,
        };
        Some((delivery, lines))
    }))
}

/// The entries written after `latest_id`, which the snapshot already accounts for.
fn audit_events(entries: broadcast::Receiver<Arc<AuditEntry>>, latest_id: Option<i64>) -> Events {
    Box::pin(stream::unfold(entries, move |mut entries| async move {
        loop {
            let delivery = match entries.recv().await {
                Ok(entry) if latest_id.is_some_and(|latest| entry.id <= latest) => continue,
                Ok(entry) => Delivery::Event(Box::new(TopicEvent::Audit(AuditEntry::clone(&entry)))),
                Err(RecvError::Lagged(_)) => Delivery::Missed,
                Err(RecvError::Closed) => return None,
            };
            return Some((delivery, entries));
        }
    }))
}

#[cfg(test)]
mod tests {
    use futures_util::StreamExt;
    use observer_domain::server::ServerState;

    use super::*;

    fn sample(ts: i64) -> LiveSample {
        LiveSample {
            ts,
            state: ServerState::Online,
            values: std::collections::BTreeMap::new(),
            children: Vec::new(),
            cores: Some(8),
        }
    }

    #[tokio::test]
    async fn a_socket_that_fell_behind_the_samples_starts_over() {
        let (samples, receiver) = broadcast::channel(2);
        for ts in [0, 5, 10] {
            samples.send(sample(ts)).unwrap();
        }
        let mut events = metrics_events(receiver);

        assert!(matches!(events.next().await, Some(Delivery::Missed)));
        assert!(matches!(
            events.next().await,
            Some(Delivery::Event(event)) if matches!(*event, TopicEvent::MetricsLive(LiveSample { ts: 5, .. }))
        ));
        drop(samples);
        assert!(events.next().await.is_some(), "the last one queued");
        assert!(events.next().await.is_none(), "the samples ended");
    }
}
