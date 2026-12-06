//! The lines of FXServer's console that point at a fault, read in either shape FXServer prints:
//! `[channel] text` as FXServer for FiveM Legacy and RedM does, its channel right-aligned in
//! brackets; and `[date] [level] [channel] text` as cfx-server for FiveM Enhanced writes its log,
//! level and channel right-aligned, the channel empty for the engine's own lines (measured on the
//! user's cfx-server, 2026-12-04). Whether cfx-server's standard output carries the date is not
//! measured: a line is read with or without it.
//!
//! Each rule names its source: a line seen on a real server, or the format string in FiveM's
//! sources. Lines a rule cannot place on a resource carry none.

use observer_domain::findings::ConsoleRule;

/// Of a line kept as the finding's example, and of the parts taken out of it.
const MAX_TEXT: usize = 300;
const MAX_PART: usize = 160;

/// The level cfx-server writes before the channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Trace,
    Debug,
    Info,
    Warning,
    Error,
    Critical,
}

impl Level {
    fn of(word: &str) -> Option<Self> {
        Some(match word {
            "trace" => Self::Trace,
            "debug" => Self::Debug,
            "info" => Self::Info,
            "warning" => Self::Warning,
            "error" => Self::Error,
            "critical" => Self::Critical,
            _ => return None,
        })
    }
}

/// A line of the console, its date set aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parsed<'a> {
    pub level: Option<Level>,
    /// None when the line has no channel, or an empty one.
    pub channel: Option<&'a str>,
    pub text: &'a str,
}

/// The content of a leading `[...] `, trimmed, and what follows it.
fn bracket(line: &str) -> Option<(&str, &str)> {
    let (inside, rest) = line.strip_prefix('[')?.split_once("] ")?;
    Some((inside.trim(), rest))
}

/// `dd-mm-yyyy hh:mm:ss`, as cfx-server dates its log.
fn is_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 19
        && bytes.iter().enumerate().all(|(at, byte)| match at {
            2 | 5 => *byte == b'-',
            10 => *byte == b' ',
            13 | 16 => *byte == b':',
            _ => byte.is_ascii_digit(),
        })
}

/// Reads a line with its colours already removed.
pub fn parse(line: &str) -> Parsed<'_> {
    let mut rest = line;
    if let Some((date, after)) = bracket(rest)
        && is_date(date)
    {
        rest = after;
    }
    // A level is only one when a channel follows it: a Legacy channel could be named `error`.
    if let Some((word, after)) = bracket(rest)
        && let Some(level) = Level::of(word)
        && after.starts_with('[')
        && let Some((channel, text)) = bracket(after)
    {
        return Parsed {
            level: Some(level),
            channel: (!channel.is_empty()).then_some(channel),
            text,
        };
    }
    match bracket(rest) {
        Some((channel, text)) => Parsed {
            level: None,
            channel: (!channel.is_empty()).then_some(channel),
            text,
        },
        None => Parsed {
            level: None,
            channel: None,
            text: rest,
        },
    }
}

/// What one line says, for a rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub rule: ConsoleRule,
    pub resource: Option<String>,
    pub subject: Option<String>,
    pub detail: Option<String>,
}

fn cut(text: &str, max: usize) -> String {
    let text = text.trim();
    match text.char_indices().nth(max) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_owned(),
    }
}

/// The line as kept for the panel: its own text, cut short.
pub fn example(line: &str) -> String {
    cut(line, MAX_TEXT)
}

fn hit(rule: ConsoleRule, resource: Option<&str>, subject: Option<&str>, detail: Option<&str>) -> Hit {
    Hit {
        rule,
        resource: resource
            .filter(|name| !name.is_empty())
            .map(|name| cut(name, MAX_PART)),
        subject: subject
            .filter(|text| !text.is_empty())
            .map(|text| cut(text, MAX_PART)),
        detail: detail
            .filter(|text| !text.is_empty())
            .map(|text| cut(text, MAX_PART)),
    }
}

