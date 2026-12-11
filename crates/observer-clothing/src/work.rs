//! The clothing work's share of the processor. A resource holds tens of thousands of files, each
//! waiting on the disk alone, and its textures take a core each to encode: the work goes to a few
//! threads at most, [`Workers`] says how many, and every one of them runs below FXServer, so that
//! a server busy with players keeps the processor it needs.
//!
//! The work runs on a thread [`Workers::spawn`] starts, which holds the workers for [`each`] and
//! [`encode`] below it; elsewhere, as in the tests and the server tools, they take the default.

use std::cell::RefCell;
use std::num::NonZero;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// How long a worker held back waits before it looks again.
const HELD_BACK_POLL: Duration = Duration::from_millis(100);

/// Whether an entry of a folder is a folder, as `Path::is_dir` says, a link followed. The listing
/// already says it for anything but a link: a resource's tens of thousands of files cost no call
/// to the system each.
pub fn is_folder(entry: &std::fs::DirEntry) -> bool {
    match entry.file_type() {
        Ok(kind) if !kind.is_symlink() => kind.is_dir(),
        _ => entry.path().is_dir(),
    }
}

fn processors() -> usize {
    std::thread::available_parallelism().map_or(4, NonZero::get)
}

/// A quarter of the machine's processors, at least one and at most eight.
pub fn default_threads() -> usize {
    (processors() / 4).clamp(1, 8)
}

/// The threads the clothing work of a server takes at once, and the pool its texture encodes run
/// on.
pub struct Workers {
    threads: AtomicUsize,
    pool: Mutex<Option<Arc<rayon::ThreadPool>>>,
    held_back_until: Mutex<Option<Instant>>,
}

thread_local! {
    static CURRENT: RefCell<Option<Arc<Workers>>> = const { RefCell::new(None) };
}

impl Workers {
    /// `threads` at most, never more than the machine's processors; the default when none.
    pub fn new(threads: Option<u32>) -> Arc<Self> {
        let workers = Arc::new(Self {
            threads: AtomicUsize::new(1),
            pool: Mutex::new(None),
            held_back_until: Mutex::new(None),
        });
        workers.set(threads);
        workers
    }

    pub fn set(&self, threads: Option<u32>) {
        let threads = threads.map_or_else(default_threads, |threads| {
            usize::try_from(threads)
                .unwrap_or(usize::MAX)
                .clamp(1, processors())
        });
        self.threads.store(threads, Ordering::Relaxed);
    }

    pub fn threads(&self) -> usize {
        self.threads.load(Ordering::Relaxed)
    }

    /// For a while, one thread works and the others wait: FXServer said it runs late.
    pub fn hold_back(&self, during: Duration) {
        let until = Instant::now() + during;
        let mut held = self
            .held_back_until
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *held = Some(held.map_or(until, |before| before.max(until)));
    }

    pub fn held_back(&self) -> bool {
        self.held_back_until
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some_and(|until| Instant::now() < until)
    }

    /// The pool for the encodes, made again when the number of threads changed.
    fn pool(&self) -> Option<Arc<rayon::ThreadPool>> {
        let threads = self.threads();
        let mut pool = self.pool.lock().unwrap_or_else(PoisonError::into_inner);
        if pool
            .as_ref()
            .is_none_or(|pool| pool.current_num_threads() != threads)
        {
            *pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .thread_name(|index| format!("clothing-encode-{index}"))
                .start_handler(|_| lower())
                .build()
                .ok()
                .map(Arc::new);
        }
        pool.clone()
    }

    /// `work` on a thread of its own, below FXServer and holding these workers; `done` takes what it
    /// gives. A `work` that panics never calls `done`.
    pub fn spawn<R: 'static>(
        self: &Arc<Self>,
        work: impl FnOnce() -> R + Send + 'static,
        done: impl FnOnce(R) + Send + 'static,
    ) -> std::io::Result<()> {
        let workers = Arc::clone(self);
        std::thread::Builder::new()
            .name("clothing".to_owned())
            .spawn(move || {
                lower();
                done(within(&workers, work));
            })
            .map(drop)
    }
}

fn lower() {
    // Work at the normal priority is what this avoids, not a reason to stop.
    let _ = observer_platform::lower_this_thread();
}

fn within<R>(workers: &Arc<Workers>, work: impl FnOnce() -> R) -> R {
    let before = CURRENT.with(|current| current.replace(Some(Arc::clone(workers))));
    let result = work();
    CURRENT.with(|current| current.replace(before));
    result
}

fn current() -> Arc<Workers> {
    static DEFAULT: OnceLock<Arc<Workers>> = OnceLock::new();
    CURRENT
        .with(|current| current.borrow().clone())
        .unwrap_or_else(|| Arc::clone(DEFAULT.get_or_init(|| Workers::new(None))))
}

/// `work` done on every item, on up to [`Workers::threads`] threads, the results in the items'
/// order. While the workers are held back, one thread goes on alone.
pub fn each<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let workers = current();
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<R>>> = Mutex::new((0..items.len()).map(|_| None).collect());
    std::thread::scope(|scope| {
        for index in 0..workers.threads().min(items.len()) {
            let (workers, next, results, work) = (&workers, &next, &results, &work);
            scope.spawn(move || {
                lower();
                within(workers, || {
                    loop {
                        if index > 0 && workers.held_back() && next.load(Ordering::Relaxed) < items.len() {
                            std::thread::sleep(HELD_BACK_POLL);
                            continue;
                        }
                        let at = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(at) else {
                            break;
                        };
                        let result = work(item);
                        if let Ok(mut results) = results.lock() {
                            results[at] = Some(result);
                        }
                    }
                });
            });
        }
    });
    results
        .into_inner()
        .unwrap_or_default()
        .into_iter()
        .flatten()
        .collect()
}

