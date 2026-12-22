//! FXServer's stdin runs anything with every right of the server console. Observer writes there
//! only lines it can check against an allow-list, and reads every operator command the way
//! FXServer will before letting it through.

use std::fmt::{self, Write as _};
use std::io;
use std::sync::Arc;
use std::time::Duration;

use observer_platform::Stdin;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

use crate::bridge::{BridgeAction, BridgeEvent, StopReason};
use crate::command;
use crate::console::{ConsoleHub, LineFlags, LineKind, mask_command};
use crate::profile::{MAX_TICKS, MIN_TICKS};
use crate::views;

pub const MAX_COMMAND: usize = 1024;
const BRIDGE_COMMAND: &str = "observer_cmd";
/// The user name FXServer's `/perf/` endpoint expects from Observer.
pub const PERF_USER: &str = "observer";
const TOKEN_BYTES: usize = 16;
/// Longer than any event of the contract, short enough to refuse anything else.
const MAX_BRIDGE_HEX: usize = 4096;
/// The JSON of one event, which travels as hex at twice its length.
pub const MAX_BRIDGE_JSON: usize = MAX_BRIDGE_HEX / 2;
/// A server whose main loop is stuck stops reading; a write is reported pending after this.
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);
const QUEUED_WRITES: usize = 32;
const QUIT_REASONS: [StopReason; 5] = [
    StopReason::Stop,
    StopReason::Restart,
    StopReason::Scheduled,
    StopReason::Shutdown,
    StopReason::CrashLoop,
];

const RESOURCE_VERBS: [ResourceVerb; 3] = [ResourceVerb::Start, ResourceVerb::Stop, ResourceVerb::Restart];
const REFRESH: &str = "refresh";
/// The longest resource name a line of Observer's carries.
const MAX_RESOURCE_NAME: usize = 64;

/// What Observer has FXServer do with one resource, by FXServer's own command of that name
/// (`ServerResources.cpp`): `restart` leaves a stopped resource stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceVerb {
    Start,
    Stop,
    Restart,
}

impl ResourceVerb {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Restart => "restart",
        }
    }
}

/// A resource's name fit for a console command: 1 to 64 ASCII letters, digits, `_`, `.` and `-`,
/// which leaves no space, quote, bracket or semicolon for the console to read otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceName(String);

impl ResourceName {
    pub fn new(name: &str) -> Option<Self> {
        safe(name, MAX_RESOURCE_NAME, b"_.-").then(|| Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether `text` is 1 to `max` bytes of ASCII letters, digits and `extra`.
pub(crate) fn safe(text: &str, max: usize, extra: &[u8]) -> bool {
    (1..=max).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || extra.contains(&byte))
}

/// A line Observer writes on its own behalf. No variant carries text a user typed: the reason of
/// `quit` comes from a closed list, bridge events travel hex-encoded, and a resource is named as
/// FXServer reported it, by a name the console reads as one word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SystemLine {
    Quit(StopReason),
    Bridge(BridgeEvent),
    Action(BridgeAction),
    SetPerfUser,
    SetPerfPassword(String),
    SetPlayersToken(String),
    /// What FXServer asks of a reader of `/profileData.json`: unset, anyone reaching the game port
    /// reads the last profile viewed.
    SetProfileToken(String),
    /// What the player views' resource asks of Observer's asks for the views it wants.
    SetViewKey(String),
    Resource(ResourceVerb, ResourceName),
    /// Has FXServer read its resource folders again: new resources and changed manifests.
    Refresh,
    Profiler(ProfilerLine),
}

/// What Observer has FXServer's profiler do (`Profiler.cpp`). Never `record start`, which records
/// until stopped and keeps every event in memory: a recording always says how many ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfilerLine {
    /// Records that many ticks, held between [`MIN_TICKS`] and [`MAX_TICKS`], then stops.
    Record(u32),
    Stop,
    /// Has FXServer turn what it recorded into the trace `/profileData.json` serves.
    View,
}

