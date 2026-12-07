//! The sign-ins under way, in memory only: each waits for Discord to send its browser back, then
//! for the panel to collect the session. Both are bound to the browser by a cookie, single use,
//! short-lived and capped, so that a stranger can neither replay one nor fill the memory. A
//! network that starts many only ever makes room among its own: it cannot push others' out.

use std::collections::HashMap;

use jiff::{SignedDuration, Timestamp};

/// How long the user has at Discord's consent page.
pub(crate) const PENDING_FOR: SignedDuration = SignedDuration::from_mins(10);
/// How long the panel has to collect a session once Discord sent the browser back.
pub(crate) const GRANT_FOR: SignedDuration = SignedDuration::from_mins(2);
const MAX_PENDING: usize = 4096;
/// The flows one neighbourhood (a /24, a /48) may have waiting at once.
const MAX_PER_NETWORK: usize = 8;

/// What a sign-in is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Purpose {
    Login,
    /// A signed-in Discord account confirming who it is, then going back to a page of the panel.
    Reauth {
        session_id: i64,
        user_id: i64,
        return_to: String,
    },
}

/// A flow sent to Discord's consent page, by the hash of its `state`.
#[derive(Debug, Clone)]
pub(crate) struct Pending {
    pub verifier: String,
    /// The hash of the browser's cookie.
    pub browser: [u8; 32],
    pub purpose: Purpose,
    pub at: Timestamp,
    /// The neighbourhood the flow was started from.
    pub network: String,
}

/// An account a sign-in may open a session for, by the hash of the grant.
#[derive(Debug, Clone)]
pub(crate) struct Grant {
    pub user_id: i64,
    pub browser: [u8; 32],
    pub at: Timestamp,
}

#[derive(Debug, Default)]
pub(crate) struct Flows {
    pending: HashMap<[u8; 32], Pending>,
    grants: HashMap<[u8; 32], Grant>,
}

impl Flows {
    pub(crate) fn wait(&mut self, state: [u8; 32], pending: Pending) {
        let now = pending.at;
        self.pending.retain(|_, flow| now < flow.at + PENDING_FOR);
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for flow in self.pending.values() {
            *counts.entry(flow.network.as_str()).or_default() += 1;
        }
        let own = counts.get(pending.network.as_str()).copied().unwrap_or(0);
        let most = counts.values().copied().max().unwrap_or(0);
        // The oldest flow of this network when it has its share, else of the fullest ones.
        let crowded = |network: &str| {
            if own >= MAX_PER_NETWORK {
                network == pending.network
            } else {
                self.pending.len() >= MAX_PENDING && counts.get(network) == Some(&most)
            }
        };
        let oldest = self
            .pending
            .iter()
            .filter(|(_, flow)| crowded(&flow.network))
            .min_by_key(|(_, flow)| flow.at)
            .map(|(key, _)| *key);
        if let Some(oldest) = oldest {
            self.pending.remove(&oldest);
        }
        self.pending.insert(state, pending);
    }

    /// The flow of `state`, once, while it lives.
    pub(crate) fn take(&mut self, state: &[u8; 32], now: Timestamp) -> Option<Pending> {
        self.pending
            .remove(state)
            .filter(|flow| now < flow.at + PENDING_FOR)
    }

    pub(crate) fn grant(&mut self, key: [u8; 32], grant: Grant) {
        let now = grant.at;
        self.grants.retain(|_, grant| now < grant.at + GRANT_FOR);
        if self.grants.len() >= MAX_PENDING
            && let Some(oldest) = self
                .grants
                .iter()
                .min_by_key(|(_, grant)| grant.at)
                .map(|(key, _)| *key)
        {
            self.grants.remove(&oldest);
        }
        self.grants.insert(key, grant);
    }

    pub(crate) fn collect(&mut self, key: &[u8; 32], now: Timestamp) -> Option<Grant> {
        self.grants.remove(key).filter(|grant| now < grant.at + GRANT_FOR)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(minutes: i64) -> Timestamp {
        "2026-01-10T08:00:00Z".parse::<Timestamp>().unwrap() + SignedDuration::from_mins(minutes)
    }

    fn pending(minutes: i64) -> Pending {
        from("203.0.113.0/24", minutes)
    }

    fn from(network: &str, minutes: i64) -> Pending {
        Pending {
            verifier: "v".to_owned(),
            browser: [7; 32],
            purpose: Purpose::Login,
            at: at(minutes),
            network: network.to_owned(),
        }
    }

    fn key(index: usize) -> [u8; 32] {
        let mut key = [0; 32];
        key[..8].copy_from_slice(&(index as u64).to_be_bytes());
        key[8] = 1;
        key
    }

    #[test]
    fn a_flow_is_taken_once_and_only_while_it_lives() {
        let mut flows = Flows::default();
        flows.wait([1; 32], pending(0));
        flows.wait([2; 32], pending(0));

        assert!(flows.take(&[1; 32], at(9)).is_some());
        assert!(flows.take(&[1; 32], at(9)).is_none());
        assert!(flows.take(&[2; 32], at(10)).is_none());
    }

    #[test]
    fn the_oldest_flow_makes_room_when_too_many_wait() {
        let mut flows = Flows::default();
        for index in 0..=MAX_PENDING {
            let mut flow = from(&format!("n{}", index / MAX_PER_NETWORK), 0);
            flow.at += SignedDuration::from_millis(i64::try_from(index).unwrap());
            flows.wait(key(index), flow);
        }

        assert_eq!(flows.pending.len(), MAX_PENDING);
        assert!(flows.take(&key(0), at(1)).is_none());
    }

    #[test]
    fn a_network_that_starts_many_flows_only_pushes_out_its_own() {
        let mut flows = Flows::default();
        flows.wait([1; 32], from("198.51.100.0/24", 0));
        for index in 0..100 {
            let mut flow = from("203.0.113.0/24", 0);
            flow.at += SignedDuration::from_millis(i64::try_from(index).unwrap());
            flows.wait(key(index), flow);
        }
        for index in 0..5_000 {
            let mut flow = from(&format!("n{}", index % 600), 0);
            flow.at += SignedDuration::from_millis(i64::try_from(index).unwrap());
            flows.wait(key(index + 100), flow);
        }

        assert!(flows.pending.len() <= MAX_PENDING);
        assert!(flows.take(&[1; 32], at(1)).is_some());
    }

    #[test]
    fn a_grant_is_collected_once_within_two_minutes() {
        let mut flows = Flows::default();
        let grant = |minutes| Grant {
            user_id: 3,
            browser: [7; 32],
            at: at(minutes),
        };
        flows.grant([1; 32], grant(0));
        flows.grant([2; 32], grant(0));

        assert_eq!(flows.collect(&[1; 32], at(1)).unwrap().user_id, 3);
        assert!(flows.collect(&[1; 32], at(1)).is_none());
        assert!(flows.collect(&[2; 32], at(2)).is_none());
    }
}
