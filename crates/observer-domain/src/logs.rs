//! The server's log channels: the lines the server's resources write through the bridge, and those
//! Observer writes itself about connections, bans, kicks, messages, the console, the server, the
//! staff and the clothing projects. Lines are kept for a while, followed live, and searched.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::audit::{AuditAction, Outcome};

/// A resource's channel: lowercase letters, digits, `-` and `_`, first a letter or a digit.
pub const MAX_CHANNEL_CHARS: usize = 32;
pub const MAX_TEXT_CHARS: usize = 2000;
pub const MAX_FIELDS: usize = 24;
pub const MAX_FIELD_KEY_CHARS: usize = 64;
pub const MAX_FIELD_VALUE_CHARS: usize = 1024;
pub const MAX_PLAYER_NAME_CHARS: usize = 64;
/// What a player is to a line: `Staff`, `Suspect`, `Buyer`.
pub const MAX_PLAYER_LABEL_CHARS: usize = 32;
pub const MAX_RESOURCE_CHARS: usize = 64;
/// The most private channels the owner names.
pub const MAX_PRIVATE_CHANNELS: usize = 256;
pub const RETENTION_DAYS: [u16; 6] = [7, 14, 30, 90, 180, 365];
/// The most lines one page holds.
pub const MAX_PAGE: u32 = 200;
pub const DEFAULT_PAGE: u32 = 100;
pub const MAX_SEARCH_CHARS: usize = 200;

/// Observer's own channels. Their names hold a `.`, which a resource's channel cannot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObserverChannel {
    /// Players who joined and left.
    Connections,
    /// Bans given, lifted and edited.
    Bans,
    /// Players kicked.
    Kicks,
    /// Announcements and messages to a player.
    Messages,
    /// The commands typed on FXServer's console.
    Console,
    /// Starts, stops, crashes and hangs of FXServer.
    Server,
    /// What the staff did in the panel otherwise.
    Staff,
    /// The clothing projects: changes, builds when the settings write them, deployments, roll
    /// backs, restorations and deletions.
    Clothing,
}

impl ObserverChannel {
    pub const ALL: [Self; 8] = [
        Self::Connections,
        Self::Bans,
        Self::Kicks,
        Self::Messages,
        Self::Console,
        Self::Server,
        Self::Staff,
        Self::Clothing,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Connections => "observer.connections",
            Self::Bans => "observer.bans",
            Self::Kicks => "observer.kicks",
            Self::Messages => "observer.messages",
            Self::Console => "observer.console",
            Self::Server => "observer.server",
            Self::Staff => "observer.staff",
            Self::Clothing => "observer.clothing",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|channel| channel.as_str() == name)
    }

    /// The console's commands and the staff's actions copy what the audit log and the console
    /// show, which have permissions of their own: they are always private.
    pub const fn is_private(self) -> bool {
        matches!(self, Self::Console | Self::Staff)
    }
}

/// Whether a resource may write to `name`.
pub fn is_resource_channel(name: &str) -> bool {
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_lowercase() || first.is_ascii_digit())
        && name.len() <= MAX_CHANNEL_CHARS
        && characters.all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || matches!(character, '-' | '_')
        })
}

/// Whether `name` is a channel at all, Observer's or a resource's.
pub fn is_channel(name: &str) -> bool {
    ObserverChannel::from_name(name).is_some() || is_resource_channel(name)
}

/// What one of Observer's lines says, which the panel puts in words with its fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum LogEvent {
    /// An entry of the audit log; its target and details are the line's fields.
    Audit { action: AuditAction, outcome: Outcome },
    /// A player joined the server.
    Joined,
    /// A player left; `reason` is a field, as FXServer gave it.
    Left,
    /// FXServer answered once started.
    Online,
    /// FXServer exited without being asked; `description` is a field.
    Crashed,
    /// FXServer stopped answering.
    Hung,
}

/// How much a line matters, which the panel says in a word and an icon.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LogLevel {
    #[default]
    Info,
    /// Something went as it should: a purchase made, a mission done.
    Success,
    Warning,
    Error,
}

