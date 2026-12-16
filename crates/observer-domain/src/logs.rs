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
pub const RETENTION_DAYS: [u16; 8] = [3, 7, 14, 30, 90, 180, 365, 730];
/// The most channels with settings of their own.
pub const MAX_CHANNEL_SETTINGS: usize = 256;
/// The most roles one channel names.
pub const MAX_CHANNEL_ROLES: usize = 32;
pub const MAX_ALERT_RULES: usize = 50;
/// The most lines one export holds, the newest.
pub const MAX_EXPORT_LINES: usize = 100_000;
/// The most searches one account keeps.
pub const MAX_SAVED_SEARCHES: usize = 50;
pub const MAX_SAVED_SEARCH_NAME_CHARS: usize = 64;
/// The longest licence a filter names.
const MAX_LICENSE_CHARS: usize = 128;
pub const MAX_RULE_NAME_CHARS: usize = 64;
/// The most channels one rule watches.
pub const MAX_RULE_CHANNELS: usize = 32;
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
    #[ts(as = "String")]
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
        search_words(self.search.as_deref().unwrap_or_default())
    }
}

/// The words of a search, each to start a word of a line, lowercase.
pub fn search_words(search: &str) -> Vec<String> {
    search
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// What an export of the log channels is written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum LogExportFormat {
    /// One row per line, the fields as JSON in their cell.
    Csv,
    /// One line of JSON per line, as the API gives it.
    Jsonl,
}

/// The query of `GET /api/servers/default/logs/export`: the page's filter and the file's format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct LogExportQuery {
    pub format: LogExportFormat,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channels: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<LogLevel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>")]
    pub from: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>")]
    pub to: Option<Timestamp>,
}

impl LogExportQuery {
    /// The page's filter it exports, from its newest line.
    pub fn filter(&self) -> LogQuery {
        LogQuery {
            channels: self.channels.clone(),
            player: self.player.clone(),
            search: self.search.clone(),
            level: self.level,
            from: self.from,
            to: self.to,
            before: None,
            limit: None,
        }
    }
}

/// A period of the Logs page but its default, the last day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum LogPeriod {
    Hour,
    Week,
    /// Between `since` and `until`.
    Custom,
}

/// What the Logs page shows, as its address holds it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct LogView {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    /// A licence.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<LogLevel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period: Option<LogPeriod>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>")]
    pub since: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>")]
    pub until: Option<Timestamp>,
}

impl LogView {
    pub fn is_valid(&self) -> bool {
        let custom = self.period == Some(LogPeriod::Custom);
        self.channel.as_deref().is_none_or(is_channel)
            && self.player.as_deref().is_none_or(|player| {
                player.starts_with("license:") && player.chars().count() <= MAX_LICENSE_CHARS
            })
            && self
                .search
                .as_deref()
                .is_none_or(|search| search.chars().count() <= MAX_SEARCH_CHARS)
            && (custom || (self.since.is_none() && self.until.is_none()))
    }
}

/// `POST /api/servers/default/logs/searches` and `PUT …/searches/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct SaveLogSearch {
    pub name: String,
    pub view: LogView,
    /// Everyone who reads the log channels sees it, each with the lines they read.
    pub shared: bool,
}

impl SaveLogSearch {
    pub fn is_valid(&self) -> bool {
        let name = self.name.trim();
        !name.is_empty()
            && name.chars().count() <= MAX_SAVED_SEARCH_NAME_CHARS
            && !name.chars().any(char::is_control)
            && self.view.is_valid()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogSearch {
    pub id: i64,
    pub name: String,
    pub view: LogView,
    pub shared: bool,
    /// The account that kept it.
    pub by: String,
    /// The caller's own, which they change and delete.
    pub mine: bool,
    #[ts(as = "String")]
    pub created_at: Timestamp,
}

/// `GET /api/servers/default/logs/searches`: the caller's own, then those others share, by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LogSearches {
    pub searches: Vec<LogSearch>,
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
    #[ts(as = "Option<String>")]
    pub last_at: Option<Timestamp>,
}

/// `GET /api/servers/default/logs/channels`: Observer's channels first, then the resources', by
/// name. A caller without the private channels' permission sees none of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LogChannels {
    pub channels: Vec<LogChannel>,
}

