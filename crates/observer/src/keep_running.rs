//! `observer run --keep-running`: Observer as a child of this process, in the same console, started
//! again once it installed a release (it exits with [`RESTART_CODE`] then, see [`watched`]) or after
//! a crash, and stopped for good by a stop it chose: Quit, Ctrl+C, the console's close or the end of
//! the session. What a Windows service gets from the service manager, for a host without one.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, ExitCode, ExitStatus};
use std::time::{Duration, Instant};

use anyhow::Context;
use observer_app::updates::handover::{self, HandoverState};
use observer_domain::updates::RollbackReason;
use observer_platform::{ConsoleEvent, ConsoleEvents};

use crate::config::Config;
use crate::update::{self, RESTART_CODE};

/// Set on the Observer this process watches, which then leaves its restarts to it.
const WATCHED: &str = "OBSERVER_KEEP_RUNNING";
const CRASH_DELAY: Duration = Duration::from_secs(5);
const CRASHES: usize = 5;
const CRASH_WINDOW: Duration = Duration::from_mins(2);

/// Whether `observer run --keep-running` watches this Observer.
pub fn watched() -> bool {
    std::env::var_os(WATCHED).is_some()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Next {
    Stop,
    /// Observer installed a release, or went back to the previous one.
    StartNow,
    /// Observer crashed: once the previous release is back, or after [`CRASH_DELAY`].
    StartAfterCrash,
    GiveUp,
}

/// The crashes of the last [`CRASH_WINDOW`].
#[derive(Debug, Default)]
struct Crashes(VecDeque<Instant>);

impl Crashes {
    fn next(&mut self, code: Option<i32>, stop_asked: bool, now: Instant) -> Next {
        if stop_asked || code == Some(0) {
            return Next::Stop;
        }
        if code == Some(i32::from(RESTART_CODE)) {
            return Next::StartNow;
        }
        self.0.retain(|&at| now.duration_since(at) < CRASH_WINDOW);
        self.0.push_back(now);
        if self.0.len() >= CRASHES {
            Next::GiveUp
        } else {
            Next::StartAfterCrash
        }
    }
}

pub async fn keep(config: &Config) -> anyhow::Result<ExitCode> {
    let data_dir = config.paths().root;
    // Says so at once, rather than after the crashes of an Observer that cannot take the folder.
    drop(crate::lock::acquire(&data_dir)?);
    let executable = std::env::current_exe().context("cannot tell where this executable is")?;
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut console = ConsoleEvents::listen().context("cannot listen for stop requests")?;
    let mut crashes = Crashes::default();
    let mut stop_asked = false;
    loop {
        let (code, ended) = match run_once(&executable, &args, &mut console, &mut stop_asked).await {
            Ok(status) => (status.code(), status.to_string()),
            // A new release that is no program fails here: it goes back like one that crashed.
            Err(error) => (None, format!("{error:#}")),
        };
        match crashes.next(code, stop_asked, Instant::now()) {
            Next::Stop => return Ok(ExitCode::from(u8::from(code != Some(0)))),
            Next::StartNow => eprintln!("Observer is starting again, as its update asked"),
            Next::GiveUp => {
                eprintln!(
                    "Observer ended {CRASHES} times in {} minutes ({ended}): it stays stopped. Its log is in {}",
                    CRASH_WINDOW.as_secs() / 60,
                    config.paths().logs.display()
                );
                return Ok(ExitCode::FAILURE);
            }
            Next::StartAfterCrash => {
                if put_back_previous(&data_dir) {
                    eprintln!(
                        "the new release of Observer ended as it started ({ended}); going back to the previous one"
                    );
                    continue;
                }
                eprintln!(
                    "Observer ended ({ended}); starting it again in {} seconds",
                    CRASH_DELAY.as_secs()
                );
                tokio::select! {
                    () = tokio::time::sleep(CRASH_DELAY) => {}
                    Some(_) = console.next() => return Ok(ExitCode::SUCCESS),
                }
            }
        }
    }
}

/// Runs Observer until it ends. A stop asked of this console reaches Observer too, which stops
/// FXServer gracefully: this process notes it, and waits.
async fn run_once(
    executable: &Path,
    args: &[OsString],
    console: &mut ConsoleEvents,
    stop_asked: &mut bool,
) -> anyhow::Result<ExitStatus> {
    let mut child = Command::new(executable)
        .args(args)
        .env(WATCHED, "1")
        .spawn()
        .with_context(|| format!("cannot start {}", executable.display()))?;
    let mut ended = tokio::task::spawn_blocking(move || child.wait());
    loop {
        tokio::select! {
            status = &mut ended => {
                return status
                    .context("the wait for Observer failed")?
                    .context("cannot wait for Observer");
            }
            Some(event) = console.next() => {
                *stop_asked = true;
                // Windows ends this process as soon as the close is let go, and Observer once its
                // own stop is done.
                if event == ConsoleEvent::Close {
                    console.release();
                }
            }
        }
    }
}

/// Puts the previous executable back when the new release ended before it had started, as the
/// Observer that installed it does when nothing watches it. Says whether it did.
fn put_back_previous(data_dir: &Path) -> bool {
    let Ok(Some(handover)) = handover::read(data_dir) else {
        return false;
    };
    if handover.state != HandoverState::Swapped {
        return false;
    }
    match update::roll_back(data_dir, handover, RollbackReason::Crashed) {
        Ok(_) => true,
        Err(error) => {
            eprintln!("error: cannot go back to the previous release: {error:#}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observer_stopped_on_purpose_stays_stopped_and_an_update_starts_again_at_once() {
        let mut crashes = Crashes::default();
        let now = Instant::now();

        assert_eq!(crashes.next(Some(0), false, now), Next::Stop);
        assert_eq!(crashes.next(Some(75), false, now), Next::StartNow);
        assert_eq!(crashes.next(Some(1), false, now), Next::StartAfterCrash);
        assert_eq!(
            crashes.next(Some(75), true, now),
            Next::Stop,
            "Ctrl+C before the update's exit"
        );
        assert_eq!(
            crashes.next(Some(1), true, now),
            Next::Stop,
            "a crash in the middle of a stop"
        );
    }

    #[test]
    fn five_crashes_within_two_minutes_end_the_restarts_and_slower_ones_never_do() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut slow = Crashes::default();
        let mut fast = Crashes::default();

        for crash in 0..20 {
            assert_eq!(
                slow.next(Some(1), false, at(crash * 30)),
                Next::StartAfterCrash,
                "crash {crash}"
            );
        }
        for crash in 0..4 {
            assert_eq!(
                fast.next(Some(-1_073_741_819), false, at(crash * 25)),
                Next::StartAfterCrash
            );
        }
        assert_eq!(fast.next(None, false, at(110)), Next::GiveUp);
    }

    #[test]
    fn updates_and_clean_stops_are_not_crashes() {
        let start = Instant::now();
        let mut crashes = Crashes::default();

        for _ in 0..4 {
            assert_eq!(crashes.next(Some(1), false, start), Next::StartAfterCrash);
        }
        for _ in 0..10 {
            assert_eq!(crashes.next(Some(75), false, start), Next::StartNow);
            assert_eq!(crashes.next(Some(0), false, start), Next::Stop);
        }
        assert_eq!(crashes.next(Some(1), false, start), Next::GiveUp);
    }
}
