//! What becomes a line: a resource's line, checked against the channels' limits, and what Observer
//! sees itself, each in its channel.

use std::collections::HashMap;
use std::time::Instant;

use jiff::Timestamp;
use observer_domain::audit::{ActorKind, AuditAction, AuditEntry, Outcome};
use observer_domain::logs::{
    LogEvent, LogField, LogLevel, LogPlayer, MAX_FIELD_KEY_CHARS, MAX_FIELD_VALUE_CHARS, MAX_FIELDS,
    MAX_PLAYER_LABEL_CHARS, MAX_PLAYER_NAME_CHARS, MAX_RESOURCE_CHARS, MAX_TEXT_CHARS, ObserverChannel,
    is_resource_channel,
};
use observer_fxserver::bridge;
use observer_fxserver::logs::{ReportedLine, ReportedPlayer};
use observer_fxserver::players::{PlayerReport, PlayerReportKind, Shown};
use observer_fxserver::supervisor::{Event, EventKind, State};
use observer_store::logs::NewLine;
use serde_json::Value;

/// The longest licence kept: FiveM's are `license:` and 40 hexadecimal digits.
const MAX_LICENSE_BYTES: usize = 64;
/// What an audit entry's details hold that the line already says, or that only counts what the
/// audit log keeps: the player's profile and licence, and the counts of a ban's identifiers.
const LEFT_OUT: [&str; 6] = [
    "license",
    "serverId",
    "player",
    "identifiers",
    "tokens",
    "dropped",
];

/// The players connected in the run under way, to name who left.
#[derive(Default)]
pub(super) struct Observed {
    generation: u32,
    connected: HashMap<u32, LogPlayer>,
}

impl Observed {
    pub(super) fn player(&mut self, report: &PlayerReport, at: Timestamp) -> Option<NewLine> {
        if report.generation != self.generation {
            self.generation = report.generation;
            self.connected.clear();
        }
        match &report.kind {
            PlayerReportKind::Roster(page) => {
                for (net_id, shown) in &page.players {
                    self.connected.insert(*net_id, player(*net_id, shown));
                }
                None
            }
            PlayerReportKind::Join(joined) => {
                let player = player(joined.net_id, &joined.shown);
                self.connected.insert(joined.net_id, player.clone());
                Some(observer_line(
                    at,
                    ObserverChannel::Connections,
                    LogEvent::Joined,
                    Vec::new(),
                    Some(player),
                ))
            }
            PlayerReportKind::Drop(dropped) => {
                let player = self.connected.remove(&dropped.net_id).unwrap_or(LogPlayer {
                    server_id: Some(dropped.net_id),
                    ..LogPlayer::default()
                });
                // A kick by the staff names the bridge, under the name drawn for the start.
                let resource = dropped
                    .resource
                    .as_deref()
                    .filter(|resource| !bridge::is_folder(resource));
                let fields = [("reason", dropped.reason.as_str())]
                    .into_iter()
                    .chain(resource.map(|resource| ("resource", resource)))
                    .filter_map(|(key, value)| field(key, value).filter(|field| !field.value.is_empty()))
                    .collect();
                Some(observer_line(
                    at,
                    ObserverChannel::Connections,
                    LogEvent::Left,
                    fields,
                    Some(player),
                ))
            }
            PlayerReportKind::Labels(_)
            | PlayerReportKind::Connecting(_)
            | PlayerReportKind::Positions(_) => None,
        }
    }
}

fn player(net_id: u32, shown: &Shown) -> LogPlayer {
    LogPlayer {
        license: shown
            .identifiers
            .iter()
            .find(|identifier| identifier.starts_with("license:"))
            .and_then(|license| license_text(license)),
        name: shown
            .name
            .as_deref()
            .and_then(|name| clean(name, MAX_PLAYER_NAME_CHARS, false)),
        server_id: Some(net_id),
        profile: None,
        label: None,
    }
}