impl LogLevel {
    pub const ALL: [Self; 4] = [Self::Info, Self::Success, Self::Warning, Self::Error];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|level| level.as_str() == name)
    }

    /// Stored as this number.
    pub const fn index(self) -> u8 {
        self as u8
    }

    pub fn from_index(index: u8) -> Self {
        Self::ALL.get(usize::from(index)).copied().unwrap_or_default()
    }

    /// How serious: a success says no more than an information.
    pub const fn weight(self) -> u8 {
        match self {
            Self::Info | Self::Success => 0,
            Self::Warning => 1,
            Self::Error => 2,
        }
    }

    /// The levels at least as serious as this one, as stored.
    pub fn at_least(self) -> Vec<u8> {
        Self::ALL
            .into_iter()
            .filter(|level| level.weight() >= self.weight())
            .map(Self::index)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LogField {
    pub key: String,
    pub value: String,
}

/// The player a line is about.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogPlayer {
    pub license: Option<String>,
    pub name: Option<String>,
    /// Their server id when the line was written.
    pub server_id: Option<u32>,
    /// Their profile among the players, when Observer knows them.
    pub profile: Option<i64>,
    /// What they are to the line, as the resource wrote it: `Staff`, `Suspect`.
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogLine {
    pub id: i64,
    pub at: Timestamp,
    pub channel: String,
    /// Observer's lines only.
    pub event: Option<LogEvent>,
    /// What a resource wrote; empty on Observer's lines.
    pub text: String,
    pub fields: Vec<LogField>,
    pub level: LogLevel,
    pub player: Option<LogPlayer>,
    /// A second player the line is about: who was killed, whose car was searched.
    pub target: Option<LogPlayer>,
    /// The member of the staff behind one of Observer's lines.
    pub actor: Option<String>,
    /// The resource that wrote the line.
    pub resource: Option<String>,
    /// Seen only with the private channels' permission.
    pub private: bool,
}

/// `GET /api/servers/default/logs`: newest first.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct LogPage {
    pub lines: Vec<LogLine>,
    /// The `before` of the next page, or null on the last one.
    pub next: Option<i64>,
}

/// The query of `GET /api/servers/default/logs`. `channels` is a comma-separated list; `player` a
/// licence, the line's player or its target; `search` words that each start a word of the line;
/// `level` the least serious a line may be; `from` inclusive, `to` exclusive.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct LogQuery {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channels: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<LogLevel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

impl LogQuery {
    /// The channels asked for, each a channel's name; `None` when one is not.
    pub fn channel_list(&self) -> Option<Vec<String>> {
        let Some(channels) = self.channels.as_deref().filter(|channels| !channels.is_empty()) else {
            return Some(Vec::new());
        };
        channels
            .split(',')
            .map(|channel| is_channel(channel).then(|| channel.to_owned()))
            .collect()
    }

