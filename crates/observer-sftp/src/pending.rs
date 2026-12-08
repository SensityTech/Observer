//! Connections that have not logged in yet: capped in all and per client network, so that a flood
//! of handshakes never holds the port for those who log in.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use observer_domain::files::FileSettings;
use tokio_util::sync::CancellationToken;

/// How often a log line says connections were closed over the caps, at most.
const WARN_EVERY: Duration = Duration::from_mins(1);

#[derive(Clone, Default)]
pub(crate) struct Pending(Arc<Mutex<Count>>);

#[derive(Default)]
struct Count {
    total: u32,
    by_network: HashMap<String, u32>,
    /// Closed since the last log line.
    refused: u64,
    warned_at: Option<Instant>,
}

impl Pending {
    fn count(&self) -> std::sync::MutexGuard<'_, Count> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A slot for a connection from `network`, or `None` once the caps are reached.
    pub(crate) fn take(&self, network: String, settings: &FileSettings) -> Option<Slot> {
        let mut count = self.count();
        let here = count.by_network.get(&network).copied().unwrap_or(0);
        if count.total >= settings.max_pending || here >= settings.max_pending_per_network {
            count.refused += 1;
            let now = Instant::now();
            if count
                .warned_at
                .is_none_or(|at| now.duration_since(at) >= WARN_EVERY)
            {
                tracing::warn!(
                    closed = count.refused,
                    max_pending = settings.max_pending,
                    max_pending_per_network = settings.max_pending_per_network,
                    "SFTP closed connections over its caps of connections not logged in yet"
                );
                count.refused = 0;
                count.warned_at = Some(now);
            }
            return None;
        }
        count.total += 1;
        *count.by_network.entry(network.clone()).or_default() += 1;
        Some(Slot {
            pending: self.clone(),
            network,
            logged_in: CancellationToken::new(),
        })
    }

    #[cfg(test)]
    fn total(&self) -> u32 {
        self.count().total
    }
}

/// A connection counted as not logged in until this drops: at its login or at its end.
pub(crate) struct Slot {
    pending: Pending,
    network: String,
    /// Cancelled at the login, so that the login's deadline no longer applies.
    pub(crate) logged_in: CancellationToken,
}

impl Slot {
    pub(crate) fn logged_in(self) {
        self.logged_in.cancel();
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut count = self.pending.count();
        count.total = count.total.saturating_sub(1);
        if let Some(here) = count.by_network.get_mut(&self.network) {
            *here = here.saturating_sub(1);
            if *here == 0 {
                count.by_network.remove(&self.network);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps(total: u32, per_network: u32) -> FileSettings {
        FileSettings {
            max_pending: total,
            max_pending_per_network: per_network,
            ..FileSettings::default()
        }
    }

    #[test]
    fn connections_not_logged_in_are_capped_in_all_and_per_network_until_they_log_in_or_end() {
        let pending = Pending::default();
        let settings = caps(3, 2);
        let first = pending.take("192.0.2.7".to_owned(), &settings).unwrap();
        let second = pending.take("192.0.2.7".to_owned(), &settings).unwrap();
        assert!(
            pending.take("192.0.2.7".to_owned(), &settings).is_none(),
            "its network is full"
        );
        let other = pending.take("198.51.100.1".to_owned(), &settings).unwrap();
        assert!(
            pending.take("203.0.113.9".to_owned(), &settings).is_none(),
            "all are full"
        );

        let token = first.logged_in.clone();
        first.logged_in();
        assert!(token.is_cancelled());
        assert_eq!(pending.total(), 2);
        assert!(pending.take("192.0.2.7".to_owned(), &settings).is_some());
        drop((second, other));
        assert_eq!(pending.total(), 0);
    }
}
