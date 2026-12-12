//! Watches the async runtime's worker threads from a thread of its own. A task that blocks instead
//! of waiting keeps its worker thread for as long as it blocks, and the tasks queued there wait;
//! once every worker thread is held, nothing async runs: no supervision, no statistics, no console,
//! no panel. Tokio cannot tell, and nothing else would say so in the log.

use std::io;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use tokio::runtime::RuntimeMetrics;
use tracing::{error, info, warn};

#[derive(Debug, Clone, Copy)]
struct Timings {
    look_every: Duration,
    /// A worker thread that publishes nothing for this long while it runs is held.
    held_after: Duration,
}

const TIMINGS: Timings = Timings {
    look_every: Duration::from_secs(5),
    held_after: Duration::from_secs(30),
};

/// The watch goes on until this is dropped.
pub struct Watchdog {
    _stop: mpsc::Sender<()>,
}

impl Watchdog {
    pub fn start(metrics: RuntimeMetrics) -> io::Result<Self> {
        Self::start_with(metrics, TIMINGS, log)
    }

    fn start_with(
        metrics: RuntimeMetrics,
        timings: Timings,
        mut tell: impl FnMut(Change) + Send + 'static,
    ) -> io::Result<Self> {
        let (stop, stopped) = mpsc::channel();
        thread::Builder::new()
            .name("runtime-watchdog".to_owned())
            .spawn(move || {
                let mut watch = Watch::new(metrics.num_workers(), timings.held_after);
                while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(timings.look_every) {
                    let published: Vec<Published> = (0..metrics.num_workers())
                        .map(|worker| Published {
                            park_unpark: metrics.worker_park_unpark_count(worker),
                            busy: metrics.worker_total_busy_duration(worker),
                        })
                        .collect();
                    for change in watch.look(Instant::now(), &published) {
                        tell(change);
                    }
                }
            })?;
        Ok(Self { _stop: stop })
    }
}

fn log(change: Change) {
    match change {
        Change::Held {
            worker,
            still,
            held,
            threads,
        } => warn!(
            thread = worker,
            seconds = still.as_secs(),
            held,
            threads,
            "a task holds a thread of the async runtime without letting go; the tasks queued there wait behind it"
        ),
        Change::LetGo { worker, still } => info!(
            thread = worker,
            seconds = still.as_secs(),
            "a task let go of the thread of the async runtime it held"
        ),
        Change::AllHeld { threads } => error!(
            threads,
            "every thread of the async runtime is held: until one is let go, Observer neither supervises FXServer, nor records, nor answers the panel"
        ),
    }
}

/// What a worker thread last published to the runtime's metrics. Tokio publishes them when the
/// thread parks and after every few tasks it runs: a thread inside a single poll publishes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Published {
    park_unpark: u64,
    busy: Duration,
}