    /// The words searched for: each must start a word of the line's text, fields, player or
    /// resource.
    pub fn words(&self) -> Vec<String> {
        self.search
            .as_deref()
            .unwrap_or_default()
            .split(|character: char| !character.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogChannel {
    pub name: String,
    /// One of Observer's own.
    pub observer: bool,
    pub private: bool,
    /// The lines kept.
    pub lines: u64,
    pub last_at: Option<Timestamp>,
}

/// `GET /api/servers/default/logs/channels`: Observer's channels first, then the resources', by
/// name. A caller without the private channels' permission sees none of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LogChannels {
    pub channels: Vec<LogChannel>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct LogsSettings {
    /// How long lines are kept.
    pub retention_days: u16,
    /// The resources' channels only the private channels' permission shows, in name order.
    pub private_channels: Vec<String>,
}

impl Default for LogsSettings {
    fn default() -> Self {
        Self {
            retention_days: 30,
            private_channels: Vec::new(),
        }
    }
}

impl LogsSettings {
    pub fn is_valid(&self) -> bool {
        RETENTION_DAYS.contains(&self.retention_days)
            && self.private_channels.len() <= MAX_PRIVATE_CHANNELS
            && self
                .private_channels
                .iter()
                .all(|channel| is_resource_channel(channel))
            && self.private_channels.is_sorted_by(|a, b| a < b)
    }

    /// Sorted and without repeats, as it is stored.
    #[must_use]
    pub fn normalised(mut self) -> Self {
        self.private_channels.sort();
        self.private_channels.dedup();
        self
    }

    pub fn is_private(&self, channel: &str) -> bool {
        ObserverChannel::from_name(channel).map_or_else(
            || {
                self.private_channels
                    .binary_search_by(|kept| kept.as_str().cmp(channel))
                    .is_ok()
            },
            ObserverChannel::is_private,
        )
    }
}

/// The snapshot of `server.logs` and `server.logs.private`: the newest line, which the page the
/// panel loads reaches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogsLive {
    pub latest_id: Option<i64>,
}

/// The lines written since the last batch, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LogBatch {
    pub lines: Vec<LogLine>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_channels_are_short_lowercase_names_that_never_take_observers() {
        for name in ["bank", "inventory-items", "staff_2", "9lives"] {
            assert!(is_resource_channel(name), "{name}");
        }
        for name in [
            "",
            "Bank",
            "-bank",
            "bank.money",
            "observer.bans",
            "bänk",
            &"a".repeat(33),
        ] {
            assert!(!is_resource_channel(name), "{name}");
        }
        for channel in ObserverChannel::ALL {
            assert!(!is_resource_channel(channel.as_str()));
            assert!(is_channel(channel.as_str()));
            assert_eq!(ObserverChannel::from_name(channel.as_str()), Some(channel));
        }
    }

    #[test]
    fn a_channel_is_private_when_observer_or_the_owner_says_so() {
        let settings = LogsSettings {
            retention_days: 30,
            private_channels: vec!["admin".to_owned(), "money".to_owned()],
        };

        assert!(settings.is_valid());
        assert!(settings.is_private("admin"));
        assert!(settings.is_private("money"));
        assert!(!settings.is_private("bank"));
        assert!(settings.is_private("observer.staff"));
        assert!(settings.is_private("observer.console"));
        assert!(!settings.is_private("observer.bans"));
    }

    #[test]
    fn settings_the_panel_could_not_save_are_refused() {
        let valid = LogsSettings::default();
        assert!(valid.is_valid());
        for invalid in [
            LogsSettings {
                retention_days: 31,
                ..LogsSettings::default()
            },
            LogsSettings {
                private_channels: vec!["observer.bans".to_owned()],
                ..LogsSettings::default()
            },
            LogsSettings {
                private_channels: vec!["b".to_owned(), "a".to_owned()],
                ..LogsSettings::default()
            },
        ] {
            assert!(!invalid.is_valid(), "{invalid:?}");
        }
        let unsorted = LogsSettings {
            private_channels: vec!["b".to_owned(), "a".to_owned(), "b".to_owned()],
            ..LogsSettings::default()
        };
        assert_eq!(unsorted.normalised().private_channels, ["a", "b"]);
    }

    #[test]
    fn a_query_names_known_channels_and_searches_whole_words() {
        let query = LogQuery {
            channels: Some("bank,observer.bans".to_owned()),
            search: Some("  Ada's car-wash 12 ".to_owned()),
            ..LogQuery::default()
        };
        assert_eq!(
            query.channel_list(),
            Some(vec!["bank".to_owned(), "observer.bans".to_owned()])
        );
        assert_eq!(query.words(), ["ada", "s", "car", "wash", "12"]);

        let refused = LogQuery {
            channels: Some("bank,Bank".to_owned()),
            ..LogQuery::default()
        };
        assert_eq!(refused.channel_list(), None);
        assert_eq!(LogQuery::default().channel_list(), Some(Vec::new()));
    }
}
