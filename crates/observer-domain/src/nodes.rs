//! The nodes and their hub: Observers on other hosts whose servers a hub shows in its own panel.
//! A node opens the link itself and decides what the hub may do; the hub relays its panel's
//! requests and keeps the last of what each node said.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::permissions::Permissions;
use crate::server::ServerState;

pub const MAX_ID_CHARS: usize = crate::servers::MAX_ID_CHARS;
pub const MAX_NAME_CHARS: usize = crate::servers::MAX_NAME_CHARS;
/// How long a pairing string can be used after the hub shows it.
pub const PAIRING_MINUTES: i64 = 30;

/// Whether `id` can name a node: as a server's id, since it goes in the same paths.
pub fn valid_id(id: &str) -> bool {
    crate::servers::valid_id(id)
}

pub fn valid_name(name: &str) -> bool {
    crate::servers::valid_name(name)
}

/// `GET /api/nodes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct NodeList {
    pub nodes: Vec<NodeEntry>,
}

/// A node as its hub knows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NodeEntry {
    pub id: String,
    pub name: String,
    pub state: NodeState,
    /// Online since, offline since it was last seen, or waiting for its pairing since.
    #[ts(as = "Option<String>")]
    pub since: Option<Timestamp>,
    /// The version of Observer it announced when it last connected.
    pub version: Option<String>,
    /// Its servers as it last said, kept while it is offline.
    pub servers: Vec<NodeServer>,
    /// A short fingerprint of its key, once paired.
    pub key: Option<String>,
    /// While a pairing string waits to be used.
    #[ts(as = "Option<String>")]
    pub pairing_expires_at: Option<Timestamp>,
    #[ts(as = "String")]
    pub created_at: Timestamp,
    /// What the account that asked holds on at least one of its servers, implications included;
    /// each server says what it holds there.
    pub permissions: Permissions,
    /// When the hub's owner asked it to run the hub's version, until it does.
    #[ts(as = "Option<String>")]
    pub update_requested_at: Option<Timestamp>,
    /// The hub's version, while the node runs an older one: what asking it to update has it run.
    pub update_to: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NodeState {
    /// A pairing string waits to be used; the node has no key yet.
    Pairing,
    /// The pairing string expired unused; another one can be asked for.
    Expired,
    /// Connected with the hub's own version: what the panel asks goes through.
    Online,
    Offline,
    /// Connected with another version than the hub's: refused until one of them is updated.
    Outdated,
}

/// One server of a node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NodeServer {
    pub id: String,
    pub name: String,
    /// What its FXServer does; null while its services do not run.
    pub state: Option<ServerState>,
    /// What the hub's account that asked holds on it, implications included. What a node says of
    /// it is never read: the hub works it out from its own roles and accounts.
    #[serde(default)]
    pub permissions: Permissions,
}

/// `POST /api/nodes`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct NodeAdd {
    pub id: String,
    pub name: String,
}

/// The pairing string of a node, shown once: the node's owner pastes it into the node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NodePairing {
    pub node: NodeEntry,
    pub pairing: String,
    #[ts(as = "String")]
    pub expires_at: Timestamp,
}

/// `GET /api/settings/node`: this Observer as a node, and the hub it paired with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct NodeLink {
    pub hub: Option<NodeHub>,
    pub settings: NodeSettings,
}

/// The hub a node paired with, and its link to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NodeHub {
    pub url: String,
    /// The id the hub gave this node.
    pub node: String,
    /// A short fingerprint of the hub's key.
    pub hub_key: String,
    /// Whether the hub's certificate is pinned, rather than checked against public authorities.
    pub pinned_certificate: bool,
    #[ts(as = "String")]
    pub paired_at: Timestamp,
    pub link: HubLinkState,
    #[ts(as = "Option<String>")]
    pub since: Option<Timestamp>,
    /// Why the last attempt to connect failed.
    pub error: Option<crate::error::ErrorCode>,
    /// Audit entries the hub has not acknowledged yet.
    pub audit_pending: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HubLinkState {
    Connecting,
    Online,
    Offline,
    /// The hub runs another version: nothing goes through until one of them is updated.
    Outdated,
    /// The hub no longer knows this node's key: it was removed there.
    Revoked,
}

/// What the owner of a node allows its hub, and how its own panel is served.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct NodeSettings {
    /// Whether the hub may use the routes only an owner may, which run code on this host:
    /// launch settings, the host's folders, the tools, the crash dumps. On by default.
    pub host_code: bool,
    /// Whether this Observer's own panel answers loopback peers only, so that the hub is the
    /// way in from elsewhere.
    pub loopback_panel: bool,
}

impl Default for NodeSettings {
    fn default() -> Self {
        Self {
            host_code: true,
            loopback_panel: false,
        }
    }
}

/// `POST /api/settings/node/pair`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct NodePair {
    pub pairing: String,
}

/// One entry of a node's audit log, as the hub keeps it: what the node wrote, whatever actions
/// the hub's own version knows.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NodeAuditEntry {
    /// The copy's place at the hub, which pages go by.
    pub id: i64,
    pub node: String,
    /// The entry's id at the node.
    pub seq: i64,
    #[ts(as = "String")]
    pub at: Timestamp,
    pub actor_kind: String,
    pub actor_id: Option<i64>,
    pub actor_name: Option<String>,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub action: String,
    pub target: Option<String>,
    pub outcome: String,
    #[ts(type = "Record<string, unknown>")]
    pub details: serde_json::Value,
    /// The node's server the entry is about; null for the node's Observer itself.
    pub server: Option<String>,
    #[ts(as = "String")]
    pub received_at: Timestamp,
}

/// `GET /api/audit/nodes`: latest first.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct NodeAuditPage {
    pub entries: Vec<NodeAuditEntry>,
    /// The `before` of the next page, or null on the last one.
    pub next: Option<i64>,
}

/// The query of `GET /api/audit/nodes`. `from` is inclusive, `to` exclusive.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct NodeAuditFilter {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    /// The entries about this server of the node only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<crate::audit::AuditAction>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcome: Option<crate::audit::Outcome>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>")]
    pub from: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>")]
    pub to: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}