impl ProfilerLine {
    fn render(self) -> String {
        match self {
            Self::Record(ticks) => format!("profiler record {}", ticks.clamp(MIN_TICKS, MAX_TICKS)),
            Self::Stop => "profiler record stop".to_owned(),
            Self::View => "profiler view".to_owned(),
        }
    }
}

impl SystemLine {
    pub fn render(&self) -> String {
        match self {
            Self::Quit(reason) => format!("quit \"{}\"", reason.as_str()),
            Self::Bridge(event) => format!("observer_cmd {}", event.encode()),
            Self::Action(action) => format!("observer_cmd {}", action.encode()),
            Self::SetPerfUser => format!("set sv_prometheusBasicAuthUser {PERF_USER}"),
            Self::SetPerfPassword(password) => format!("set sv_prometheusBasicAuthPassword {password}"),
            Self::SetPlayersToken(token) => format!("set sv_playersToken {token}"),
            Self::SetProfileToken(token) => format!("set sv_profileDataToken {token}"),
            Self::SetViewKey(key) => format!("set {} {key}", views::KEY_CONVAR),
            Self::Resource(verb, name) => format!("{} {}", verb.as_str(), name.as_str()),
            Self::Refresh => REFRESH.to_owned(),
            Self::Profiler(line) => line.render(),
        }
    }

    /// What the console shows of the line: nothing of the credentials, nor of the verdict each
    /// connection gets.
    fn echo(&self) -> Option<String> {
        match self {
            Self::Quit(_) | Self::Resource(..) | Self::Refresh | Self::Profiler(_) => Some(self.render()),
            Self::Bridge(event) => Some(format!("observer_cmd {}", event.name())),
            // Verdicts come one per connection, the asks for positions and entities every few
            // seconds, and the state at each change of the server's health: the console would fill
            // with them.
            Self::SetPerfUser
            | Self::SetPerfPassword(_)
            | Self::SetPlayersToken(_)
            | Self::SetProfileToken(_)
            | Self::SetViewKey(_)
            | Self::Action(
                BridgeAction::Verdict { .. }
                | BridgeAction::Positions { .. }
                | BridgeAction::Entities { .. }
                | BridgeAction::State(_),
            ) => None,
            Self::Action(action) => Some(format!("observer_cmd {}", action.name())),
        }
    }
}

/// Whether a line Observer is about to write is one of the few it may write. Checked on the
/// rendered text, so that a bug building a line cannot turn into a command.
pub fn allowed(line: &str) -> bool {
    if let Some(reason) = line
        .strip_prefix("quit \"")
        .and_then(|rest| rest.strip_suffix('"'))
    {
        return QUIT_REASONS.iter().any(|known| known.as_str() == reason);
    }
    if let Some(hex) = line.strip_prefix("observer_cmd ") {
        return !hex.is_empty()
            && hex.len() <= MAX_BRIDGE_HEX
            && hex.len() % 2 == 0
            && hex.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    }
    if let Some(password) = line.strip_prefix("set sv_prometheusBasicAuthPassword ") {
        return is_token(password);
    }
    if let Some(token) = line
        .strip_prefix("set sv_playersToken ")
        .or_else(|| line.strip_prefix("set sv_profileDataToken "))
        .or_else(|| {
            line.strip_prefix("set ")
                .and_then(|rest| rest.strip_prefix(views::KEY_CONVAR))
                .and_then(|rest| rest.strip_prefix(' '))
        })
    {
        return is_token(token);
    }
    if let Some(ticks) = line.strip_prefix("profiler record ") {
        return ticks == "stop"
            || (ticks.bytes().all(|byte| byte.is_ascii_digit())
                && !ticks.starts_with('0')
                && ticks
                    .parse::<u32>()
                    .is_ok_and(|ticks| (MIN_TICKS..=MAX_TICKS).contains(&ticks)));
    }
    if let Some((verb, name)) = line.split_once(' ')
        && RESOURCE_VERBS.iter().any(|known| known.as_str() == verb)
    {
        return ResourceName::new(name).is_some();
    }
    line == REFRESH
        || line == "profiler view"
        || line == format!("set sv_prometheusBasicAuthUser {PERF_USER}")
}

