//! The frames that follow the handshake, numbered on each side and multiplexed on one connection:
//! the hub's requests and subscriptions for its users, the node's answers, live messages,
//! inventory and audit log. Never a password, a session, a backup key, a setup link or a private
//! key: the node answers the hub as its own API answers its panel.

use jiff::Timestamp;
use observer_domain::bans::HubBan;
use observer_domain::live::Topic;
use observer_domain::nodes::NodeServer;
use observer_domain::permissions::Permissions;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A body goes in pieces of this many bytes, before base64.
pub const CHUNK_BYTES: usize = 256 * 1024;
/// The most entries of the audit log one frame carries.
pub const AUDIT_BATCH: usize = 200;
/// The most of a hub's bans one frame carries: each may hold 128 identifiers of 128 characters.
pub const BANS_BATCH: usize = 50;

/// A frame with its number: each side counts its own from 1, and the other refuses any other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame<T> {
    pub seq: u64,
    pub message: T,
}

/// The hub's user a request or a subscription acts for, as the hub vouches for them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Who {
    /// The account's id at the hub.
    pub id: i64,
    pub name: String,
    pub owner: bool,
    /// What the account holds on this node's servers, implications included.
    pub permissions: Permissions,
    /// Whether the account entered its password at the hub within the last ten minutes.
    pub reauthenticated: bool,
}

/// From the hub.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ToNode {
    Request(Request),
    /// A piece of a request's body; the last one says so.
    Body {
        id: u64,
        data: String,
        last: bool,
    },
    /// The hub's user went away: the node may stop what it does for the request.
    Cancel {
        id: u64,
    },
    #[serde(rename_all = "camelCase")]
    Subscribe {
        id: u64,
        topic: Topic,
        server: String,
        since: Option<u64>,
        who: Who,
    },
    Unsubscribe {
        id: u64,
    },
    /// The hub kept every entry of the node's audit log up to `seq`.
    AuditAck {
        seq: i64,
    },
    /// A batch of the bans the hub holds on every server, sent whole as the node connects and
    /// again at each change there; the last batch says so, and the node then takes them all.
    Bans {
        bans: Vec<HubBan>,
        last: bool,
    },
}

/// One API request of one of the hub's users, for a route of one of the node's servers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Request {
    pub id: u64,
    pub method: String,
    /// Under `/servers/`, relative to `/api`.
    pub path: String,
    pub query: Option<String>,
    pub content_type: Option<String>,
    /// The whole body when it fits in one piece, base64.
    pub body: Option<String>,
    /// The body follows in `Body` frames.
    pub more: bool,
    /// How long the hub waits for the answer, in milliseconds.
    pub deadline_ms: u64,
    pub who: Who,
}

/// From the node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ToHub {
    Response(Response),
    Body {
        id: u64,
        data: String,
        last: bool,
    },
    /// A message of a subscription, as the node's own websocket would send it to its panel.
    Live {
        sub: u64,
        message: Value,
    },
    /// What the node runs, sent as it connects and at every change.
    Inventory {
        version: String,
        servers: Vec<NodeServer>,
    },
    Audit {
        entries: Vec<AuditCopy>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Response {
    pub id: u64,
    pub status: u16,
    pub content_type: Option<String>,
    pub disposition: Option<String>,
    pub body: Option<String>,
    pub more: bool,
}

/// One entry of the node's audit log, as plain text: the hub keeps what the node wrote, whatever
/// actions its own version knows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuditCopy {
    pub seq: i64,
    pub at: Timestamp,
    pub actor_kind: String,
    pub actor_id: Option<i64>,
    pub actor_name: Option<String>,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub action: String,
    pub target: Option<String>,
    pub outcome: String,
    pub details: Value,
    pub server: Option<String>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_request_reads_back_as_it_was_written() {
        let frame = Frame {
            seq: 3,
            message: ToNode::Request(Request {
                id: 7,
                method: "POST".to_owned(),
                path: "/servers/default/start".to_owned(),
                query: None,
                content_type: Some("application/json".to_owned()),
                body: Some(crate::encode(b"{}")),
                more: false,
                deadline_ms: 60_000,
                who: Who {
                    id: 1,
                    name: "ada".to_owned(),
                    owner: false,
                    permissions: Permissions::SERVER_CONTROL,
                    reauthenticated: false,
                },
            }),
        };

        let text = serde_json::to_string(&frame).unwrap();
        let read: Frame<ToNode> = serde_json::from_str(&text).unwrap();

        assert_eq!(read, frame);
        assert_eq!(
            serde_json::from_str::<Value>(&text).unwrap()["message"]["type"],
            json!("request")
        );
    }

    #[test]
    fn a_frame_with_a_field_it_does_not_know_is_refused() {
        let text = r#"{"seq":1,"message":{"type":"auditAck","seq":4,"password":"x"}}"#;
        assert!(serde_json::from_str::<Frame<ToNode>>(text).is_err());
    }
}