/// `@resource/path/file.lua:12`, the chunk name FiveM gives a resource's script
/// (`LuaScriptRuntime.cpp`, `"@" + scriptFile`), and what follows it.
fn chunk(text: &str) -> Option<(&str, &str, &str)> {
    let path = text.strip_prefix('@')?;
    let (resource, rest) = path.split_once('/')?;
    let (place, after) = rest.split_once(": ")?;
    let (file, line) = place.rsplit_once(':')?;
    if resource.is_empty() || resource.contains(' ') || file.contains(' ') || line.parse::<u32>().is_err() {
        return None;
    }
    Some((
        resource,
        &path[resource.len() + 1..resource.len() + 1 + place.len()],
        after,
    ))
}

/// The resource a Legacy script channel names: FXServer prints a script's output on
/// `script:<resource>`, cut at its width.
fn script_channel(channel: Option<&str>) -> Option<&str> {
    channel.and_then(|channel| channel.strip_prefix("script:"))
}

/// `'name'` at the start of `text`, and what follows it.
fn quoted(text: &str, quote: char) -> Option<(&str, &str)> {
    let rest = text.strip_prefix(quote)?;
    rest.split_once(quote)
}

fn script_error(parsed: &Parsed<'_>) -> Option<Hit> {
    // `LuaScriptRuntime.cpp`: `ScriptTrace("^1SCRIPT ERROR: %s^7\n", err)`. cfx-server writes the
    // same error at level critical without the words, on the resource's channel (measured).
    let error = match parsed.text.strip_prefix("SCRIPT ERROR: ") {
        Some(error) => error,
        None if matches!(parsed.level, Some(Level::Error | Level::Critical)) => parsed.text,
        None => return None,
    };
    match chunk(error) {
        Some((resource, place, message)) => {
            let owner = script_channel(parsed.channel)
                .or(parsed.channel.filter(|_| parsed.level.is_some()))
                .unwrap_or(resource);
            Some(hit(
                ConsoleRule::ScriptError,
                Some(owner),
                Some(place),
                Some(message),
            ))
        }
        None if parsed.text.starts_with("SCRIPT ERROR: ") => Some(hit(
            ConsoleRule::ScriptError,
            script_channel(parsed.channel),
            None,
            Some(error),
        )),
        None => None,
    }
}

fn script_load(text: &str) -> Option<Hit> {
    // `LuaScriptRuntime.cpp`: `Error parsing script %s in resource %s`, `Error loading script %s in
    // resource %s`.
    for prefix in ["Error parsing script ", "Error loading script "] {
        if let Some(rest) = text.strip_prefix(prefix)
            && let Some((file, resource)) = rest.rsplit_once(" in resource ")
        {
            return Some(hit(ConsoleRule::ScriptLoad, Some(resource), Some(file), None));
        }
    }
    // cfx-server (measured): `Unable to read Lua script @resource/file.lua`.
    let path = text.strip_prefix("Unable to read Lua script @")?;
    let (resource, file) = path.split_once('/').unwrap_or((path, ""));
    Some(hit(ConsoleRule::ScriptLoad, Some(resource), Some(file), None))
}

fn resources(parsed: &Parsed<'_>) -> Option<Hit> {
    let text = parsed.text;
    // FXServer 35245 (measured, on `citizen-server-impl`): `Couldn't start resource x.`,
    // `Couldn't find resource x.`; a missing category is no resource.
    if let Some(name) = text.strip_prefix("Couldn't start resource ") {
        return Some(hit(
            ConsoleRule::ResourceStartFailed,
            Some(name.trim_end_matches('.')),
            None,
            None,
        ));
    }
    if let Some(name) = text.strip_prefix("Couldn't find resource ") {
        if name.starts_with("category ") {
            return None;
        }
        let name = name.trim_end_matches('.');
        return Some(hit(ConsoleRule::ResourceNotFound, None, Some(name), None));
    }
    // cfx-server (measured): `Resource 'x' uses the deprecated 'stream/' folder. …`.
    if let Some(rest) = text.strip_prefix("Resource ")
        && let Some((name, after)) = quoted(rest, '\'')
    {
        if after.starts_with(" uses the deprecated 'stream/' folder") {
            return Some(hit(ConsoleRule::StreamFolder, Some(name), None, None));
        }
        // `Resource 'x' references data file 'f' of type 'T' that does not exist.`
        if let Some(rest) = after.strip_prefix(" references data file ")
            && let Some((file, after)) = quoted(rest, '\'')
            && after.ends_with("that does not exist.")
        {
            let kind = after
                .strip_prefix(" of type ")
                .and_then(|rest| quoted(rest, '\''))
                .map(|(kind, _)| kind);
            return Some(hit(ConsoleRule::DataFileMissing, Some(name), Some(file), kind));
        }
    }
    None
}