fn is_token(text: &str) -> bool {
    text.len() == TOKEN_BYTES * 2 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// The secrets of one launch, set through stdin so that they never show in the command line:
/// the `/perf/` password, the `/players.json` token and the `/profileData.json` token, and the key
/// of the player views, set only for a start that has their resource.
#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    pub perf_password: String,
    pub players_token: String,
    pub profile_token: String,
    pub view_key: String,
}

impl Credentials {
    pub fn generate() -> io::Result<Self> {
        Ok(Self {
            perf_password: token()?,
            players_token: token()?,
            profile_token: token()?,
            view_key: token()?,
        })
    }

    pub fn lines(&self) -> [SystemLine; 4] {
        [
            SystemLine::SetPerfUser,
            SystemLine::SetPerfPassword(self.perf_password.clone()),
            SystemLine::SetPlayersToken(self.players_token.clone()),
            SystemLine::SetProfileToken(self.profile_token.clone()),
        ]
    }
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Credentials { .. }")
    }
}

fn token() -> io::Result<String> {
    let mut bytes = [0; TOKEN_BYTES];
    getrandom::fill(&mut bytes).map_err(io::Error::other)?;
    let mut token = String::with_capacity(TOKEN_BYTES * 2);
    for byte in bytes {
        let _ = write!(token, "{byte:02x}");
    }
    Ok(token)
}

/// A console line an operator typed, accepted for FXServer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserCommand {
    line: String,
    server_control: bool,
    quits: bool,
    /// The resources it stops, starts, restarts or ensures, as typed.
    resources: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CommandRefusal {
    #[error("the command is empty")]
    Empty,
    #[error("the command is longer than {MAX_COMMAND} bytes")]
    TooLong,
    #[error("the command contains a control character")]
    ControlCharacter,
    #[error("`observer_cmd` is reserved to Observer")]
    Reserved,
}

impl UserCommand {
    /// Reads the line as FXServer will, command by command, since one line can hold several.
    pub fn parse(line: &str) -> Result<Self, CommandRefusal> {
        let line = line.trim_matches(' ');
        if line.len() > MAX_COMMAND {
            return Err(CommandRefusal::TooLong);
        }
        if line.chars().any(char::is_control) {
            return Err(CommandRefusal::ControlCharacter);
        }
        // A convar's value runs as a command through `vstr`, and quotes and `\` only disguise a
        // word, so the name is refused anywhere in the line and not only as a command.
        let bare: String = line.chars().filter(|c| !matches!(c, '"' | '\\')).collect();
        if bare.to_ascii_lowercase().contains(BRIDGE_COMMAND) {
            return Err(CommandRefusal::Reserved);
        }
        let commands = command::split(line);
        if commands.is_empty() {
            return Err(CommandRefusal::Empty);
        }
        let mut server_control = false;
        let mut quits = false;
        let mut resources = Vec::new();
        for words in commands.into_iter().map(command::words) {
            let name = words[0].to_ascii_lowercase();
            match name.as_str() {
                "quit" => {
                    quits = true;
                    server_control = true;
                }
                "stop" | "start" | "restart" | "ensure" if words.len() > 1 => {
                    resources.push(words[1].clone());
                }
                // `_crash` ends the server with a dump; the others run commands Observer cannot
                // see, a file's or a convar's value.
                "_crash" | "exec" | "vstr" | "+vstr" | "-vstr" => server_control = true,
                _ => {}
            }
        }
        Ok(Self {
            line: line.to_owned(),
            server_control,
            quits,
            resources,
        })
    }

    /// The command stops the server or its bridge, named `bridge` in the server that runs now, or
    /// runs commands Observer cannot read, so it takes the right to control the server and not
    /// only to use the console.
    pub fn needs_server_control(&self, bridge: Option<&str>) -> bool {
        self.server_control
            || bridge.is_some_and(|bridge| {
                self.resources
                    .iter()
                    .any(|resource| resource.eq_ignore_ascii_case(bridge))
            })
    }

    /// The command quits the server, which then ends as a stop rather than a crash.
    pub fn quits(&self) -> bool {
        self.quits
    }

