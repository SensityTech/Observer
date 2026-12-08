//! The SFTP sessions logged in now, for the panel to list and close, with what each moved so far;
//! and the rates that hold their transfers back.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};

use observer_domain::files::{FileSession, Transfer};
use tokio_util::sync::CancellationToken;

/// A cap in bytes per second, shared by whoever holds it. Each transfer takes its bytes and waits
/// as long as the cap asks: none at all while it has room.
#[derive(Debug, Default)]
pub struct Rate {
    /// Bytes per second; 0 for no cap.
    per_second: AtomicU64,
    bucket: Mutex<Bucket>,
}

#[derive(Debug, Default)]
struct Bucket {
    /// May go below zero: the next transfers wait it back.
    room: f64,
    at: Option<Instant>,
}

/// The least a full bucket holds, so that one read or write of the largest size passes at once.
const BURST: f64 = 256.0 * 1024.0;

impl Rate {
    pub fn new(per_second: Option<u64>) -> Self {
        let rate = Self::default();
        rate.set(per_second);
        rate
    }

    pub fn set(&self, per_second: Option<u64>) {
        self.per_second.store(per_second.unwrap_or(0), Ordering::Relaxed);
    }

    pub fn get(&self) -> Option<u64> {
        Some(self.per_second.load(Ordering::Relaxed)).filter(|&rate| rate > 0)
    }

    /// How long `bytes` wait under the cap, counted as taken.
    fn take_at(&self, bytes: u64, now: Instant) -> Duration {
        let Some(rate) = self.get() else {
            return Duration::ZERO;
        };
        #[expect(clippy::cast_precision_loss, reason = "a rate and a transfer far below 2^52")]
        let (rate, bytes) = (rate as f64, bytes as f64);
        let full = rate.max(BURST);
        let mut bucket = self.bucket.lock().unwrap_or_else(PoisonError::into_inner);
        let elapsed = bucket
            .at
            .map_or(full / rate, |at| now.duration_since(at).as_secs_f64());
        bucket.room = (bucket.room + elapsed * rate).min(full) - bytes;
        bucket.at = Some(now);
        if bucket.room >= 0.0 {
            Duration::ZERO
        } else {
            Duration::from_secs_f64(-bucket.room / rate)
        }
    }

    /// Waits until `bytes` fit under the cap; `false` when `until` fired first, so that a closed
    /// session stops at once.
    pub async fn take(&self, bytes: u64, until: &CancellationToken) -> bool {
        let wait = self.take_at(bytes, Instant::now());
        if wait.is_zero() {
            return !until.is_cancelled();
        }
        tokio::select! {
            () = tokio::time::sleep(wait) => true,
            () = until.cancelled() => false,
        }
    }
}

/// What one session moved so far.
#[derive(Debug, Default)]
pub struct Counts {
    read_files: AtomicU64,
    read_bytes: AtomicU64,
    written_files: AtomicU64,
    written_bytes: AtomicU64,
}

impl Counts {
    pub fn opened_to_read(&self) {
        self.read_files.fetch_add(1, Ordering::Relaxed);
    }

    pub fn read(&self, bytes: u64) {
        self.read_bytes.fetch_add(bytes, Ordering::Relaxed);
    }

    pub fn wrote(&self, bytes: u64) {
        self.written_bytes.fetch_add(bytes, Ordering::Relaxed);
    }

    pub fn committed(&self) {
        self.written_files.fetch_add(1, Ordering::Relaxed);
    }

    pub fn read_so_far(&self) -> Transfer {
        Transfer {
            files: self.read_files.load(Ordering::Relaxed),
            bytes: self.read_bytes.load(Ordering::Relaxed),
        }
    }

    pub fn written_so_far(&self) -> Transfer {
        Transfer {
            files: self.written_files.load(Ordering::Relaxed),
            bytes: self.written_bytes.load(Ordering::Relaxed),
        }
    }
}

/// Who a session is, as the panel lists it.
#[derive(Debug, Clone)]
pub struct Opened {
    pub access_id: i64,
    pub login: String,
    pub pipeline: bool,
    pub ip: String,
    pub servers: Vec<String>,
    pub opened_at: jiff::Timestamp,
}

struct Entry {
    opened: Opened,
    counts: Arc<Counts>,
    end: CancellationToken,
}

#[derive(Default)]
struct Inner {
    next: u64,
    sessions: BTreeMap<u64, Entry>,
    /// Each access's rate, shared by its sessions while one of them lives.
    rates: HashMap<i64, Weak<Rate>>,
    /// Each access's rate as last saved here, which outranks the one its sessions read at login.
    saved: HashMap<i64, Option<u64>>,
}

/// The sessions logged in now, in this Observer.
#[derive(Clone, Default)]
pub(crate) struct Registry(Arc<Mutex<Inner>>);