fn engine(text: &str) -> Option<Hit> {
    // cfx-server (measured): `Command kick is already registered.`
    if let Some(rest) = text.strip_prefix("Command ")
        && let Some(command) = rest.strip_suffix(" is already registered.")
    {
        return Some(hit(ConsoleRule::CommandTaken, None, Some(command), None));
    }
    // cfx-server (measured): `No runtime found for vendor/dataset/ipls.json`.
    if let Some(file) = text.strip_prefix("No runtime found for ") {
        return Some(hit(ConsoleRule::NoRuntime, None, Some(file), None));
    }
    // cfx-server (measured): `Replicated state bag global X key / data is too long. … Key: 19,
    // Data: 2173`.
    if let Some(rest) = text.strip_prefix("Replicated state bag ")
        && let Some((bag, after)) = rest.split_once(" key / data is too long")
    {
        let sizes = after
            .rsplit_once(" Key: ")
            .map(|(_, sizes)| format!("Key: {sizes}"));
        return Some(hit(
            ConsoleRule::StateBagTooLarge,
            None,
            Some(bag),
            sizes.as_deref(),
        ));
    }
    // cfx-server (measured): `SetPlayerCullingRadius is deprecated and has no effect. …`.
    if let Some((native, _)) = text.split_once(" is deprecated and has no effect")
        && !native.contains(' ')
    {
        return Some(hit(ConsoleRule::DeprecatedNative, None, Some(native), None));
    }
    // cfx-server (measured): `Native SetPlayerRoutingBucket expected an integer but got a string. …`.
    if let Some(rest) = text.strip_prefix("Native ")
        && let Some((native, expected)) = rest.split_once(" expected ")
    {
        let expected = expected.split_once(". ").map_or(expected, |(first, _)| first);
        return Some(hit(
            ConsoleRule::NativeArgument,
            None,
            Some(native),
            Some(expected.trim_end_matches('.')),
        ));
    }
    // cfx-server (measured): `Increasing size of pool "CMoveObject" is not allowed.`
    if let Some(rest) = text.strip_prefix("Increasing size of pool ")
        && let Some((pool, _)) = quoted(rest, '"')
    {
        return Some(hit(ConsoleRule::PoolSize, None, Some(pool), None));
    }
    None
}

fn server(text: &str) -> Option<Hit> {
    // cfx-server (measured): `Error while executing a command from the config, Line: <line>,
    // Error: <error>`.
    if let Some(rest) = text.strip_prefix("Error while executing a command from the config, Line: ") {
        let (line, error) = rest.rsplit_once(", Error: ").unwrap_or((rest, ""));
        return Some(hit(ConsoleRule::ConfigCommand, None, Some(line), Some(error)));
    }
    // `GameServer.cpp`: `Server list query returned an error: %s`.
    if let Some(error) = text.strip_prefix("Server list query returned an error: ") {
        let error = error.split_once(" - ").map_or(error, |(first, _)| first);
        return Some(hit(ConsoleRule::ListingUnreachable, None, None, Some(error)));
    }
    // cfx-server (measured): `A valid license check is required to run this server. No
    // sv_licenseKey specified.`
    if text.starts_with("A valid license check is required to run this server") {
        return Some(hit(ConsoleRule::LicenseMissing, None, None, None));
    }
    None
}

