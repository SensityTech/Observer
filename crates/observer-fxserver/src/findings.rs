//! The lines of FXServer's console that point at a fault, read in each shape FXServer prints:
//! `[channel] text` as FXServer for FiveM Legacy and RedM does, its channel right-aligned in
//! brackets and cut at twenty characters; `[hh:mm:ss] [level] [channel] text` as cfx-server for
//! FiveM Enhanced prints on its output, the channel cut at sixteen, a resource's lines on its bare
//! name and the server's own on `citizen-server-i` (measured on build 180, 2026-12-06); and
//! `[date] [level] [channel] text` as cfx-server writes its log, the server's channel left empty
//! (measured on the user's cfx-server, 2026-12-04).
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
            // `warn` on cfx-server's output, `warning` in its log (both measured).
            "warn" | "warning" => Self::Warning,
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

/// cfx-server's own channel on its output, `citizen-server-impl` cut at sixteen characters.
const SERVER_CHANNEL: &str = "citizen-server-i";

/// `dd-mm-yyyy hh:mm:ss` as cfx-server dates its log, `hh:mm:ss` as it stamps its output.
fn is_stamp(text: &str) -> bool {
    ["00-00-0000 00:00:00", "00:00:00"].iter().any(|shape| {
        text.len() == shape.len()
            && text.bytes().zip(shape.bytes()).all(|(byte, want)| match want {
                b'0' => byte.is_ascii_digit(),
                _ => byte == want,
            })
    })
}

/// Reads a line with its colours already removed.
pub fn parse(line: &str) -> Parsed<'_> {
    let stamped = bracket(line)
        .filter(|(stamp, _)| is_stamp(stamp))
        .map(|(_, rest)| rest);
    let rest = stamped.unwrap_or(line);
    // Unstamped, a level is one only when it is known and a channel follows it: a Legacy channel
    // could be named `error`.
    if let Some((word, after)) = bracket(rest)
        && after.starts_with('[')
        && let Some((channel, text)) = bracket(after)
        && (stamped.is_some() || Level::of(word).is_some())
    {
        return Parsed {
            level: Level::of(word),
            channel: (!channel.is_empty() && channel != SERVER_CHANNEL).then_some(channel),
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

/// The resource a script error belongs to: the one its channel names, unless the channel was cut at
/// its width (twenty characters on FXServer, sixteen on cfx-server's output) and the chunk names
/// that resource in full.
fn owner<'a>(parsed: &Parsed<'a>, resource: &'a str) -> &'a str {
    let Some(channel) = parsed.channel else {
        return resource;
    };
    let (name, width) = match (parsed.level, script_channel(Some(channel))) {
        (Some(_), _) => (channel, 16),
        (None, Some(name)) => (name, 20),
        (None, None) => return resource,
    };
    let cut = channel.len() == width
        && resource.len() > name.len()
        && resource
            .get(..name.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(name));
    if cut { resource } else { name }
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
        Some((resource, place, message)) => Some(hit(
            ConsoleRule::ScriptError,
            Some(owner(parsed, resource)),
            Some(place),
            Some(message),
        )),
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
    fn cfx_servers_output_gives_its_level_and_channel_and_its_own_channel_counts_as_none() {
        // As cfx-server build 180 printed them on stdout on 2026-12-06, colours included.
        let scanning = "\u{1b}[32m[18:50:09] [ info]\u{1b}[0m \u{1b}[38;5;133m[citizen-server-i]\u{1b}[0m \u{1b}[0mScanning resources\u{1b}[0m";
        let refused = "\u{1b}[91m[18:50:09] [error]\u{1b}[0m \u{1b}[38;5;133m[citizen-server-i]\u{1b}[0m \u{1b}[0mA valid license check is required to run this server. No sv_licenseKey specified.\u{1b}[0m";
        let output = |raw: &str| crate::console::plain(&crate::console::sanitize(raw));
        let scanning = output(scanning);
        let refused = output(refused);

        assert_eq!(
            parse(&scanning),
            Parsed {
                level: Some(Level::Info),
                channel: None,
                text: "Scanning resources"
            }
        );
        assert_eq!(parse(&refused).level, Some(Level::Error));
        assert_eq!(
            found(&refused),
            Some((ConsoleRule::LicenseMissing, None, None, None))
        );
        assert_eq!(
            parse("[19:15:02] [ info] [        labprint] labprint says hello"),
            Parsed {
                level: Some(Level::Info),
                channel: Some("labprint"),
                text: "labprint says hello"
            },
            "a resource prints on its bare name"
        );
        assert_eq!(
            parse("[19:15:02] [ warn] [citizen-server-i] x").level,
            Some(Level::Warning)
        );
        assert_eq!(
            parse("[19:15:02] [ crit] [         Sensity] x"),
            Parsed {
                level: None,
                channel: Some("Sensity"),
                text: "x"
            },
            "after a stamp, an unknown level still stands before the channel"
        );
    }

    /// A line of cfx-server's log in the shape of its output: the time alone, `warn`, and the
    /// server's channel named. The output's word for `critical` is not measured: kept as the log
    /// has it.
    fn as_output(line: &str) -> String {
        let (stamp, rest) = bracket(line).unwrap();
        let (level, rest) = bracket(rest).unwrap();
        let (channel, text) = bracket(rest).unwrap();
        let level = if level == "warning" { "warn" } else { level };
        let channel = if channel.is_empty() {
            SERVER_CHANNEL
        } else {
            channel
        };
        format!("[{}] [{level:>5}] [{channel:>16}] {text}", &stamp[11..])
    }

    #[test]
    fn every_line_of_cfx_servers_log_reads_the_same_in_the_shape_of_its_output() {
        for line in ENHANCED.lines() {
            let output = as_output(line);
            assert_eq!(found(&output), found(line), "{output}");
        }
    }

    #[test]
    fn a_channel_cut_at_its_width_gives_way_to_the_resource_the_chunk_names_in_full() {
        let owner = |line: &str| found(line).and_then(|hit| hit.1);

        assert_eq!(
            owner("[script:http-handler-] SCRIPT ERROR: @http-handler-remover/server.lua:3: boom"),
            Some("http-handler-remover".to_owned())
        );
        assert_eq!(
            owner("[12:00:00] [critical] [long-resource-na] @long-resource-name/a.lua:1: boom"),
            Some("long-resource-name".to_owned())
        );
        assert_eq!(
            owner("[12:00:00] [critical] [            bank] @bank-utils/init.lua:1: boom"),
            Some("bank".to_owned()),
            "a resource running another's file keeps its error"
        );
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
            "[18:50:09] [ info] [citizen-server-i] Scanning resources",
            "[18:50:09] [ info] [citizen-server-i] Found 3 resources",
            "[19:15:02] [ info] [citizen-server-i] Started resource labprint",
            "[19:15:02] [ info] [        labprint] labprint says hello",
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