impl Registry {
    fn inner(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn open(&self, opened: Opened, max_rate: Option<u64>) -> LiveSession {
        let mut inner = self.inner();
        inner.next += 1;
        let id = inner.next;
        let rate = if let Some(rate) = inner.rates.get(&opened.access_id).and_then(Weak::upgrade) {
            rate
        } else {
            let max_rate = inner.saved.get(&opened.access_id).copied().unwrap_or(max_rate);
            let rate = Arc::new(Rate::new(max_rate));
            inner.rates.insert(opened.access_id, Arc::downgrade(&rate));
            rate
        };
        inner.rates.retain(|_, rate| rate.strong_count() > 0);
        let counts = Arc::new(Counts::default());
        let end = CancellationToken::new();
        inner.sessions.insert(
            id,
            Entry {
                opened: opened.clone(),
                counts: Arc::clone(&counts),
                end: end.clone(),
            },
        );
        LiveSession {
            id,
            opened,
            counts,
            rate,
            end,
            registry: self.clone(),
        }
    }

    pub(crate) fn list(&self) -> Vec<FileSession> {
        self.inner()
            .sessions
            .iter()
            .map(|(&id, entry)| FileSession {
                id,
                login: entry.opened.login.clone(),
                pipeline: entry.opened.pipeline,
                ip: entry.opened.ip.clone(),
                servers: entry.opened.servers.clone(),
                opened_at: entry.opened.opened_at,
                read: entry.counts.read_so_far(),
                written: entry.counts.written_so_far(),
            })
            .collect()
    }

    /// Asks session `id` to end; what it was, if it was live.
    pub(crate) fn end(&self, id: u64) -> Option<FileSession> {
        let session = self.list().into_iter().find(|session| session.id == id)?;
        self.inner().sessions.get(&id)?.end.cancel();
        Some(session)
    }

    /// Asks every session of `access_id` to end.
    pub(crate) fn end_access(&self, access_id: i64) {
        for entry in self.inner().sessions.values() {
            if entry.opened.access_id == access_id {
                entry.end.cancel();
            }
        }
    }

    pub(crate) fn set_rate(&self, access_id: i64, max_rate: Option<u64>) {
        let mut inner = self.inner();
        inner.saved.insert(access_id, max_rate);
        if let Some(rate) = inner.rates.get(&access_id).and_then(Weak::upgrade) {
            rate.set(max_rate);
        }
    }

    /// Asks every session to end, as the SFTP server stops.
    pub(crate) fn end_all(&self) {
        for entry in self.inner().sessions.values() {
            entry.end.cancel();
        }
    }

    fn close(&self, id: u64) {
        self.inner().sessions.remove(&id);
    }
}

/// A session listed as live until this drops.
pub struct LiveSession {
    pub id: u64,
    pub opened: Opened,
    pub counts: Arc<Counts>,
    /// Its access's own cap, shared with the access's other sessions.
    pub rate: Arc<Rate>,
    /// Cancelled when a manager of file access closes it, or its access is deleted.
    pub end: CancellationToken,
    registry: Registry,
}

impl Drop for LiveSession {
    fn drop(&mut self) {
        self.registry.close(self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rate_lets_a_burst_pass_then_holds_the_rest_back_to_its_pace() {
        let rate = Rate::new(Some(1_000_000));
        let start = Instant::now();
        assert_eq!(
            rate.take_at(1_000_000, start),
            Duration::ZERO,
            "a full second's room"
        );
        let wait = rate.take_at(500_000, start);
        assert_eq!(wait, Duration::from_millis(500));
        let later = rate.take_at(500_000, start + Duration::from_millis(500));
        assert_eq!(
            later,
            Duration::from_millis(500),
            "the debt was paid back, not the new bytes"
        );
    }

    #[tokio::test]
    async fn a_wait_under_the_rate_ends_at_once_when_the_session_is_closed() {
        let rate = Rate::new(Some(1_000));
        let open = CancellationToken::new();
        assert!(rate.take(500, &open).await, "within the burst");
        let closed = CancellationToken::new();
        closed.cancel();
        let started = Instant::now();
        assert!(!rate.take(1_000_000, &closed).await);
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn a_rate_saved_before_any_session_lives_is_the_one_the_next_session_takes() {
        let registry = Registry::default();
        registry.set_rate(1, Some(125_000));
        let session = registry.open(opened(1), None);
        assert_eq!(
            session.rate.get(),
            Some(125_000),
            "not the rate read at its login"
        );
        registry.end_all();
        assert!(session.end.is_cancelled());
    }

    #[test]
    fn no_rate_never_waits_and_a_rate_set_later_applies_to_the_next_transfer() {
        let rate = Rate::new(None);
        let start = Instant::now();
        assert_eq!(rate.take_at(u64::MAX / 2, start), Duration::ZERO);
        rate.set(Some(1_000_000));
        assert_eq!(rate.take_at(1_000_000, start), Duration::ZERO);
        assert!(rate.take_at(1_000_000, start) > Duration::ZERO);
    }

    fn opened(access_id: i64) -> Opened {
        Opened {
            access_id,
            login: "+deploy".to_owned(),
            pipeline: true,
            ip: "192.0.2.7".to_owned(),
            servers: vec!["default".to_owned()],
            opened_at: jiff::Timestamp::UNIX_EPOCH,
        }
    }

    #[test]
    fn sessions_of_one_access_share_its_rate_and_leave_the_list_as_they_drop() {
        let registry = Registry::default();
        let first = registry.open(opened(1), Some(10));
        let second = registry.open(opened(1), Some(99));
        let other = registry.open(opened(2), None);
        assert!(Arc::ptr_eq(&first.rate, &second.rate));
        assert_eq!(second.rate.get(), Some(10), "the access's rate in force");
        registry.set_rate(1, Some(20));
        assert_eq!(first.rate.get(), Some(20));
        assert_eq!(other.rate.get(), None);

        first.counts.opened_to_read();
        first.counts.read(42);
        let listed = registry.list();
        assert_eq!(listed.len(), 3);
        assert_eq!(listed[0].read, Transfer { files: 1, bytes: 42 });

        let ended = registry.end(second.id).unwrap();
        assert_eq!(ended.id, second.id);
        assert!(second.end.is_cancelled());
        assert!(!first.end.is_cancelled());
        registry.end_access(2);
        assert!(other.end.is_cancelled());

        drop(first);
        assert_eq!(registry.list().len(), 2);
        assert!(registry.end(999).is_none());
    }
}