/// The starts, crashes and hangs Observer did not ask for: the requested ones are in the audit
/// log, which writes them with who asked.
pub(super) fn server(event: &Event, at: Timestamp) -> Option<NewLine> {
    let (event, fields) = match &event.kind {
        EventKind::State {
            from: State::Starting,
            to: State::Online,
            ..
        } => (LogEvent::Online, Vec::new()),
        EventKind::State { to: State::Hung, .. } => (LogEvent::Hung, Vec::new()),
        EventKind::Exited {
            expected: false,
            description,
            ..
        } => (
            LogEvent::Crashed,
            field("description", description).into_iter().collect(),
        ),
        _ => return None,
    };
    let mut line = observer_line(at, ObserverChannel::Server, event.clone(), fields, None);
    if matches!(event, LogEvent::Crashed | LogEvent::Hung) {
        line.level = LogLevel::Error;
    }
    Some(line)
}

/// Whether the channels of `server` show `entry`: what was done on another server stays in its
/// channels, and what concerns Observer itself goes in every server's.
pub(super) fn concerns(entry: &AuditEntry, server: &str) -> bool {
    entry.server.as_deref().is_none_or(|about| about == server)
}

/// An audit entry, in the channel of what it records; the rest of what a member of the staff did
/// in their channel, and what Observer did alone nowhere.
pub(super) fn audit(entry: &AuditEntry) -> Option<NewLine> {
    use AuditAction as A;
    let channel = match entry.action {
        A::PlayerBanned | A::BanLifted | A::BanEdited | A::BansImported => ObserverChannel::Bans,
        A::PlayerKicked | A::EveryoneKicked => ObserverChannel::Kicks,
        A::AnnouncementSent | A::DirectMessageSent => ObserverChannel::Messages,
        A::ConsoleCommandSent => ObserverChannel::Console,
        A::ServerStarted
        | A::ServerStopped
        | A::ServerRestarted
        | A::ServerStartExtended
        | A::ServerStopHoldExpired
        | A::ServerStopHoldSkipped
        | A::ServerCrashLoop
        | A::ObserverStopped => ObserverChannel::Server,
        _ if entry.action.as_str().starts_with("clothing_") => ObserverChannel::Clothing,
        // A wrong password is the audit log's to show; a password typed again says nothing done.
        A::LoginFailed | A::FileLoginFailed | A::Reauthenticated => return None,
        _ if entry.actor_kind == ActorKind::User => ObserverChannel::Staff,
        _ => return None,
    };
    let details = entry.details.as_object();
    let detail = |key: &str| details.and_then(|details| details.get(key));
    let license = detail("license").and_then(Value::as_str).and_then(license_text);
    let server_id = detail("serverId")
        .and_then(Value::as_u64)
        .and_then(|id| u32::try_from(id).ok());
    let named = matches!(
        entry.action,
        A::PlayerKicked | A::DirectMessageSent | A::PlayerViewStarted | A::PlayerViewEnded
    );
    let player = (license.is_some() || server_id.is_some()).then(|| LogPlayer {
        license: license.clone(),
        name: entry
            .target
            .as_deref()
            .filter(|_| named)
            .and_then(|name| clean(name, MAX_PLAYER_NAME_CHARS, false)),
        server_id,
        profile: None,
        label: None,
    });
    // The console's and the server's entries, and the staff's on the launch or the builds, name
    // the server, `default`, and a few name their own actor.
    let says_nothing = matches!(channel, ObserverChannel::Console | ObserverChannel::Server)
        || entry.target.as_deref() == Some("default")
        || entry.target == entry.actor_name;
    let mut fields: Vec<LogField> = entry
        .target
        .as_deref()
        .filter(|_| !says_nothing && (!named || player.is_none()))
        .and_then(|target| field("target", target))
        .into_iter()
        .collect();
    for (key, value) in details.into_iter().flatten() {
        if fields.len() >= MAX_FIELDS {
            break;
        }
        if LEFT_OUT.contains(&key.as_str()) {
            continue;
        }
        let value = match value {
            Value::String(text) => text.clone(),
            Value::Null => continue,
            other => other.to_string(),
        };
        fields.extend(field(key, &value));
    }
    let mut line = observer_line(
        entry.at,
        channel,
        LogEvent::Audit {
            action: entry.action,
            outcome: entry.outcome,
        },
        fields,
        player,
    );
    if entry.outcome != Outcome::Success {
        line.level = LogLevel::Warning;
    }
    line.actor = entry
        .actor_name
        .as_deref()
        .and_then(|name| clean(name, MAX_PLAYER_NAME_CHARS, false));
    Some(line)
}

