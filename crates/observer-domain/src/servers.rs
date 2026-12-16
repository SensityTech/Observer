//! The game servers one Observer runs: the id that names each in the API's paths and in the store,
//! the name the panel shows, and their order.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::permissions::Permissions;
use crate::server::ServerState;

/// The first server of every Observer, which keeps everything kept before there could be another.
pub const DEFAULT: &str = "default";

pub const MAX_ID_CHARS: usize = 32;
pub const MAX_NAME_CHARS: usize = 64;

/// Whether `id` can name a server: lowercase letters, digits and hyphens, neither first nor last.
/// It goes as it is in paths and folder names.
pub fn valid_id(id: &str) -> bool {
    (1..=MAX_ID_CHARS).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        && !id.starts_with('-')
        && !id.ends_with('-')
}

/// Whether `name` can be a server's: as it will be shown, without surrounding spaces or control
/// characters.
pub fn valid_name(name: &str) -> bool {
    (1..=MAX_NAME_CHARS).contains(&name.chars().count())
        && name.trim() == name
        && !name.chars().any(char::is_control)
}

/// `GET /api/servers`: every server this Observer runs, in the panel's order, whether it can
/// run more than one, and whether it is a hub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServerList {
    pub servers: Vec<ServerEntry>,
    /// The `servers` feature runs: the owner may add servers.
    pub several: bool,
    /// The `hub` feature runs: the panel reads the hub's nodes, which every account may.
    pub hub: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServerEntry {
    pub id: String,
    pub name: String,
    /// The version a rename is made from.
    pub version: i64,
    #[ts(as = "String")]
    pub created_at: Timestamp,
    /// What its FXServer does; null while its services are not running in this Observer.
    pub state: Option<ServerState>,
    /// What the account that asked holds on it, implications included.
    pub permissions: Permissions,
}

/// `POST /api/settings/servers`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ServerAdd {
    pub id: String,
    pub name: String,
}

/// `PATCH /api/settings/servers/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ServerRename {
    pub name: String,
    /// The version the rename was made from.
    pub version: i64,
}

/// `PUT /api/settings/servers/order`: every server's id, once, in the new order.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ServerOrder {
    pub ids: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_short_lowercase_and_hyphenated_inside() {
        for id in ["default", "a", "los-santos-2", &"a".repeat(MAX_ID_CHARS)] {
            assert!(valid_id(id), "{id}");
        }
        for id in [
            "",
            "Default",
            "-a",
            "a-",
            "a_b",
            "a b",
            "a/b",
            "..",
            "é",
            &"a".repeat(MAX_ID_CHARS + 1),
        ] {
            assert!(!valid_id(id), "{id}");
        }
    }

    #[test]
    fn a_name_is_shown_as_it_is_written() {
        for name in ["Los Santos", "Serveur de test", "É", &"é".repeat(MAX_NAME_CHARS)] {
            assert!(valid_name(name), "{name}");
        }
        for name in [
            "",
            " Los Santos",
            "Los Santos ",
            "a\nb",
            &"a".repeat(MAX_NAME_CHARS + 1),
        ] {
            assert!(!valid_name(name), "{name}");
        }
    }
}
