//! Connections that have not logged in yet: capped in all and per client network, so that a flood
//! of handshakes never holds the port for those who log in. A full port makes room for a newcomer
//! by closing the oldest connection of the network that holds the most: whoever fills it first
//! never keeps it.

use std::collections::{BTreeMap, HashMap};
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
    next: u64,
    /// Oldest first.
    held: BTreeMap<u64, Held>,
    /// Closed since the last log line: refused as they came, or to make room.
    refused: u64,
    evicted: u64,
    warned_at: Option<Instant>,
}

struct Held {
    network: String,
    evicted: CancellationToken,
}

impl Count {
    fn of(&self, network: &str) -> usize {
        self.held.values().filter(|held| held.network == network).count()
    }

    /// Closes the oldest connection of the network that holds the most.
    fn make_room(&mut self) {
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for held in self.held.values() {
            *counts.entry(held.network.as_str()).or_default() += 1;
        }
        let most = counts.values().copied().max().unwrap_or(0);
        let oldest = self
            .held
            .iter()
            .find(|(_, held)| counts.get(held.network.as_str()) == Some(&most))
            .map(|(&id, _)| id);
        if let Some(held) = oldest.and_then(|id| self.held.remove(&id)) {
            held.evicted.cancel();
            self.evicted += 1;
        }
    }

    fn warn(&mut self, settings: &FileSettings) {
        let now = Instant::now();
        if self
            .warned_at
            .is_some_and(|at| now.duration_since(at) < WARN_EVERY)
        {
            return;
        }
        tracing::warn!(
            refused = self.refused,
            closed_for_room = self.evicted,
            max_pending = settings.max_pending,
            max_pending_per_network = settings.max_pending_per_network,
            "SFTP closed connections over its caps of connections not logged in yet"
        );
        self.refused = 0;
        self.evicted = 0;
        self.warned_at = Some(now);
    }
}

impl Pending {
    fn count(&self) -> std::sync::MutexGuard<'_, Count> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A slot for a connection from `network`, or `None` once its network holds its share. A full
    /// port closes another network's connection to make room.
    pub(crate) fn take(&self, network: String, settings: &FileSettings) -> Option<Slot> {
        let mut count = self.count();
        if count.of(&network) >= settings.max_pending_per_network as usize {
            count.refused += 1;
            count.warn(settings);
            return None;
        }
        if count.held.len() >= settings.max_pending as usize {
            count.make_room();
            count.warn(settings);
        }
        count.next += 1;
        let id = count.next;
        let evicted = CancellationToken::new();
        count.held.insert(
            id,
            Held {
                network,
                evicted: evicted.clone(),
            },
        );
        Some(Slot {
            pending: self.clone(),
            id,
            logged_in: CancellationToken::new(),
            handshaken: CancellationToken::new(),
            evicted,
        })
    }

    #[cfg(test)]
    fn total(&self) -> usize {
        self.count().held.len()
    }
}

/// A connection counted as not logged in until this drops: at its login or at its end.
pub(crate) struct Slot {
    pending: Pending,
    id: u64,
    /// Cancelled at the login, so that the login's deadline no longer applies.
    pub(crate) logged_in: CancellationToken,
    /// Cancelled once the key exchange is done and the client asks to log in.
    pub(crate) handshaken: CancellationToken,
    /// Cancelled when the connection is closed to make room for another network's.
    pub(crate) evicted: CancellationToken,
}

impl Slot {
    pub(crate) fn logged_in(self) {
        self.logged_in.cancel();
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.pending.count().held.remove(&self.id);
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
    fn connections_not_logged_in_are_capped_per_network_until_they_log_in_or_end() {
        let pending = Pending::default();
        let settings = caps(3, 2);
        let first = pending.take("192.0.2.7".to_owned(), &settings).unwrap();
        let second = pending.take("192.0.2.7".to_owned(), &settings).unwrap();
        assert!(
            pending.take("192.0.2.7".to_owned(), &settings).is_none(),
            "its network is full"
        );

        let token = first.logged_in.clone();
        first.logged_in();
        assert!(token.is_cancelled());
        assert_eq!(pending.total(), 1);
        assert!(pending.take("192.0.2.7".to_owned(), &settings).is_some());
        drop(second);
        assert_eq!(pending.total(), 0);
    }

    #[test]
    fn a_full_port_closes_the_oldest_connection_of_the_network_holding_the_most_for_a_newcomer() {
        let pending = Pending::default();
        let settings = caps(3, 2);
        let flood_first = pending.take("192.0.2.7".to_owned(), &settings).unwrap();
        let flood_second = pending.take("192.0.2.7".to_owned(), &settings).unwrap();
        let other = pending.take("198.51.100.1".to_owned(), &settings).unwrap();

        let owner = pending.take("203.0.113.9".to_owned(), &settings);

        assert!(owner.is_some(), "a full port keeps no newcomer out");
        assert!(flood_first.evicted.is_cancelled());
        assert!(!flood_second.evicted.is_cancelled());
        assert!(!other.evicted.is_cancelled());
        assert_eq!(pending.total(), 3);
        drop(flood_first);
        assert_eq!(pending.total(), 3, "a closed connection is not counted twice");
    }
}
