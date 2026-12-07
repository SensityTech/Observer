//! What asks Observer to stop: Ctrl+C everywhere; closing the console, logging off, shutting
//! down and Quit in the status window on Windows, or the service control manager when Observer
//! runs as a Windows service; SIGTERM (service managers) and SIGHUP (a closed SSH session) on Unix.

use std::io;
use std::time::{Duration, Instant};

use observer_domain::audit::StopSource;

use crate::server_run::ServerLine;

/// How long Observer asks its service manager for at a time while it stops, and how often.
pub const EXTEND_BY: Duration = Duration::from_secs(20);
pub const EXTEND_EVERY: Duration = Duration::from_secs(5);
/// What a stop still takes once no resource holds it: `quit`, the kill of what is left, then
/// Observer's own closing.
const AFTER_HOLD: Duration = Duration::from_secs(40);

/// Whether Observer asks its service manager for more time to stop. A stop no resource holds fits
/// the service's own limit, as it always did, and asks for nothing. While resources hold the stop
/// the wait is theirs, within the owner's limit: Observer asks for as long as it lasts, then for
/// what the stop takes after it, and no longer, so that a stop that hangs is still ended.
#[derive(Debug, Default)]
pub struct StopTime {
    until: Option<Instant>,
}

impl StopTime {
    pub fn asks(&mut self, held: bool, now: Instant) -> bool {
        if held {
            self.until = Some(now + AFTER_HOLD);
        }
        self.until.is_some_and(|until| now < until)
    }
}

/// The resources that hold the stop of each server: `chat`, or `Test: chat` once there are
/// several.
pub fn holding(servers: &[ServerLine]) -> Vec<String> {
    let several = servers.len() > 1;
    servers
        .iter()
        .flat_map(|line| {
            let held = line
                .status
                .borrow()
                .stop
                .as_ref()
                .map(|stop| stop.holding.clone())
                .unwrap_or_default();
            held.into_iter().map(move |resource| {
                if several {
                    format!("{}: {resource}", line.name)
                } else {
                    resource
                }
            })
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StopRequest {
    /// Windows is closing the console or ending the session, and ends the process about five
    /// seconds later.
    pub shortened: bool,
    pub from: StopSource,
}

pub struct Signals {
    #[cfg(windows)]
    source: Source,
    #[cfg(windows)]
    window: tokio::sync::mpsc::UnboundedReceiver<()>,
    #[cfg(windows)]
    requests: StopRequests,
    #[cfg(unix)]
    interrupt: tokio::signal::unix::Signal,
    #[cfg(unix)]
    terminate: tokio::signal::unix::Signal,
    #[cfg(unix)]
    hangup: tokio::signal::unix::Signal,
}

/// Where Windows asks for the stop: the console and the session, or the service control manager.
#[cfg(windows)]
enum Source {
    Console(observer_platform::ConsoleEvents),
    Service(crate::windows_service::ServiceStops),
}

/// Asks for the graceful stop, as Quit in the status window does.
#[cfg(windows)]
#[derive(Clone)]
pub struct StopRequests(tokio::sync::mpsc::UnboundedSender<()>);

#[cfg(windows)]
impl StopRequests {
    pub fn request(&self) {
        let _ = self.0.send(());
    }
}

impl Signals {
    /// Listens from now on: a request that comes before the first [`Signals::next`] waits for it,
    /// rather than end the process at once.
    pub fn listen() -> io::Result<Self> {
        #[cfg(windows)]
        {
            Ok(Self::from_source(Source::Console(
                observer_platform::ConsoleEvents::listen()?,
            )))
        }
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};

            Ok(Self {
                interrupt: signal(SignalKind::interrupt())?,
                terminate: signal(SignalKind::terminate())?,
                hangup: signal(SignalKind::hangup())?,
            })
        }
    }

    /// Listens to the service control manager only: a service has no console, and the end of a
    /// session is no reason for it to stop.
    #[cfg(windows)]
    pub fn service(stops: crate::windows_service::ServiceStops) -> Self {
        Self::from_source(Source::Service(stops))
    }

    #[cfg(windows)]
    fn from_source(source: Source) -> Self {
        let (requests, window) = tokio::sync::mpsc::unbounded_channel();
        Self {
            source,
            window,
            requests: StopRequests(requests),
        }
    }

    #[cfg(windows)]
    pub fn requests(&self) -> StopRequests {
        self.requests.clone()
    }

    pub async fn next(&mut self) -> StopRequest {
        #[cfg(windows)]
        {
            use observer_platform::ConsoleEvent;

            let from_console = |shortened| StopRequest {
                shortened,
                from: StopSource::Console,
            };
            let source = async {
                match &mut self.source {
                    Source::Console(console) => match console.next().await {
                        Some(ConsoleEvent::Interrupt) => from_console(false),
                        Some(ConsoleEvent::Close) => from_console(true),
                        None => std::future::pending().await,
                    },
                    Source::Service(stops) => {
                        let Some(control) = stops.controls.next().await else {
                            return std::future::pending().await;
                        };
                        stops.asked.store(true, std::sync::atomic::Ordering::Relaxed);
                        tracing::info!(?control, "the Windows service manager asks Observer to stop");
                        StopRequest {
                            shortened: false,
                            from: StopSource::Signal,
                        }
                    }
                }
            };
            tokio::select! {
                request = source => request,
                Some(()) = self.window.recv() => StopRequest {
                    shortened: false,
                    from: StopSource::Window,
                },
            }
        }
        #[cfg(unix)]
        {
            tokio::select! {
                _ = self.interrupt.recv() => {}
                _ = self.terminate.recv() => {}
                _ = self.hangup.recv() => {}
            }
            StopRequest {
                shortened: false,
                from: StopSource::Signal,
            }
        }
    }

    /// After a console close, Windows ends the process as soon as it is let go; call this once
    /// everything is stopped.
    #[cfg_attr(
        unix,
        expect(clippy::unused_self, reason = "only a Windows console holds the process")
    )]
    pub fn release(&self) {
        #[cfg(windows)]
        if let Source::Console(console) = &self.source {
            console.release();
        }
    }
}