/// What one channel keeps apart from the others: who reads it and how long its lines stay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct LogChannelSettings {
    /// One of Observer's channels or a resource's.
    pub name: String,
    /// Days its lines are kept; null for the default.
    pub retention_days: Option<u16>,
    /// Only the accounts holding one of these roles read it, and the owner; empty for everyone who
    /// reads the log channels. In id order.
    pub roles: Vec<i64>,
}

impl LogChannelSettings {
    fn is_valid(&self) -> bool {
        is_channel(&self.name)
            && self
                .retention_days
                .is_none_or(|days| RETENTION_DAYS.contains(&days))
            && self.roles.len() <= MAX_CHANNEL_ROLES
            && self.roles.iter().all(|&role| role > 0)
            && self.roles.is_sorted_by(|a, b| a < b)
    }

    /// Whether it says nothing the defaults do not.
    fn is_default(&self) -> bool {
        self.retention_days.is_none() && self.roles.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct LogsSettings {
    /// How long lines are kept, but in the channels that say otherwise.
    pub retention_days: u16,
    /// The resources' channels only the private channels' permission shows, in name order.
    pub private_channels: Vec<String>,
    /// The channels with settings of their own, in name order.
    #[serde(default)]
    pub channels: Vec<LogChannelSettings>,
    /// In id order.
    #[serde(default)]
    pub alerts: Vec<LogAlertRule>,
}

impl Default for LogsSettings {
    fn default() -> Self {
        Self {
            retention_days: 30,
            private_channels: Vec::new(),
            channels: Vec::new(),
            alerts: Vec::new(),
        }
    }
}

/// A rule that reads each line as it is written, and raises an alert for each it matches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct LogAlertRule {
    /// Its own among the rules, from 1: the panel gives the next one.
    pub id: u32,
    pub name: String,
    pub enabled: bool,
    /// The channels it reads, in name order; empty for every channel.
    pub channels: Vec<String>,
    /// Words that each start a word of the line, as the Logs page searches; empty for any.
    pub search: String,
    /// The least serious a line it matches may be; null for any.
    pub level: Option<LogLevel>,
    /// Tells the staff who read the line, in their panel.
    pub notify: bool,
    /// Notes the lines it matches on the Findings page, by rule and resource.
    pub finding: bool,
}

impl LogAlertRule {
    fn is_valid(&self) -> bool {
        let named = self.name.trim() == self.name
            && !self.name.is_empty()
            && self.name.chars().count() <= MAX_RULE_NAME_CHARS
            && !self.name.chars().any(char::is_control);
        // A rule that would match every line floods the panel: it narrows to something.
        let narrows = !self.channels.is_empty()
            || !self.words().is_empty()
            || self.level.is_some_and(|level| level.weight() > 0);
        self.id > 0
            && named
            && self.channels.len() <= MAX_RULE_CHANNELS
            && self.channels.iter().all(|channel| is_channel(channel))
            && self.channels.is_sorted_by(|a, b| a < b)
            && self.search.chars().count() <= MAX_SEARCH_CHARS
            && (self.notify || self.finding)
            && narrows
    }

    pub fn words(&self) -> Vec<String> {
        search_words(&self.search)
    }