impl Published {
    /// Tokio counts each park and each unpark: the count is odd while the thread is parked.
    fn running(self) -> bool {
        self.park_unpark.is_multiple_of(2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    /// `worker` has run a single task for `still`; `held` of the `threads` are held now.
    Held {
        worker: usize,
        still: Duration,
        held: usize,
        threads: usize,
    },
    /// `worker`, held for about `still`, runs on.
    LetGo {
        worker: usize,
        still: Duration,
    },
    AllHeld {
        threads: usize,
    },
}

struct Watch {
    held_after: Duration,
    threads: Vec<Seen>,
    all_held: bool,
}

#[derive(Default)]
struct Seen {
    /// What the thread last published, and the look that first saw it.
    last: Option<(Published, Instant)>,
    held: bool,
}

impl Watch {
    fn new(threads: usize, held_after: Duration) -> Self {
        Self {
            held_after,
            threads: (0..threads).map(|_| Seen::default()).collect(),
            all_held: false,
        }
    }

    fn look(&mut self, now: Instant, published: &[Published]) -> Vec<Change> {
        let mut changes = Vec::new();
        let mut newly_held = Vec::new();
        for (worker, (seen, &latest)) in self.threads.iter_mut().zip(published).enumerate() {
            match seen.last {
                Some((last, since)) if last == latest => {
                    let still = now.saturating_duration_since(since);
                    if latest.running() && !seen.held && still >= self.held_after {
                        seen.held = true;
                        newly_held.push((worker, still));
                    }
                }
                last => {
                    if seen.held
                        && let Some((_, since)) = last
                    {
                        changes.push(Change::LetGo {
                            worker,
                            still: now.saturating_duration_since(since),
                        });
                    }
                    *seen = Seen {
                        last: Some((latest, now)),
                        held: false,
                    };
                }
            }
        }
        let threads = self.threads.len();
        let held = self.threads.iter().filter(|seen| seen.held).count();
        changes.extend(newly_held.into_iter().map(|(worker, still)| Change::Held {
            worker,
            still,
            held,
            threads,
        }));
        let all_held = held > 0 && held == threads;
        if all_held && !self.all_held {
            changes.push(Change::AllHeld { threads });
        }
        self.all_held = all_held;
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DELAY: Duration = Duration::from_secs(30);
    const PARKED: Published = Published {
        park_unpark: 3,
        busy: Duration::from_millis(40),
    };
    const STUCK: Published = Published {
        park_unpark: 4,
        busy: Duration::from_millis(70),
    };
    const NOTHING: [Change; 0] = [];

    fn looks() -> (Watch, impl Fn(u64) -> Instant) {
        let start = Instant::now();
        (Watch::new(2, DELAY), move |seconds| {
            start + Duration::from_secs(seconds)
        })
    }

    #[test]
    fn a_thread_that_publishes_nothing_while_it_runs_is_held_once_the_delay_is_past() {
        let (mut watch, at) = looks();

        assert_eq!(watch.look(at(0), &[PARKED, STUCK]), NOTHING);
        assert_eq!(watch.look(at(25), &[PARKED, STUCK]), NOTHING);
        assert_eq!(
            watch.look(at(30), &[PARKED, STUCK]),
            [Change::Held {
                worker: 1,
                still: DELAY,
                held: 1,
                threads: 2
            }]
        );
        assert_eq!(watch.look(at(600), &[PARKED, STUCK]), NOTHING, "said once");
    }

    #[test]
    fn a_parked_thread_and_a_busy_one_that_keeps_publishing_are_never_held() {
        let (mut watch, at) = looks();

        for (look, seconds) in (0..100_u64).zip((0..).step_by(5)) {
            let busy = Published {
                park_unpark: 8,
                busy: Duration::from_millis(look * 4_000),
            };
            assert_eq!(watch.look(at(seconds), &[PARKED, busy]), NOTHING, "{seconds} s");
        }
    }

    #[test]
    fn a_held_thread_that_runs_on_is_let_go() {
        let (mut watch, at) = looks();
        watch.look(at(0), &[PARKED, STUCK]);
        watch.look(at(40), &[PARKED, STUCK]);

        let parked_again = Published {
            park_unpark: 5,
            busy: Duration::from_millis(90),
        };

        assert_eq!(
            watch.look(at(45), &[PARKED, parked_again]),
            [Change::LetGo {
                worker: 1,
                still: Duration::from_secs(45)
            }]
        );
        assert_eq!(watch.look(at(600), &[PARKED, parked_again]), NOTHING);
    }

    #[test]
    fn every_thread_held_is_said_once_until_one_is_let_go() {
        let (mut watch, at) = looks();
        let other = Published {
            park_unpark: 10,
            busy: Duration::from_millis(30),
        };
        watch.look(at(0), &[other, STUCK]);

        let held = |worker| Change::Held {
            worker,
            still: DELAY,
            held: 2,
            threads: 2,
        };
        assert_eq!(
            watch.look(at(30), &[other, STUCK]),
            [held(0), held(1), Change::AllHeld { threads: 2 }]
        );
        assert_eq!(watch.look(at(60), &[other, STUCK]), NOTHING);

        let freed = Published {
            park_unpark: 11,
            busy: Duration::from_millis(35),
        };
        watch.look(at(65), &[freed, STUCK]);
        let held_again = Published {
            park_unpark: 12,
            busy: Duration::from_millis(36),
        };
        watch.look(at(70), &[held_again, STUCK]);
        assert_eq!(
            watch.look(at(100), &[held_again, STUCK]),
            [held(0), Change::AllHeld { threads: 2 }]
        );
    }

    /// Observer 1.0.0 on a real server: once a status channel hung on 2026-12-10, each read of it from
    /// a task held one more worker thread, and when the last one went a day and a half later,
    /// supervision, statistics and the console stopped together without a line in the log.
    #[test]
    fn a_task_that_blocks_its_thread_is_reported_and_so_is_every_thread_held() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let (told, changes) = mpsc::channel();
        let watchdog = Watchdog::start_with(
            runtime.metrics(),
            Timings {
                look_every: Duration::from_millis(20),
                // Well past what a loaded machine keeps a running thread off its processor.
                held_after: Duration::from_secs(1),
            },
            move |change| {
                let _ = told.send(change);
            },
        )
        .unwrap();
        let next = || {
            changes
                .recv_timeout(Duration::from_secs(10))
                .expect("the watchdog said nothing")
        };
        let block = || {
            let (release, blocked) = mpsc::channel::<()>();
            runtime.spawn(async move {
                let _ = blocked.recv();
            });
            release
        };

        let held = |change| match change {
            Change::Held { held, threads, .. } => (held, threads),
            other => panic!("expected a thread held, got {other:?}"),
        };
        let let_go = |change| match change {
            Change::LetGo { worker, .. } => worker,
            other => panic!("expected a thread let go, got {other:?}"),
        };

        let first = block();
        assert_eq!(held(next()), (1, 2));
        let second = block();
        assert_eq!(held(next()), (2, 2));
        assert_eq!(next(), Change::AllHeld { threads: 2 });

        drop((first, second));
        let mut workers = [let_go(next()), let_go(next())];
        workers.sort_unstable();
        assert_eq!(workers, [0, 1]);
        drop(watchdog);
    }
}