#[cfg(test)]
mod stop_time {
    use jiff::Timestamp;
    use observer_domain::server::{LaunchReadiness, ServerState, ServerStatus, StopProgress};

    use super::*;

    #[test]
    fn a_stop_no_resource_holds_asks_the_service_manager_for_nothing() {
        let mut time = StopTime::default();
        let start = Instant::now();

        for seconds in [0, 5, 30, 300] {
            assert!(
                !time.asks(false, start + Duration::from_secs(seconds)),
                "{seconds} s"
            );
        }
    }

    #[test]
    fn a_held_stop_asks_while_it_is_held_then_for_what_is_left_and_no_longer() {
        let mut time = StopTime::default();
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);

        assert!(!time.asks(false, at(0)));
        for seconds in [5, 60, 590] {
            assert!(time.asks(true, at(seconds)), "{seconds} s");
        }
        assert!(time.asks(false, at(595)));
        assert!(time.asks(false, at(629)));
        assert!(!time.asks(false, at(630)));
        assert!(EXTEND_BY < AFTER_HOLD);
    }

    fn line(name: &str, holding: &[&str]) -> ServerLine {
        let status = ServerStatus {
            state: ServerState::Stopping,
            cause: None,
            since: Timestamp::UNIX_EPOCH,
            started_at: None,
            generation: 1,
            problems: Vec::new(),
            build: None,
            players: None,
            restart_at: None,
            launch: LaunchReadiness::Ready,
            name: None,
            port: None,
            start: None,
            stop_holders: Vec::new(),
            stop: Some(StopProgress {
                since: Timestamp::UNIX_EPOCH,
                limit_at: Timestamp::UNIX_EPOCH,
                holding: holding.iter().map(|&resource| resource.to_owned()).collect(),
                released: Vec::new(),
            }),
        };
        ServerLine {
            id: name.to_lowercase(),
            name: name.to_owned(),
            status: tokio::sync::watch::channel(status).1,
        }
    }

    #[test]
    fn every_servers_resources_hold_the_stop_each_named_after_its_server_once_there_are_several() {
        assert_eq!(holding(&[line("Server", &["chat"])]), ["chat"]);
        assert_eq!(
            holding(&[line("Server", &[]), line("Test", &["chat", "esx"])]),
            ["Test: chat", "Test: esx"]
        );
        assert_eq!(
            holding(&[line("Server", &[]), line("Test", &[])]),
            Vec::<String>::new()
        );
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_request_from_the_window_is_a_graceful_stop_from_the_window() {
        let mut signals = Signals::listen().unwrap();

        signals.requests().request();

        assert_eq!(
            signals.next().await,
            StopRequest {
                shortened: false,
                from: StopSource::Window,
            }
        );
    }
}