    /// Whether a line of `channel` at `level` can match, before its words are read.
    pub fn may_match(&self, channel: &str, level: LogLevel) -> bool {
        self.enabled
            && (self.channels.is_empty()
                || self
                    .channels
                    .binary_search_by(|kept| kept.as_str().cmp(channel))
                    .is_ok())
            && self.level.is_none_or(|least| level.weight() >= least.weight())
    }
}

/// What a rule matched in one batch of lines that a reader may see: the newest, and how many.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogAlert {
    pub rule: u32,
    pub name: String,
    /// The rule's search and level, which the Logs page opens with.
    pub search: String,
    pub level: Option<LogLevel>,
    pub count: u32,
    pub line: LogLine,
}

/// `server.logs.alerts`: the alerts raised as lines came, oldest first. Its snapshot holds none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LogAlerts {
    pub alerts: Vec<LogAlert>,
}

/// Who reads lines: the owner reads them all; anyone else what their permissions and roles open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogReader {
    pub owner: bool,
    /// Holds the private channels' permission.
    pub private: bool,
    /// The roles held, by hand or through Discord, in id order.
    pub roles: Vec<i64>,
}

impl LogReader {
    pub const OWNER: Self = Self {
        owner: true,
        private: true,
        roles: Vec::new(),
    };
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
            && self.channels.len() <= MAX_CHANNEL_SETTINGS
            && self.channels.iter().all(LogChannelSettings::is_valid)
            && self.channels.is_sorted_by(|a, b| a.name < b.name)
            && self.alerts.len() <= MAX_ALERT_RULES
            && self.alerts.iter().all(LogAlertRule::is_valid)
            && self.alerts.is_sorted_by(|a, b| a.id < b.id)
    }

    /// Sorted and without repeats, as it is stored; a channel that says nothing of its own is left
    /// out.
    #[must_use]
    pub fn normalised(mut self) -> Self {
        self.private_channels.sort();
        self.private_channels.dedup();
        for channel in &mut self.channels {
            channel.roles.sort_unstable();
            channel.roles.dedup();
        }
        self.channels.retain(|channel| !channel.is_default());
        self.channels.sort_by(|a, b| a.name.cmp(&b.name));
        self.channels.dedup_by(|a, b| a.name == b.name);
        for rule in &mut self.alerts {
            rule.name = rule.name.trim().to_owned();
            rule.channels.sort();
            rule.channels.dedup();
        }
        self.alerts.sort_by_key(|rule| rule.id);
        self
    }

    /// The settings of `channel`, if it has its own.
    pub fn channel(&self, channel: &str) -> Option<&LogChannelSettings> {
        self.channels
            .binary_search_by(|kept| kept.name.as_str().cmp(channel))
            .ok()
            .map(|index| &self.channels[index])
    }

    /// Days the lines of `channel` are kept.
    pub fn retention_of(&self, channel: &str) -> u16 {
        self.channel(channel)
            .and_then(|settings| settings.retention_days)
            .unwrap_or(self.retention_days)
    }

    /// Whether `reader` reads `channel`'s lines, those a resource made private aside.
    pub fn opens(&self, reader: &LogReader, channel: &str) -> bool {
        if reader.owner {
            return true;
        }
        if self.is_private(channel) && !reader.private {
            return false;
        }
        self.channel(channel).is_none_or(|settings| {
            settings.roles.is_empty()
                || settings
                    .roles
                    .iter()
                    .any(|role| reader.roles.binary_search(role).is_ok())
        })
    }

    /// Whether `reader` reads a line of `channel`, `private` when its resource made it so.
    pub fn reads(&self, reader: &LogReader, channel: &str, private: bool) -> bool {
        (!private || reader.private) && self.opens(reader, channel)
    }

    /// The channels `reader` does not open, of those the settings or Observer close: every other
    /// channel is open to whoever reads the log channels.
    pub fn closed_to(&self, reader: &LogReader) -> Vec<String> {
        let mut closed: Vec<String> = ObserverChannel::ALL
            .into_iter()
            .map(|channel| channel.as_str().to_owned())
            .chain(self.private_channels.iter().cloned())
            .chain(self.channels.iter().map(|channel| channel.name.clone()))
            .filter(|channel| !self.opens(reader, channel))
            .collect();
        closed.sort();
        closed.dedup();
        closed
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

/// A role, as the channels' settings name it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LogRole {
    pub id: i64,
    pub name: String,
}