    pub fn as_str(&self) -> &str {
        &self.line
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StdinError {
    #[error("the line is not one Observer may write")]
    NotAllowed,
    #[error("FXServer's stdin is closed")]
    Closed,
    /// Refused without being written: FXServer is not reading what it was given already.
    #[error("FXServer is not reading its stdin")]
    Busy,
    /// Handed to FXServer, which has not read it yet: it runs, and is echoed, once it does.
    #[error("FXServer has not read the line yet; it runs when the server reads its stdin again")]
    Pending,
}

pub(crate) enum Write {
    System(SystemLine),
    /// A line of Observer's that someone asked for: checked as any of them, and echoed as that
    /// person's command.
    Asked {
        line: SystemLine,
        actor: String,
    },
    User {
        command: UserCommand,
        actor: String,
    },
}

type Request = (Write, oneshot::Sender<Result<(), StdinError>>);

/// The one task that writes to a server's stdin. Each accepted line is echoed into the console.
#[derive(Clone)]
pub(crate) struct StdinWriter {
    requests: mpsc::Sender<Request>,
}

impl StdinWriter {
    pub(crate) fn start(stdin: Stdin, generation: u32, console: Arc<ConsoleHub>) -> (Self, JoinHandle<()>) {
        let (requests, queue) = mpsc::channel(QUEUED_WRITES);
        let task = tokio::spawn(own(stdin, queue, generation, console));
        (Self { requests }, task)
    }

    /// Queues the line and hands back the outcome to wait on, without waiting for it.
    pub(crate) fn send(&self, write: Write) -> oneshot::Receiver<Result<(), StdinError>> {
        let (reply, done) = oneshot::channel();
        match self.requests.try_send((write, reply)) {
            Ok(()) => {}
            Err(mpsc::error::TrySendError::Full((_, reply))) => {
                let _ = reply.send(Err(StdinError::Busy));
            }
            Err(mpsc::error::TrySendError::Closed((_, reply))) => {
                let _ = reply.send(Err(StdinError::Closed));
            }
        }
        done
    }
}

async fn own(stdin: Stdin, mut queue: mpsc::Receiver<Request>, generation: u32, console: Arc<ConsoleHub>) {
    while let Some((write, reply)) = queue.recv().await {
        let (line, echo) = match &write {
            Write::System(line) | Write::Asked { line, .. } => {
                let text = line.render();
                if !allowed(&text) {
                    let _ = reply.send(Err(StdinError::NotAllowed));
                    continue;
                }
                let (kind, actor) = match &write {
                    Write::Asked { actor, .. } => (LineKind::Command, Some(actor.clone())),
                    _ => (LineKind::Observer, None),
                };
                let echo = line.echo().map(|echo| (kind, actor, echo, false));
                (text, echo)
            }
            Write::User { command, actor } => {
                let shown = mask_command(command.as_str());
                let masked = shown.is_some();
                let shown = shown.unwrap_or_else(|| command.as_str().to_owned());
                let echo = (LineKind::Command, Some(actor.clone()), shown, masked);
                (command.as_str().to_owned(), Some(echo))
            }
        };
        let writing = stdin.write(format!("{line}\n").into_bytes());
        tokio::pin!(writing);
        let mut reply = Some(reply);
        let written = tokio::select! {
            written = &mut writing => written,
            () = tokio::time::sleep(WRITE_TIMEOUT) => {
                // The line is FXServer's now and runs once it reads again. Nothing more goes in
                // behind it meanwhile, so that no line runs after its sender was told it failed.
                if let Some(reply) = reply.take() {
                    let _ = reply.send(Err(StdinError::Pending));
                }
                loop {
                    tokio::select! {
                        written = &mut writing => break written,
                        Some((_, refused)) = queue.recv() => {
                            let _ = refused.send(Err(StdinError::Busy));
                        }
                    }
                }
            }
        };
        let result = written.map_err(|_| StdinError::Closed);
        if result.is_ok()
            && let Some((kind, actor, text, masked)) = echo
        {
            let flags = LineFlags {
                masked,
                ..LineFlags::default()
            };
            console.push(generation, kind, actor, text, flags);
        }
        if let Some(reply) = reply {
            let _ = reply.send(result);
        }
    }
}

#[cfg(test)]
mod tests {
    use observer_domain::schedule::RestartSource;

    use super::*;
    use crate::bridge::{KickCause, KickEvent};

    const HOSTILE: &str = "\";\r\n\\";

    fn events_carrying(text: &str) -> Vec<BridgeEvent> {
        vec![
            BridgeEvent::RestartScheduled {
                at: 1,
                seconds_remaining: 60,
                reason: RestartSource::OneOff,
                message: Some(text.to_owned()),
            },
            BridgeEvent::RestartSkipped {
                at: 1,
                by: text.to_owned(),
                reason: RestartSource::Schedule,
            },
            BridgeEvent::RestartRescheduled {
                at: 2,
                previous_at: 1,
                by: text.to_owned(),
                reason: RestartSource::OneOff,
                message: Some(text.to_owned()),
            },
            BridgeEvent::ShuttingDown {
                delay_ms: 5000,
                max_delay_ms: 60_000,
                reason: StopReason::Stop,
                by: text.to_owned(),
                message: Some(text.to_owned()),
            },
            BridgeEvent::Announcement {
                message: text.to_owned(),
                by: text.to_owned(),
            },
            BridgeEvent::DirectMessage {
                player: 7,
                license: None,
                message: text.to_owned(),
                by: text.to_owned(),
            },
            BridgeEvent::Maintenance {
                on: true,
                at: 1,
                by: text.to_owned(),
            },
        ]
    }

    fn kick_carrying(text: &str) -> BridgeAction {
        BridgeAction::Kick {
            players: vec![7],
            licenses: Vec::new(),
            all: false,
            message: text.to_owned(),
            event: KickEvent {
                reason: text.to_owned(),
                by: text.to_owned(),
                cause: KickCause::Kick,
            },
        }
    }

    fn refusal(line: &str) -> Option<CommandRefusal> {
        UserCommand::parse(line).err()
    }

    const BRIDGE: &str = "sys_k3jx7qmw2pza";

    fn needs_control(line: &str) -> bool {
        UserCommand::parse(line)
            .unwrap()
            .needs_server_control(Some(BRIDGE))
    }

    #[test]
    fn every_line_observer_builds_passes_the_allow_list() {
        let credentials = Credentials::generate().unwrap();
        let mut lines: Vec<SystemLine> = QUIT_REASONS.into_iter().map(SystemLine::Quit).collect();
        lines.extend(credentials.lines());
        lines.extend(events_carrying("alice").into_iter().map(SystemLine::Bridge));
        for name in ["chat", "ox_lib", "pma-voice", "es.extended", &"n".repeat(64)] {
            let name = ResourceName::new(name).unwrap();
            lines.extend(RESOURCE_VERBS.map(|verb| SystemLine::Resource(verb, name.clone())));
        }
        lines.push(SystemLine::Refresh);
        lines.push(SystemLine::Action(kick_carrying("alice")));
        lines.extend(
            [0, 1, MIN_TICKS, 200, MAX_TICKS, u32::MAX]
                .map(|ticks| SystemLine::Profiler(ProfilerLine::Record(ticks))),
        );
        lines.extend([ProfilerLine::Stop, ProfilerLine::View].map(SystemLine::Profiler));

        for line in lines {
            assert!(allowed(&line.render()), "{:?} was refused", line.render());
        }
    }

    #[test]
    fn hostile_text_in_any_field_never_reaches_stdin_as_such() {
        let lines = events_carrying(HOSTILE)
            .into_iter()
            .map(SystemLine::Bridge)
            .chain([SystemLine::Action(kick_carrying(HOSTILE))]);
        for line in lines {
            let line = line.render();

            assert!(allowed(&line));
            assert!(!line.contains(['"', ';', '\r', '\n', '\\']), "{line:?}");
            assert_eq!(command::split(&line), [line.as_str()]);
        }
    }

    #[test]
    fn lines_outside_the_allow_list_are_refused() {
        for line in [
            "quit",
            "quit stop",
            "quit \"bye\"",
            "quit \"stop\"; quit",
            "quit \"stop\"\nrefresh",
            "observer_cmd",
            "observer_cmd ",
            "observer_cmd 4",
            "observer_cmd 4A",
            "observer_cmd 41;quit",
            "observer_cmd 41 42",
            "set sv_prometheusBasicAuthUser admin",
            "set sv_prometheusBasicAuthPassword short",
            "set sv_playersToken 0123456789abcdef0123456789abcdeg",
            "set sv_licenseKey cfxk_x",
            "refresh ",
            "refresh; quit",
            "start",
            "start ",
            "stop  chat",
            "stop chat ",
            "restart chat; quit",
            "start chat\nquit",
            "stop \"chat\"",
            "stop [maps]",
            "start chat extra",
            "ensure chat",
            "Stop chat",
            "exec chat",
            "set sv_profileDataToken short",
            "profiler record start",
            "profiler record 0",
            "profiler record 019",
            "profiler record 601",
            "profiler record 200 ",
            "profiler record 200;quit",
            "profiler resource chat 200",
            "profiler saveJSON profile.json",
            "profiler view profile.json",
            "profiler view ",
        ] {
            assert!(!allowed(line), "{line:?} was allowed");
        }
        assert!(!allowed(&format!("observer_cmd {}", "ab".repeat(MAX_BRIDGE_HEX))));
        assert!(!allowed(&format!("stop {}", "n".repeat(MAX_RESOURCE_NAME + 1))));
    }

    #[test]
    fn a_resource_is_named_in_a_line_only_by_a_name_the_console_reads_as_one_word() {
        for name in ["chat", "ox_lib", "pma-voice", "es.extended", "9mm", "A"] {
            let line = SystemLine::Resource(ResourceVerb::Stop, ResourceName::new(name).unwrap()).render();

            assert_eq!(line, format!("stop {name}"));
            assert_eq!(command::split(&line), [line.as_str()]);
            assert_eq!(command::words(&line), ["stop", name]);
        }
        for name in [
            "",
            "two words",
            "evil;quit",
            "\"quoted\"",
            "[maps]",
            "tab\tbed",
            "line\nbreak",
            "back\\slash",
            "caf\u{e9}",
            "//comment",
            "#comment",
            "$var",
            &"n".repeat(MAX_RESOURCE_NAME + 1),
        ] {
            assert_eq!(ResourceName::new(name), None, "{name:?}");
        }
    }

    #[test]
    fn a_line_someone_asked_for_shows_in_the_console_as_it_is_written() {
        let stop = SystemLine::Resource(ResourceVerb::Stop, ResourceName::new("chat").unwrap());

        assert_eq!(stop.echo().as_deref(), Some("stop chat"));
        assert_eq!(SystemLine::Refresh.echo().as_deref(), Some("refresh"));
    }

    #[test]
    fn credentials_differ_on_every_launch_and_never_show_in_debug_output() {
        let first = Credentials::generate().unwrap();
        let second = Credentials::generate().unwrap();

        assert_ne!(first.perf_password, second.perf_password);
        assert_ne!(first.perf_password, first.players_token);
        assert!(is_token(&first.perf_password));
        assert_eq!(format!("{first:?}"), "Credentials { .. }");
        assert_eq!(SystemLine::SetPerfPassword(first.perf_password).echo(), None);
    }

    #[test]
    fn the_key_of_the_player_views_is_written_as_a_token_and_never_shown() {
        let credentials = Credentials::generate().unwrap();
        let line = SystemLine::SetViewKey(credentials.view_key.clone());

        assert_eq!(
            line.render(),
            format!("set observer_view_key {}", credentials.view_key)
        );
        assert!(allowed(&line.render()));
        assert_eq!(line.echo(), None);
        assert_ne!(credentials.view_key, credentials.players_token);
        assert!(!allowed("set observer_view_key short"));
        assert!(!allowed(&format!(
            "set observer_view_key {};quit",
            credentials.view_key
        )));
        assert!(!allowed(&format!(
            "set observer_view_keys {}",
            credentials.view_key
        )));
    }

    #[test]
    fn a_plain_command_goes_through_as_typed() {
        let command = UserCommand::parse("  say \"hello; world\" ").unwrap();

        assert_eq!(command.as_str(), "say \"hello; world\"");
        assert!(!command.needs_server_control(Some(BRIDGE)));
        assert!(!command.quits());
    }

    #[test]
    fn quit_needs_server_control_however_it_is_hidden() {
        for line in [
            "quit",
            "QUIT \"bye\"",
            "say hi; quit",
            "say \"a \\\" ; quit",
            "\"quit\"",
            "/* comment */ quit",
            "\u{e9}quit",
        ] {
            let command = UserCommand::parse(line).unwrap();
            assert!(command.needs_server_control(None), "{line:?}");
            assert!(command.quits(), "{line:?}");
        }
    }

    #[test]
    fn stopping_or_reloading_the_bridge_of_this_start_needs_server_control() {
        for line in [
            "stop sys_k3jx7qmw2pza",
            "restart SYS_K3JX7QMW2PZA",
            "ensure sys_k3jx7qmw2pza",
            "start sys_k3jx7qmw2pza",
            "refresh; stop \"sys_k3jx7qmw2pza\"",
        ] {
            assert!(needs_control(line), "{line:?}");
            assert!(
                !UserCommand::parse(line).unwrap().needs_server_control(None),
                "no server runs: {line:?}"
            );
        }
        for line in [
            "stop chat",
            "stop observer",
            "ensure sys_k3jx7qmw2pza_extras",
            "stop sys_aaaaaaaaaaaa",
            "say stop sys_k3jx7qmw2pza",
            "say quit",
            "status",
        ] {
            assert!(!needs_control(line), "{line:?}");
        }
    }

    #[test]
    fn commands_that_run_hidden_commands_need_server_control() {
        for line in [
            "exec resources.cfg",
            "set x quit; vstr x",
            "+vstr x x",
            "say hi; -VSTR x x",
        ] {
            assert!(needs_control(line), "{line:?}");
        }
    }

    #[test]
    fn crashing_the_server_needs_server_control() {
        let command = UserCommand::parse("_crash").unwrap();

        assert!(command.needs_server_control(None));
        assert!(!command.quits());
    }

    #[test]
    fn observer_cmd_is_refused_however_it_is_hidden() {
        for line in [
            "observer_cmd 7b7d",
            "OBSERVER_CMD 7b7d",
            "say hi;observer_cmd 7b7d",
            "say \"x \\\" ; observer_cmd 7b7d",
            "\"observer_cmd\" 7b7d",
            "set x \"observer_cmd 7b7d\"; vstr x",
            "set x \"observer\\_cmd 7b7d\"",
            "set x \"\\\"observer\\\\_cmd\\\" 7b7d\"",
            "say observer_cmd",
        ] {
            assert_eq!(refusal(line), Some(CommandRefusal::Reserved), "{line:?}");
        }
    }

    #[test]
    fn control_characters_long_lines_and_blank_lines_are_refused() {
        for line in ["say a\rquit", "say a\nquit", "say \u{0}", "say \x1b[2J", "say\ta"] {
            assert_eq!(refusal(line), Some(CommandRefusal::ControlCharacter), "{line:?}");
        }
        assert_eq!(
            refusal(&format!("say {}", "x".repeat(MAX_COMMAND))),
            Some(CommandRefusal::TooLong)
        );
        assert!(UserCommand::parse(&format!("say {}", "x".repeat(MAX_COMMAND - 4))).is_ok());
        assert_eq!(refusal("   "), Some(CommandRefusal::Empty));
        assert_eq!(refusal(" ; // nothing"), Some(CommandRefusal::Empty));
    }

    #[test]
    fn hostile_text_typed_by_an_operator_cannot_end_its_line() {
        assert_eq!(
            refusal(&format!("say {HOSTILE}")),
            Some(CommandRefusal::ControlCharacter)
        );
    }
}
