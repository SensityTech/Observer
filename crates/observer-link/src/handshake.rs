//! What every connection proves before anything else goes through. The node opens with a nonce;
//! the hub answers with its own, a connection id and its signature; the node signs in turn. Each
//! signs both nonces, the connection id and what the connection is for, under a label of its own
//! side, so that no signature serves twice: not on another connection, not from the other side.
//! No password and no bearer token ever cross.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::keys::{Identity, PublicKey};
use crate::{decode, encode};

/// How long each side waits for the other's next handshake frame.
pub const LIMIT: Duration = Duration::from_secs(10);

/// The node's first frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Opening {
    /// Uses a pairing string: its code, and the key the node will prove itself with from now on.
    #[serde(rename_all = "camelCase")]
    Pair {
        code: String,
        node_key: String,
        nonce: String,
        version: String,
    },
    /// Connects a paired node, under the id its hub gave it.
    #[serde(rename_all = "camelCase")]
    Hello {
        node: String,
        nonce: String,
        version: String,
    },
}

/// The hub's answer to the opening.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Challenge {
    #[serde(rename_all = "camelCase")]
    Challenge {
        connection: String,
        nonce: String,
        signature: String,
        version: String,
    },
    Refused {
        reason: Refusal,
    },
}

/// The node's signature, its third frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proof {
    pub signature: String,
}

/// The hub's last handshake frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Outcome {
    /// Paired, or connected: what follows is numbered frames.
    Welcome {
        node: String,
    },
    Refused {
        reason: Refusal,
    },
}

/// Why a hub turned a node away. A refusal says no more than the node needs to show its owner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Refusal {
    /// The code expired, was used already, or never was.
    Pairing,
    /// No node of that id with a key: never paired, or removed since.
    Unknown,
    /// The signature did not prove the key the hub pinned.
    Signature,
    /// The hub runs another version. `update` names the hub's account that asked the node to run
    /// the hub's version, when one did.
    Version {
        expected: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        update: Option<String>,
    },
    /// The node is connected already, on another connection.
    Connected,
    /// The hub is stopping, or does not take nodes now.
    Unavailable,
}

/// What a connection is for, which each signature names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Pair,
    Connect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Hub,
    Node,
}

/// The two nonces and the connection id one handshake signs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exchange {
    pub purpose: Purpose,
    pub connection: [u8; 16],
    pub node_nonce: [u8; 32],
    pub hub_nonce: [u8; 32],
}

impl Exchange {
    /// What `side` signs: the protocol, the purpose, the side, the connection, `subject` (the
    /// node's id, or the pairing code's hash and the node's key), then both nonces.
    pub fn transcript(&self, side: Side, subject: &[u8]) -> Vec<u8> {
        let purpose: &[u8] = match self.purpose {
            Purpose::Pair => b"pair",
            Purpose::Connect => b"connect",
        };
        let side: &[u8] = match side {
            Side::Hub => b"hub",
            Side::Node => b"node",
        };
        let length = u32::try_from(subject.len()).unwrap_or(u32::MAX);
        let mut transcript = Vec::with_capacity(160 + subject.len());
        for part in [crate::PROTOCOL.as_bytes(), purpose, side] {
            transcript.extend_from_slice(part);
            transcript.push(0);
        }
        transcript.extend_from_slice(&self.connection);
        transcript.extend_from_slice(&length.to_be_bytes());
        transcript.extend_from_slice(subject);
        transcript.extend_from_slice(&self.node_nonce);
        transcript.extend_from_slice(&self.hub_nonce);
        transcript
    }

    pub fn sign(&self, identity: &Identity, side: Side, subject: &[u8]) -> String {
        encode(&identity.sign(&self.transcript(side, subject)))
    }

    pub fn verifies(&self, key: &PublicKey, side: Side, subject: &[u8], signature: &str) -> bool {
        decode::<64>(signature)
            .is_some_and(|signature| key.verifies(&self.transcript(side, subject), &signature))
    }
}

/// What a pairing's signatures name: the code's hash, then the node's key.
pub fn pairing_subject(code_hash: &[u8; 32], node_key: &PublicKey) -> Vec<u8> {
    let mut subject = code_hash.to_vec();
    subject.extend_from_slice(&node_key.bytes());
    subject
}

pub fn nonce() -> Result<[u8; 32], crate::LinkError> {
    crate::random()
}

pub fn connection_id() -> Result<[u8; 16], crate::LinkError> {
    crate::random()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exchange() -> Exchange {
        Exchange {
            purpose: Purpose::Connect,
            connection: [1; 16],
            node_nonce: [2; 32],
            hub_nonce: [3; 32],
        }
    }

    #[test]
    fn a_signature_proves_its_side_s_key_over_this_exchange() {
        let node = Identity::generate().unwrap();
        let signature = exchange().sign(&node, Side::Node, b"paris");

        assert!(exchange().verifies(&node.public(), Side::Node, b"paris", &signature));
    }

    #[test]
    fn a_signature_never_serves_for_the_other_side_another_node_or_another_purpose() {
        let node = Identity::generate().unwrap();
        let signature = exchange().sign(&node, Side::Node, b"paris");

        assert!(!exchange().verifies(&node.public(), Side::Hub, b"paris", &signature));
        assert!(!exchange().verifies(&node.public(), Side::Node, b"lyon", &signature));
        let pairing = Exchange {
            purpose: Purpose::Pair,
            ..exchange()
        };
        assert!(!pairing.verifies(&node.public(), Side::Node, b"paris", &signature));
    }

    #[test]
    fn a_signature_replayed_with_a_fresh_nonce_or_connection_fails() {
        let node = Identity::generate().unwrap();
        let signature = exchange().sign(&node, Side::Node, b"paris");

        let fresh_nonce = Exchange {
            hub_nonce: [4; 32],
            ..exchange()
        };
        let fresh_connection = Exchange {
            connection: [5; 16],
            ..exchange()
        };
        assert!(!fresh_nonce.verifies(&node.public(), Side::Node, b"paris", &signature));
        assert!(!fresh_connection.verifies(&node.public(), Side::Node, b"paris", &signature));
    }

    #[test]
    fn a_signature_that_is_not_one_is_refused() {
        let node = Identity::generate().unwrap();
        assert!(!exchange().verifies(&node.public(), Side::Node, b"paris", "AAAA"));
        assert!(!exchange().verifies(&node.public(), Side::Node, b"paris", &encode(&[0; 64])));
    }
}