/// What `line`, its colours removed, says of a fault, if anything.
pub fn read(line: &str) -> Option<Hit> {
    let parsed = parse(line);
    script_error(&parsed)
        .or_else(|| script_load(parsed.text))
        .or_else(|| resources(&parsed))
        .or_else(|| engine(parsed.text))
        .or_else(|| server(parsed.text))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENHANCED: &str = include_str!("findings/enhanced.log");

    type Found = (ConsoleRule, Option<String>, Option<String>, Option<String>);

    fn found(line: &str) -> Option<Found> {
        read(line).map(|hit| (hit.rule, hit.resource, hit.subject, hit.detail))
    }

    #[test]
    fn both_shapes_of_line_are_read_into_their_level_channel_and_text() {
        assert_eq!(
            parse("[04-12-2026 09:11:19] [    info] [         Sensity] message"),
            Parsed {
                level: Some(Level::Info),
                channel: Some("Sensity"),
                text: "message"
            }
        );
        assert_eq!(
            parse("[   error] [                ] Command kick is already registered."),
            Parsed {
                level: Some(Level::Error),
                channel: None,
                text: "Command kick is already registered."
            },
            "without the date"
        );
        assert_eq!(
            parse("[citizen-server-impl] Couldn't start resource bank."),
            Parsed {
                level: None,
                channel: Some("citizen-server-impl"),
                text: "Couldn't start resource bank."
            }
        );
        assert_eq!(
            parse("[               error] a resource named error"),
            Parsed {
                level: None,
                channel: Some("error"),
                text: "a resource named error"
            },
            "a level is one only before a channel"
        );
        assert_eq!(parse("plain text").text, "plain text");
    }

    #[test]
    fn every_line_measured_on_fivem_enhanced_finds_its_rule() {
        let rules: Vec<ConsoleRule> = ENHANCED
            .lines()
            .map(|line| read(line).unwrap_or_else(|| panic!("nothing for {line}")).rule)
            .collect();

        assert_eq!(
            rules,
            [
                ConsoleRule::ScriptError,
                ConsoleRule::ScriptError,
                ConsoleRule::ScriptLoad,
                ConsoleRule::CommandTaken,
                ConsoleRule::NoRuntime,
                ConsoleRule::StateBagTooLarge,
                ConsoleRule::DeprecatedNative,
                ConsoleRule::StreamFolder,
                ConsoleRule::PoolSize,
                ConsoleRule::ConfigCommand,
                ConsoleRule::ListingUnreachable,
                ConsoleRule::DataFileMissing,
                ConsoleRule::NativeArgument,
            ]
        );
    }

    #[test]
    fn each_rule_takes_the_resource_and_the_subject_the_line_names() {
        let lines: Vec<&str> = ENHANCED.lines().collect();
        assert_eq!(
            found(lines[0]),
            Some((
                ConsoleRule::ScriptError,
                Some("Sensity".to_owned()),
                Some("src/enums/aesthetic/Tattoo.lua:69".to_owned()),
                Some("attempt to compare nil with number".to_owned())
            )),
            "the channel names the resource with its case"
        );
        assert_eq!(
            found(lines[2]),
            Some((
                ConsoleRule::ScriptLoad,
                Some("http-handler-remover".to_owned()),
                Some("NativeRewriter.lua".to_owned()),
                None
            )),
            "the script's resource, not the channel's"
        );
        assert_eq!(
            found(lines[3]).map(|hit| hit.2),
            Some(Some("open_npc_stock".to_owned()))
        );
        assert_eq!(
            found(lines[5]),
            Some((
                ConsoleRule::StateBagTooLarge,
                None,
                Some("global DiamondsCasino:Peds".to_owned()),
                Some("Key: 19, Data: 2173".to_owned())
            ))
        );
        assert_eq!(found(lines[7]).map(|hit| hit.1), Some(Some("Sensity".to_owned())));
        assert_eq!(
            found(lines[8]).map(|hit| hit.2),
            Some(Some("CMoveObject".to_owned()))
        );
        assert_eq!(
            found(lines[9]),
            Some((
                ConsoleRule::ConfigCommand,
                None,
                Some("sv_requestParanoia 2".to_owned()),
                Some("Command not found (sv_requestparanoia)".to_owned())
            ))
        );
        assert_eq!(
            found(lines[10]).map(|hit| hit.3),
            Some(Some(
                "Cfx failed to reach the server at 203.0.113.10:30120".to_owned()
            ))
        );
        assert_eq!(
            found(lines[11]),
            Some((
                ConsoleRule::DataFileMissing,
                Some("Sensity".to_owned()),
                Some(
                    "src/components/world/static-emitters/audio/sensity_static_emitters_game.dat".to_owned()
                ),
                Some("AUDIO_GAMEDATA".to_owned())
            ))
        );
        assert_eq!(
            found(lines[12]),
            Some((
                ConsoleRule::NativeArgument,
                None,
                Some("SetPlayerRoutingBucket".to_owned()),
                Some("an integer but got a string".to_owned())
            ))
        );
    }

    #[test]
    fn the_legacy_lines_of_fivems_sources_and_of_fxserver_35245_find_their_rule() {
        assert_eq!(
            found(
                "[      script:garage] SCRIPT ERROR: @garage/server/main.lua:88: attempt to index a nil value (local 'veh')"
            ),
            Some((
                ConsoleRule::ScriptError,
                Some("garage".to_owned()),
                Some("server/main.lua:88".to_owned()),
                Some("attempt to index a nil value (local 'veh')".to_owned())
            ))
        );
        assert_eq!(
            found("[     script:garage] SCRIPT ERROR: error object is not a string"),
            Some((
                ConsoleRule::ScriptError,
                Some("garage".to_owned()),
                None,
                Some("error object is not a string".to_owned())
            ))
        );
        assert_eq!(
            found("[ c-scripting-core] Error parsing script @bank/server.lua in resource bank"),
            Some((
                ConsoleRule::ScriptLoad,
                Some("bank".to_owned()),
                Some("@bank/server.lua".to_owned()),
                None
            ))
        );
        assert_eq!(
            found("[ citizen-server-impl] Couldn't start resource bank."),
            Some((
                ConsoleRule::ResourceStartFailed,
                Some("bank".to_owned()),
                None,
                None
            ))
        );
        assert_eq!(
            found("[ citizen-server-impl] Couldn't find resource nursery."),
            Some((
                ConsoleRule::ResourceNotFound,
                None,
                Some("nursery".to_owned()),
                None
            ))
        );
        assert_eq!(
            found("[ citizen-server-impl] Couldn't find resource category [maps]."),
            None
        );
        assert_eq!(
            found("[ citizen-server-impl] Server list query returned an error: Couldn't resolve host"),
            Some((
                ConsoleRule::ListingUnreachable,
                None,
                None,
                Some("Couldn't resolve host".to_owned())
            ))
        );
        assert_eq!(
            found(
                "[svadhesive] A valid license check is required to run this server. No sv_licenseKey specified."
            ),
            Some((ConsoleRule::LicenseMissing, None, None, None))
        );
    }

    #[test]
    fn ordinary_lines_and_look_alikes_find_nothing() {
        for line in [
            "[           resources] Started resource chat",
            "[    script:chat] @chat/sv.lua:3: printed on purpose",
            "[04-12-2026 09:11:19] [    info] [         Sensity] @sensity/a.lua:1: an info line",
            "[ citizen-server-impl] server thread hitch warning: timer interval of 212 milliseconds",
            "[    script:shop] Resource 'x' is fine",
            "[    script:shop] The car is deprecated and has no effect on anything",
            "",
        ] {
            assert_eq!(read(line), None, "{line}");
        }
    }

    #[test]
    fn what_is_kept_of_a_line_is_cut_short() {
        let long = format!("Command {} is already registered.", "x".repeat(400));

        let hit = read(&long).unwrap();

        assert_eq!(hit.subject.unwrap().chars().count(), MAX_PART + 1);
        assert_eq!(example(&long).chars().count(), MAX_TEXT + 1);
    }
}