fn observer_line(
    at: Timestamp,
    channel: ObserverChannel,
    event: LogEvent,
    fields: Vec<LogField>,
    player: Option<LogPlayer>,
) -> NewLine {
    NewLine {
        at,
        channel: channel.as_str().to_owned(),
        event: Some(event),
        text: String::new(),
        fields,
        level: LogLevel::Info,
        player,
        target: None,
        actor: None,
        resource: None,
        private: false,
    }
}

/// A resource's line within the channels' limits: texts past theirs are cut, never refused. A line
/// to no channel of theirs, or with nothing to say, is dropped.
pub(super) fn resource_line(line: ReportedLine, at: Timestamp) -> Option<NewLine> {
    if !is_resource_channel(&line.channel) {
        return None;
    }
    let text = clean(&line.text, MAX_TEXT_CHARS, true).unwrap_or_default();
    let fields: Vec<LogField> = line
        .fields
        .iter()
        .filter_map(|(key, value)| field(key, value))
        .take(MAX_FIELDS)
        .collect();
    if text.is_empty() && fields.is_empty() {
        return None;
    }
    Some(NewLine {
        at,
        channel: line.channel,
        event: None,
        text,
        fields,
        // A level Observer does not know says no more than an information.
        level: line
            .level
            .as_deref()
            .and_then(LogLevel::from_name)
            .unwrap_or_default(),
        player: line.player.as_ref().and_then(reported_player),
        target: line.target.as_ref().and_then(reported_player),
        actor: None,
        resource: Some(
            line.resource
                .as_deref()
                .and_then(|resource| clean(resource, MAX_RESOURCE_CHARS, false))
                .unwrap_or_default(),
        ),
        private: line.private,
    })
}

/// A player the bridge named, without what does not hold; `None` when nothing names them.
fn reported_player(player: &ReportedPlayer) -> Option<LogPlayer> {
    Some(LogPlayer {
        license: player.license.as_deref().and_then(license_text),
        name: player
            .name
            .as_deref()
            .and_then(|name| clean(name, MAX_PLAYER_NAME_CHARS, false)),
        server_id: player.server_id,
        profile: None,
        label: player
            .label
            .as_deref()
            .and_then(|label| clean(label, MAX_PLAYER_LABEL_CHARS, false)),
    })
    .filter(|player| player.license.is_some() || player.name.is_some() || player.server_id.is_some())
}

fn field(key: &str, value: &str) -> Option<LogField> {
    Some(LogField {
        key: clean(key, MAX_FIELD_KEY_CHARS, false)?,
        value: clean(value, MAX_FIELD_VALUE_CHARS, true).unwrap_or_default(),
    })
}

fn license_text(license: &str) -> Option<String> {
    (license.starts_with("license:")
        && license.len() <= MAX_LICENSE_BYTES
        && license
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == ':'))
    .then(|| license.to_owned())
}

/// `text` without control characters (but line breaks where `lines`), trimmed and cut at `max`
/// characters; `None` when nothing is left.
fn clean(text: &str, max: usize, lines: bool) -> Option<String> {
    let kept: String = text
        .trim()
        .chars()
        .filter(|&character| !character.is_control() || (lines && character == '\n'))
        .take(max)
        .collect();
    let kept = kept.trim_end();
    (!kept.is_empty()).then(|| kept.to_owned())
}

/// A budget of lines that fills back over time.
pub(super) struct Rate {
    per_second: f64,
    burst: f64,
    tokens: f64,
    at: Option<Instant>,
}

impl Rate {
    pub(super) fn new(per_second: f64, burst: f64) -> Self {
        Self {
            per_second,
            burst,
            tokens: burst,
            at: None,
        }
    }

    pub(super) fn take(&mut self, now: Instant) -> bool {
        if let Some(at) = self.at {
            let elapsed = now.saturating_duration_since(at).as_secs_f64();
            self.tokens = (self.tokens + elapsed * self.per_second).min(self.burst);
        }
        self.at = Some(now);
        if self.tokens < 1.0 {
            return false;
        }
        self.tokens -= 1.0;
        true
    }
}
