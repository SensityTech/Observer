//! FXServer's runs as the supervisor's events tell them, written to the metrics database for the
//! charts' markers, with how long each resource took as the run started.

use observer_fxserver::start::Times;
use observer_fxserver::supervisor::{Cause, Event, EventKind, State, Supervisor};
use observer_store::metrics::runs::{self, EndCause, RunKey, StartCause};
use observer_store::metrics::starts;
use observer_store::{MetricsDatabase, StoreError, Transaction};
use tracing::warn;

/// What one event changes in a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    Started {
        at_ms: i64,
        cause: StartCause,
    },
    Ready {
        at_ms: i64,
    },
    Spawned {
        at_ms: i64,
    },
    Ended {
        at_ms: i64,
        cause: EndCause,
    },
    /// The crash just recorded was a hang.
    Hung,
    Build(u32),
}

impl Change {
    pub(crate) fn of(event: &Event) -> Option<Self> {
        match &event.kind {
            EventKind::State {
                to: State::Starting,
                cause,
                ..
            } => {
                let cause = match cause {
                    Cause::Requested { .. } => StartCause::Requested,
                    Cause::Restart { .. } | Cause::Scheduled { .. } => StartCause::Restart,
                    Cause::Recovery => StartCause::Recovery,
                    _ => return None,
                };
                Some(Self::Started {
                    at_ms: event.at_ms,
                    cause,
                })
            }
            EventKind::State {
                to: State::Online,
                cause: Cause::Ready,
                ..
            } => Some(Self::Ready { at_ms: event.at_ms }),
            EventKind::Spawned { .. } => Some(Self::Spawned { at_ms: event.at_ms }),
            EventKind::Exited { expected, .. } => Some(Self::Ended {
                at_ms: event.at_ms,
                cause: if *expected {
                    EndCause::Stopped
                } else {
                    EndCause::Crashed
                },
            }),
            EventKind::State {
                to: State::Crashed,
                cause: Cause::Hang { .. },
                ..
            } => Some(Self::Hung),
            _ => None,
        }
    }
}

pub(super) struct Runs {
    db: MetricsDatabase,
    observer_started: i64,
    /// The generation whose build is recorded.
    built: Option<u32>,
    /// The start taken on last, with its generation, until its spawn.
    starting: Option<(u32, Change)>,
    failing: bool,
    /// Where the times of a start are read once it is ready.
    supervisor: Option<Supervisor>,
}

impl Runs {
    pub(super) fn new(db: MetricsDatabase, observer_started: i64) -> Self {
        Self {
            db,
            observer_started,
            built: None,
            starting: None,
            failing: false,
            supervisor: None,
        }
    }

    /// Writes, as each run becomes ready, how long its start took for each resource.
    pub(super) fn with_times(mut self, supervisor: Supervisor) -> Self {
        self.supervisor = Some(supervisor);
        self
    }

    /// The times of `generation`'s start, if it is still the latest, without the bridge: it is
    /// Observer's own, and its name is drawn again at each start.
    fn times(&self, generation: u32) -> Option<Times> {
        let supervisor = self.supervisor.as_ref()?;
        let bridge = {
            let status = supervisor.status();
            let status = status.borrow();
            if status.generation != generation {
                return None;
            }
            status.bridge.clone()
        };
        let mut times = supervisor.start_times()?;
        if let Some(bridge) = bridge {
            times
                .started
                .retain(|slow| !slow.name.eq_ignore_ascii_case(&bridge));
            times.failed.retain(|name| !name.eq_ignore_ascii_case(&bridge));
        }
        Some(times)
    }

    /// Records the build of `generation` once the supervisor knows it.
    pub(super) async fn build(&mut self, generation: u32, build: u32) {
        if self.built != Some(generation) {
            self.built = Some(generation);
            self.apply(generation, Change::Build(build)).await;
        }
    }