/// `GET /api/servers/default/logs/settings`: the settings, and every role they can name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LogsSettingsView {
    pub settings: LogsSettings,
    /// By name.
    pub roles: Vec<LogRole>,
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
            private_channels: vec!["admin".to_owned(), "money".to_owned()],
            ..LogsSettings::default()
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

    fn channel(name: &str, retention_days: Option<u16>, roles: &[i64]) -> LogChannelSettings {
        LogChannelSettings {
            name: name.to_owned(),
            retention_days,
            roles: roles.to_vec(),
        }
    }

    #[test]
    fn a_channels_own_settings_are_kept_sorted_and_only_when_they_say_something() {
        let settings = LogsSettings {
            channels: vec![
                channel("bank", Some(365), &[3, 1, 3]),
                channel("anticheat", None, &[2]),
                channel("chat", None, &[]),
                channel("bank", Some(7), &[]),
            ],
            ..LogsSettings::default()
        }
        .normalised();

        assert_eq!(
            settings.channels,
            [
                channel("anticheat", None, &[2]),
                channel("bank", Some(365), &[1, 3])
            ]
        );
        assert!(settings.is_valid());
        assert_eq!(settings.retention_of("bank"), 365);
        assert_eq!(settings.retention_of("chat"), 30);

        for invalid in [
            channel("bank", Some(31), &[]),
            channel("Bank", Some(7), &[]),
            channel("bank", None, &[0]),
            channel("bank", None, &[2, 1]),
        ] {
            let settings = LogsSettings {
                channels: vec![invalid.clone()],
                ..LogsSettings::default()
            };
            assert!(!settings.is_valid(), "{invalid:?}");
        }
        assert!(
            LogsSettings {
                channels: vec![channel("observer.bans", Some(730), &[])],
                ..LogsSettings::default()
            }
            .is_valid()
        );
    }

    #[test]
    fn a_channel_given_roles_opens_to_their_holders_and_the_owner_alone() {
        let settings = LogsSettings {
            private_channels: vec!["money".to_owned()],
            channels: vec![
                channel("anticheat", None, &[2, 5]),
                channel("money", None, &[5]),
                channel("observer.connections", None, &[9]),
            ],
            ..LogsSettings::default()
        };
        let staff = LogReader {
            owner: false,
            private: false,
            roles: vec![1, 2],
        };
        let admin = LogReader {
            owner: false,
            private: true,
            roles: vec![5],
        };

        assert!(settings.opens(&staff, "anticheat"));
        assert!(settings.opens(&staff, "bank"));
        assert!(!settings.opens(&staff, "money"), "private");
        assert!(!settings.opens(&staff, "observer.staff"), "private");
        assert!(!settings.opens(&staff, "observer.connections"), "role 9 only");
        assert!(settings.opens(&admin, "money"));
        assert!(!settings.opens(&admin, "observer.connections"));
        assert!(settings.opens(&LogReader::OWNER, "observer.connections"));

        assert!(!settings.reads(&staff, "bank", true));
        assert!(settings.reads(&admin, "bank", true));

        assert_eq!(
            settings.closed_to(&staff),
            [
                "money",
                "observer.connections",
                "observer.console",
                "observer.staff"
            ]
        );
        assert_eq!(settings.closed_to(&admin), ["observer.connections"]);
        assert_eq!(settings.closed_to(&LogReader::OWNER), Vec::<String>::new());
    }

    fn rule(id: u32, channels: &[&str], search: &str, level: Option<LogLevel>) -> LogAlertRule {
        LogAlertRule {
            id,
            name: format!("Rule {id}"),
            enabled: true,
            channels: channels.iter().map(|&channel| channel.to_owned()).collect(),
            search: search.to_owned(),
            level,
            notify: true,
            finding: false,
        }
    }

    #[test]
    fn an_alert_rule_narrows_to_something_and_reads_channels_and_levels_first() {
        let anticheat = rule(1, &["anticheat"], "", None);
        let errors = rule(2, &[], "", Some(LogLevel::Error));
        let aimbot = rule(3, &[], "aim bot", Some(LogLevel::Warning));

        assert!(anticheat.may_match("anticheat", LogLevel::Info));
        assert!(!anticheat.may_match("bank", LogLevel::Error));
        assert!(errors.may_match("bank", LogLevel::Error));
        assert!(!errors.may_match("bank", LogLevel::Warning));
        assert!(aimbot.may_match("bank", LogLevel::Error));
        assert!(!aimbot.may_match("bank", LogLevel::Success));
        assert_eq!(aimbot.words(), ["aim", "bot"]);
        assert!(
            !LogAlertRule {
                enabled: false,
                ..anticheat.clone()
            }
            .may_match("anticheat", LogLevel::Info)
        );

        let settings = LogsSettings {
            alerts: vec![errors.clone(), anticheat.clone(), aimbot.clone()],
            ..LogsSettings::default()
        }
        .normalised();
        assert!(settings.is_valid());
        assert_eq!(settings.alerts[0].id, 1);

        for invalid in [
            rule(0, &["anticheat"], "", None),
            rule(4, &[], "", None),
            rule(4, &[], "", Some(LogLevel::Success)),
            rule(4, &["Bank"], "", None),
            LogAlertRule {
                name: " Spaced ".to_owned(),
                ..anticheat.clone()
            },
            LogAlertRule {
                notify: false,
                ..anticheat.clone()
            },
        ] {
            let settings = LogsSettings {
                alerts: vec![invalid.clone()],
                ..LogsSettings::default()
            };
            assert!(!settings.is_valid(), "{invalid:?}");
        }
        let repeated = LogsSettings {
            alerts: vec![anticheat.clone(), anticheat],
            ..LogsSettings::default()
        };
        assert!(!repeated.is_valid(), "two rules under one id");
    }

    #[test]
    fn a_saved_search_holds_the_pages_filters_and_a_name() {
        let view = LogView {
            channel: Some("anticheat".to_owned()),
            player: Some("license:abc".to_owned()),
            search: Some("aimbot".to_owned()),
            level: Some(LogLevel::Warning),
            period: Some(LogPeriod::Week),
            ..LogView::default()
        };
        let saved = SaveLogSearch {
            name: "  Aimbots this week ".to_owned(),
            view: view.clone(),
            shared: true,
        };
        assert!(saved.is_valid());
        for invalid in [
            SaveLogSearch {
                name: "   ".to_owned(),
                ..saved.clone()
            },
            SaveLogSearch {
                view: LogView {
                    channel: Some("Bank".to_owned()),
                    ..view.clone()
                },
                ..saved.clone()
            },
            SaveLogSearch {
                view: LogView {
                    player: Some("steam:1".to_owned()),
                    ..view.clone()
                },
                ..saved.clone()
            },
            SaveLogSearch {
                view: LogView {
                    since: Some(Timestamp::UNIX_EPOCH),
                    ..view.clone()
                },
                ..saved.clone()
            },
        ] {
            assert!(!invalid.is_valid(), "{invalid:?}");
        }
        let read: LogView =
            serde_json::from_str(r#"{"channel":"bank","period":"custom","since":"2026-12-01T00:00:00Z"}"#)
                .unwrap();
        assert!(read.is_valid());
    }

    #[test]
    fn settings_saved_before_channels_had_their_own_still_read() {
        let old: LogsSettings =
            serde_json::from_str(r#"{"retentionDays":90,"privateChannels":["admin"]}"#).unwrap();
        assert_eq!(old.retention_days, 90);
        assert_eq!(old.channels, []);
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
