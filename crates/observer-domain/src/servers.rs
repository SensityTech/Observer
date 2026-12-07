//! The game servers one Observer runs: the id that names each in the API's paths and in the store,
//! the name the panel shows, and their order.

use jiff::Timestamp;
use serde::Serialize;
use ts_rs::TS;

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

/// `GET /api/servers`: every server, in the panel's order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ServerList {
    pub servers: Vec<ServerEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServerEntry {
    pub id: String,
    pub name: String,
    /// The version a rename is made from.
    pub version: i64,
    pub created_at: Timestamp,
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