    pub(super) async fn apply(&mut self, generation: u32, change: Change) {
        let started = match change {
            // A run is written with its spawn. The server shows as starting from before the
            // work that precedes it, and a start stopped, restarted or failed meanwhile never
            // ran: written at once, it would stay open with nothing to end it.
            Change::Started { .. } => {
                self.starting = Some((generation, change));
                return;
            }
            Change::Spawned { .. } => self
                .starting
                .take()
                .and_then(|(of, started)| (of == generation).then_some(started)),
            _ => None,
        };
        let run = RunKey {
            observer_started: self.observer_started,
            generation,
        };
        let times = match change {
            Change::Ready { at_ms } => self.times(generation).map(|times| (at_ms, times)),
            _ => None,
        };
        let written = self
            .db
            .write(move |tx| -> Result<(), StoreError> {
                if let Some(started) = started {
                    record(tx, run, started)?;
                }
                record(tx, run, change)?;
                if let Some((at_ms, times)) = times {
                    let started: Vec<(String, u64)> = times
                        .started
                        .into_iter()
                        .map(|slow| (slow.name, slow.ms))
                        .collect();
                    starts::record(tx, run, at_ms, &started, &times.failed, times.cut)?;
                }
                Ok(())
            })
            .await;
        match written {
            Ok(()) => self.failing = false,
            Err(error) if !self.failing => {
                self.failing = true;
                warn!(%error, generation, "a run of FXServer could not be recorded");
            }
            Err(_) => {}
        }
    }
}

fn record(tx: &Transaction<'_>, run: RunKey, change: Change) -> Result<(), StoreError> {
    match change {
        Change::Started { at_ms, cause } => runs::start(tx, run, at_ms, cause),
        Change::Ready { at_ms } => runs::ready(tx, run, at_ms),
        Change::Spawned { at_ms } => runs::spawned(tx, run, at_ms),
        Change::Ended { at_ms, cause } => runs::end(tx, run, at_ms, cause),
        Change::Hung => runs::hung(tx, run),
        Change::Build(build) => runs::build(tx, run, build),
    }
}

#[cfg(test)]
mod tests {
    use observer_domain::edition::Edition;
    use observer_domain::launch::{LaunchSettings, OneSync};
    use observer_fxserver::health::HangCause;
    use observer_store::scratch::Scratch;

    use super::*;

    fn launch() -> LaunchSettings {
        LaunchSettings {
            edition: Edition::FivemLegacy,
            data_path: "/srv/fivem".to_owned(),
            cfg_file: "server.cfg".to_owned(),
            onesync: OneSync::On,
            auto_start: false,
            txadmin_events: false,
            extra_arguments: Vec::new(),
            hang_detection: true,
            hang_timeout_seconds: 360,
            stop_hold_seconds: 60,
        }
    }

    fn event(kind: EventKind) -> Event {
        Event {
            at_ms: 1_761_642_000_000,
            generation: 2,
            kind,
        }
    }

    fn state(to: State, cause: Cause) -> Event {
        event(EventKind::State {
            from: State::Stopped,
            to,
            cause,
        })
    }

    #[test]
    fn starts_say_who_asked_and_ends_whether_anyone_did() {
        let at_ms = 1_761_642_000_000;
        let by = || "ada".to_owned();

        assert_eq!(
            Change::of(&state(State::Starting, Cause::Requested { by: by() })),
            Some(Change::Started {
                at_ms,
                cause: StartCause::Requested
            })
        );
        assert_eq!(
            Change::of(&state(State::Starting, Cause::Restart { by: by() })),
            Some(Change::Started {
                at_ms,
                cause: StartCause::Restart
            })
        );
        assert_eq!(
            Change::of(&state(State::Starting, Cause::Recovery)),
            Some(Change::Started {
                at_ms,
                cause: StartCause::Recovery
            })
        );
        assert_eq!(
            Change::of(&state(State::Online, Cause::Ready)),
            Some(Change::Ready { at_ms })
        );
        assert_eq!(Change::of(&state(State::Online, Cause::Recovered)), None);
        assert_eq!(
            Change::of(&event(EventKind::Spawned {
                pid: 1,
                probe: "127.0.0.1:30120".parse().unwrap(),
                build: "builds/1".into(),
                launch: Box::new(launch()),
            })),
            Some(Change::Spawned { at_ms })
        );
        let exited = |expected| {
            event(EventKind::Exited {
                code: Some(1),
                signal: None,
                description: "exit code 1".to_owned(),
                expected,
            })
        };
        assert_eq!(
            Change::of(&exited(true)),
            Some(Change::Ended {
                at_ms,
                cause: EndCause::Stopped
            })
        );
        assert_eq!(
            Change::of(&exited(false)),
            Some(Change::Ended {
                at_ms,
                cause: EndCause::Crashed
            })
        );
        assert_eq!(
            Change::of(&state(
                State::Crashed,
                Cause::Hang {
                    cause: HangCause::NoHeartbeat
                }
            )),
            Some(Change::Hung)
        );
    }