/// `work`, which holds no lock, on the workers' pool: the parallel encodes of `or-io` stay on its
/// threads rather than take every core.
pub fn encode<R: Send>(work: impl FnOnce() -> R + Send) -> R {
    match current().pool() {
        Some(pool) => pool.install(work),
        None => work(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::sync::mpsc;

    #[test]
    fn every_item_is_worked_on_once_and_comes_back_in_its_order() {
        let items: Vec<u32> = (0..1000).collect();
        let doubled = each(&items, |item| item * 2);
        assert_eq!(doubled, items.iter().map(|item| item * 2).collect::<Vec<_>>());
        assert_eq!(each(&[] as &[u32], |item| *item), Vec::<u32>::new());
    }

    /// What `each` and `encode` ran on, from a thread the workers started.
    fn seen(workers: &Arc<Workers>) -> (bool, BTreeSet<String>, BTreeSet<String>) {
        let (sent, received) = mpsc::channel();
        workers
            .spawn(
                || {
                    let items: Vec<u32> = (0..64).collect();
                    let threads: Vec<(String, bool)> = each(&items, |_| {
                        std::thread::sleep(Duration::from_millis(5));
                        let thread = std::thread::current();
                        (
                            format!("{:?}", thread.id()),
                            observer_platform::this_thread_is_lowered().unwrap(),
                        )
                    });
                    let encoders: Vec<(String, bool)> = encode(|| {
                        use rayon::prelude::*;
                        (0..64)
                            .into_par_iter()
                            .map(|_| {
                                std::thread::sleep(Duration::from_millis(5));
                                (
                                    std::thread::current().name().unwrap_or_default().to_owned(),
                                    observer_platform::this_thread_is_lowered().unwrap(),
                                )
                            })
                            .collect()
                    });
                    let lowered = observer_platform::this_thread_is_lowered().unwrap()
                        && threads.iter().chain(&encoders).all(|(_, lowered)| *lowered);
                    let ids = threads.into_iter().map(|(id, _)| id).collect();
                    let names = encoders.into_iter().map(|(name, _)| name).collect();
                    (lowered, ids, names)
                },
                move |seen| sent.send(seen).unwrap(),
            )
            .unwrap();
        received.recv().unwrap()
    }

    #[test]
    fn the_work_takes_no_more_threads_than_set_and_each_runs_below_the_normal_priority() {
        let workers = Workers::new(Some(2));
        let (lowered, threads, encoders) = seen(&workers);
        assert!(lowered);
        assert!(threads.len() <= 2, "{threads:?}");
        assert!(!encoders.is_empty() && encoders.len() <= 2, "{encoders:?}");
        assert!(
            encoders.iter().all(|name| name.starts_with("clothing-encode-")),
            "{encoders:?}"
        );
    }

    #[test]
    fn a_change_of_the_threads_makes_the_encode_pool_again() {
        let workers = Workers::new(Some(1));
        assert_eq!(workers.pool().unwrap().current_num_threads(), 1);
        workers.set(Some(2));
        let (_, threads, _) = seen(&workers);
        assert!(threads.len() <= 2);
        assert_eq!(workers.pool().unwrap().current_num_threads(), 2.min(processors()));
        workers.set(Some(10_000));
        assert_eq!(workers.threads(), processors());
        workers.set(None);
        assert_eq!(workers.threads(), default_threads());
    }

    #[test]
    fn the_default_is_a_quarter_of_the_processors_between_one_and_eight() {
        assert_eq!(default_threads(), (processors() / 4).clamp(1, 8));
        assert!((1..=8).contains(&default_threads()));
    }

    #[test]
    fn held_back_workers_leave_one_thread_at_work() {
        let workers = Workers::new(Some(4));
        workers.hold_back(Duration::from_secs(60));
        assert!(workers.held_back());
        let (sent, received) = mpsc::channel();
        workers
            .spawn(
                || {
                    let items: Vec<u32> = (0..40).collect();
                    each(&items, |_| {
                        std::thread::sleep(Duration::from_millis(2));
                        format!("{:?}", std::thread::current().id())
                    })
                },
                move |threads| sent.send(threads).unwrap(),
            )
            .unwrap();
        let threads: BTreeSet<String> = received.recv().unwrap().into_iter().collect();
        assert_eq!(threads.len(), 1, "{threads:?}");
        workers.hold_back(Duration::ZERO);
        assert!(
            workers.held_back(),
            "a shorter hold leaves the longer one in place"
        );
    }

    #[test]
    fn an_entry_is_a_folder_as_its_path_says_through_a_link() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("stream")).unwrap();
        std::fs::write(root.path().join("jbib.ydd"), b"model").unwrap();
        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(root.path().join("stream"), root.path().join("link"));
        #[cfg(windows)]
        let linked = std::os::windows::fs::symlink_dir(root.path().join("stream"), root.path().join("link"));
        let mut seen: Vec<(String, bool)> = std::fs::read_dir(root.path())
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                assert_eq!(is_folder(&entry), entry.path().is_dir());
                (
                    entry.file_name().to_string_lossy().into_owned(),
                    is_folder(&entry),
                )
            })
            .collect();
        seen.sort();
        let mut expected = vec![("jbib.ydd".to_owned(), false), ("stream".to_owned(), true)];
        // Windows makes a link only in developer mode or for an administrator.
        if linked.is_ok() {
            expected.insert(1, ("link".to_owned(), true));
        }
        assert_eq!(seen, expected);
    }
}