    #[tokio::test]
    async fn a_start_stopped_or_restarted_before_its_spawn_leaves_no_run_open() {
        const AT: i64 = 1_761_642_000_000;
        let dir = Scratch::new();
        let db = MetricsDatabase::open(dir.path().join("metrics.sqlite3"))
            .await
            .unwrap();
        dir.closes(db.clone().close());
        let mut runs = Runs::new(db.clone(), 1_761_600_000_000);
        let at = |generation, ms, kind| Event {
            at_ms: AT + ms,
            generation,
            kind,
        };
        let state = |generation, ms, to, cause| {
            at(
                generation,
                ms,
                EventKind::State {
                    from: State::Stopped,
                    to,
                    cause,
                },
            )
        };
        let ada = || Cause::Requested { by: "ada".to_owned() };
        let restart = || Cause::Restart {
            by: "grace".to_owned(),
        };
        let spawned = EventKind::Spawned {
            pid: 1,
            probe: "127.0.0.1:30120".parse().unwrap(),
            build: "builds/1".into(),
            launch: Box::new(launch()),
        };
        let events = [
            // Stopped during the work that comes before the spawn.
            state(1, 0, State::Starting, ada()),
            state(1, 1_000, State::Stopping, ada()),
            state(1, 2_000, State::Stopped, ada()),
            // Restarted during it, the restart's start then spawns.
            state(2, 10_000, State::Starting, ada()),
            state(2, 11_000, State::Stopping, restart()),
            state(3, 12_000, State::Starting, restart()),
            at(3, 20_000, spawned),
            state(3, 30_000, State::Online, Cause::Ready),
            at(
                3,
                40_000,
                EventKind::Exited {
                    code: Some(0),
                    signal: None,
                    description: "exit code 0".to_owned(),
                    expected: true,
                },
            ),
        ];

        for event in &events {
            if let Some(change) = Change::of(event) {
                runs.apply(event.generation, change).await;
            }
        }

        let rows = db
            .read(|conn| {
                let mut statement = conn.prepare(
                    "SELECT generation, started_ms, spawned_ms, ready_ms, ended_ms, start_cause, end_cause \
                     FROM server_run ORDER BY generation",
                )?;
                let rows = statement.query_map([], |row| {
                    Ok((
                        row.get::<_, u32>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, Option<i64>>(2)?,
                        row.get::<_, Option<i64>>(3)?,
                        row.get::<_, Option<i64>>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, Option<String>>(6)?,
                    ))
                })?;
                rows.collect::<Result<Vec<_>, _>>().map_err(StoreError::from)
            })
            .await
            .unwrap();
        assert_eq!(
            rows,
            [(
                3,
                AT + 12_000,
                Some(AT + 20_000),
                Some(AT + 30_000),
                Some(AT + 40_000),
                "restart".to_owned(),
                Some("stopped".to_owned())
            )]
        );
    }

    #[test]
    fn a_restart_the_schedule_made_starts_a_run_as_a_restart() {
        for by in ["observer", "ada"] {
            assert_eq!(
                Change::of(&state(State::Starting, Cause::Scheduled { by: by.to_owned() })),
                Some(Change::Started {
                    at_ms: 1_761_642_000_000,
                    cause: StartCause::Restart
                }),
                "{by}"
            );
        }
    }
}
