//! txAdmin's players database, read and checked whole before anything is written: one malformed
//! file is refused rather than half imported. Players and bans are read; notes, warnings and
//! whitelist entries are skipped as they stream past.
//!
//! The file is read as a stream, each player turned into a [`Record`] and each ban into a
//! [`BanRecord`] as they come, their strings and lists capped: what Observer holds stays in
//! proportion to what it keeps, whatever the file holds. The folder it is in can be written by
//! FXServer's resources. The format is txAdmin's `DatabaseDataType`
//! (`core/modules/Database/databaseTypes.ts`), versions 4 and 5.

use std::fmt;
use std::io::{BufReader, Read};
use std::path::Path;

use jiff::Timestamp;
use observer_domain::bans::{MAX_REASON_CHARS, imported_line, parse_ban_code};
use observer_domain::players::{IdentifierKind, Identifiers, PlayersFileProblem, clean_name};
use observer_store::bans::LICENSE;
use serde::Deserialize;
use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};

use crate::host_file::{HostFileProblem, open_local};

/// More than any server's players database: txAdmin keeps about 1 KiB per player.
const MAX_BYTES: u64 = 512 * 1024 * 1024;
const MAX_PLAYERS: usize = 1_000_000;
/// Identifiers and tokens kept per player; FiveM shows about twenty.
const MAX_IDS: usize = 64;
/// No identifier, token or licence is longer; a name longer is cut by [`clean_name`] anyway.
const MAX_STRING_BYTES: usize = 1024;
/// A century, in minutes: more is not play time.
const MAX_MINUTES: f64 = 100.0 * 365.25 * 24.0 * 60.0;
/// The versions whose players have `ids` and `hwids`.
const VERSIONS: [u64; 2] = [4, 5];
/// Bans and warnings, as many as players at most.
const MAX_ACTIONS: usize = MAX_PLAYERS;
/// txAdmin's admin names are 3 to 20 characters long.
const MAX_AUTHOR_CHARS: usize = 64;

/// A player of the file, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Record {
    pub(super) license: String,
    pub(super) name: Option<String>,
    pub(super) play_ms: i64,
    pub(super) joined: Timestamp,
    pub(super) last: Timestamp,
    pub(super) others: Vec<(IdentifierKind, String)>,
}

/// A ban of the file, checked: `type` `ban` in txAdmin's actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BanRecord {
    /// The id txAdmin gave it, in Observer's code form: `B1AB-7XQ2`.
    pub(crate) id: String,
    /// The first licence it holds, `license:` and its hex.
    pub(crate) license: Option<String>,
    /// Every identifier and token it holds, as a ban stores them.
    pub(crate) held: Vec<(String, String)>,
    pub(crate) name: Option<String>,
    pub(crate) reason: String,
    pub(crate) by: String,
    pub(crate) at: Timestamp,
    /// `None` for a permanent ban.
    pub(crate) ends_at: Option<Timestamp>,
    /// When and by whom txAdmin revoked it.
    pub(crate) lifted: Option<(Timestamp, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Parsed {
    pub(super) bytes: u64,
    pub(super) records: Vec<Record>,
    /// Players without a valid licence.
    pub(super) invalid: u64,
    pub(super) bans: Vec<BanRecord>,
    /// Bans that could not be read.
    pub(super) bans_invalid: u64,
}

/// Reads the file at `path`, a regular local file of at most 512 MiB, and checks every player.
/// Dates are clamped to `now`, so that one in the future cannot make a profile or a link immortal.
pub(super) fn read(path: &Path, now: Timestamp) -> Result<Parsed, PlayersFileProblem> {
    let (file, metadata) = open_local(path).map_err(|problem| match problem {
        HostFileProblem::NotLocal => PlayersFileProblem::NotLocal,
        HostFileProblem::Missing => PlayersFileProblem::Missing,
        HostFileProblem::NotAFile => PlayersFileProblem::NotAFile,
        HostFileProblem::Unreadable => PlayersFileProblem::Unreadable,
    })?;
    if metadata.len() > MAX_BYTES {
        return Err(PlayersFileProblem::TooLarge);
    }
    let mut source = serde_json::Deserializer::from_reader(BufReader::new(file.take(MAX_BYTES)));
    let database = DatabaseSeed { now }.deserialize(&mut source).map_err(|error| {
        if error.is_io() {
            PlayersFileProblem::Unreadable
        } else if error.to_string().starts_with(TOO_MANY) {
            PlayersFileProblem::TooLarge
        } else {
            PlayersFileProblem::NotPlayersDatabase
        }
    })?;
    source.end().map_err(|_| PlayersFileProblem::NotPlayersDatabase)?;
    let Database {
        version,
        records,
        invalid,
        bans,
        bans_invalid,
    } = database;
    match version {
        Some(version) if VERSIONS.contains(&version) => Ok(Parsed {
            bytes: metadata.len(),
            records,
            invalid,
            bans,
            bans_invalid,
        }),
        Some(_) => Err(PlayersFileProblem::UnsupportedVersion),
        None => Err(PlayersFileProblem::NotPlayersDatabase),
    }
}

const TOO_MANY: &str = "more players than";

struct Database {
    version: Option<u64>,
    records: Vec<Record>,
    invalid: u64,
    bans: Vec<BanRecord>,
    bans_invalid: u64,
}

/// The top-level object: its `version`, and its `players` and `actions` turned into records as
/// they come, in whichever order the file has them: txAdmin writes the actions first.
struct DatabaseSeed {
    now: Timestamp,
}

impl<'de> DeserializeSeed<'de> for DatabaseSeed {
    type Value = Database;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for DatabaseSeed {
    type Value = Database;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("txAdmin's players database")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut version = None;
        let mut players = None;
        let mut actions = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "version" => version = Some(map.next_value::<u64>()?),
                "players" => players = Some(map.next_value_seed(PlayersSeed { now: self.now })?),
                "actions" => actions = Some(map.next_value_seed(ActionsSeed { now: self.now })?),
                _ => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        let (records, invalid) = players.ok_or_else(|| serde::de::Error::missing_field("players"))?;
        let (bans, bans_invalid) = actions.unwrap_or_default();
        Ok(Database {
            version,
            records,
            invalid,
            bans,
            bans_invalid,
        })
    }
}

struct ActionsSeed {
    now: Timestamp,
}

impl<'de> DeserializeSeed<'de> for ActionsSeed {
    type Value = (Vec<BanRecord>, u64);

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for ActionsSeed {
    type Value = (Vec<BanRecord>, u64);

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a list of actions")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut bans = Vec::new();
        let mut invalid = 0;
        let mut seen = 0;
        while let Some(action) = seq.next_element::<Action>()? {
            seen += 1;
            if seen > MAX_ACTIONS {
                return Err(serde::de::Error::custom(format!("{TOO_MANY} {MAX_ACTIONS}")));
            }
            if action.kind.0.as_deref() != Some("ban") {
                continue;
            }
            match ban_record(&action, self.now) {
                Some(ban) => bans.push(ban),
                None => invalid += 1,
            }
        }
        Ok((bans, invalid))
    }
}

struct PlayersSeed {
    now: Timestamp,
}

impl<'de> DeserializeSeed<'de> for PlayersSeed {
    type Value = (Vec<Record>, u64);

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for PlayersSeed {
    type Value = (Vec<Record>, u64);

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a list of players")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut records = Vec::new();
        let mut invalid = 0;
        while let Some(entry) = seq.next_element::<Entry>()? {
            if records.len() + usize::try_from(invalid).unwrap_or(usize::MAX) >= MAX_PLAYERS {
                return Err(serde::de::Error::custom(format!("{TOO_MANY} {MAX_PLAYERS}")));
            }
            match record(&entry, self.now) {
                Some(record) => records.push(record),
                None => invalid += 1,
            }
        }
        Ok((records, invalid))
    }
}

/// A player as txAdmin writes it, each field taken only if it has the expected type.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    #[serde(default)]
    license: Text,
    #[serde(default)]
    ids: Texts,
    #[serde(default)]
    hwids: Texts,
    #[serde(default)]
    display_name: Text,
    #[serde(default)]
    play_time: Number,
    #[serde(default)]
    ts_joined: Number,
    #[serde(default)]
    ts_last_connection: Number,
}

/// An action as txAdmin writes it, each field taken only if it has the expected type.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Action {
    #[serde(default, rename = "type")]
    kind: Text,
    #[serde(default)]
    id: Text,
    #[serde(default)]
    ids: Texts,
    #[serde(default)]
    hwids: Texts,
    /// `false` for identifiers banned by hand.
    #[serde(default)]
    player_name: Text,
    #[serde(default)]
    reason: Line,
    #[serde(default)]
    author: Line,
    #[serde(default)]
    timestamp: Number,
    /// A date, or `false` for a permanent ban.
    #[serde(default)]
    expiration: Expiration,
    #[serde(default)]
    revocation: Revocation,
}

/// A string of at most [`MAX_STRING_BYTES`]; anything else is skipped as it streams past.
#[derive(Default)]
struct Text(Option<String>);

/// A string cut to its first [`MAX_STRING_BYTES`], for a text that may run long.
#[derive(Default)]
struct Line(Option<String>);

#[derive(Default)]
enum Expiration {
    #[default]
    Unreadable,
    /// `false`: a permanent ban.
    Never,
    /// Seconds.
    At(f64),
}

/// `{ timestamp, author }`, both null while the action stands.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Revocation {
    timestamp: Number,
    author: Line,
}

/// The first [`MAX_IDS`] strings of a list.
#[derive(Default)]
struct Texts(Vec<String>);

#[derive(Default)]
struct Number(Option<f64>);

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer
            .deserialize_any(Lenient::Text)
            .map(|value| match value {
                Found::Text(text) => Self(Some(text)),
                _ => Self(None),
            })
    }
}

impl<'de> Deserialize<'de> for Number {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer
            .deserialize_any(Lenient::Number)
            .map(|value| match value {
                Found::Number(number) => Self(Some(number)),
                _ => Self(None),
            })
    }
}

impl<'de> Deserialize<'de> for Line {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer
            .deserialize_any(Lenient::Line)
            .map(|value| match value {
                Found::Text(text) => Self(Some(text)),
                _ => Self(None),
            })
    }
}

impl<'de> Deserialize<'de> for Expiration {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer
            .deserialize_any(Lenient::Expiration)
            .map(|value| match value {
                Found::Number(seconds) => Self::At(seconds),
                Found::False => Self::Never,
                _ => Self::Unreadable,
            })
    }
}

impl<'de> Deserialize<'de> for Texts {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer
            .deserialize_any(Lenient::Texts)
            .map(|value| match value {
                Found::Texts(texts) => Self(texts),
                _ => Self(Vec::new()),
            })
    }
}

/// What a field was expected to be.
#[derive(Clone, Copy)]
enum Lenient {
    Text,
    Line,
    Number,
    Expiration,
    Texts,
}

enum Found {
    Text(String),
    Number(f64),
    Texts(Vec<String>),
    False,
    Nothing,
}

impl<'de> Visitor<'de> for Lenient {
    type Value = Found;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }

    fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Found, E> {
        Ok(match self {
            Self::Text if text.len() <= MAX_STRING_BYTES => Found::Text(text.to_owned()),
            Self::Line => {
                let mut end = text.len().min(MAX_STRING_BYTES);
                while !text.is_char_boundary(end) {
                    end -= 1;
                }
                Found::Text(text[..end].to_owned())
            }
            _ => Found::Nothing,
        })
    }

    #[expect(clippy::cast_precision_loss, reason = "dates and minutes are far below 2^52")]
    fn visit_u64<E: serde::de::Error>(self, number: u64) -> Result<Found, E> {
        Ok(match self {
            Self::Number | Self::Expiration => Found::Number(number as f64),
            _ => Found::Nothing,
        })
    }

    #[expect(clippy::cast_precision_loss, reason = "dates and minutes are far below 2^52")]
    fn visit_i64<E: serde::de::Error>(self, number: i64) -> Result<Found, E> {
        Ok(match self {
            Self::Number | Self::Expiration => Found::Number(number as f64),
            _ => Found::Nothing,
        })
    }

    fn visit_f64<E: serde::de::Error>(self, number: f64) -> Result<Found, E> {
        Ok(match self {
            Self::Number | Self::Expiration => Found::Number(number),
            _ => Found::Nothing,
        })
    }

    fn visit_bool<E: serde::de::Error>(self, value: bool) -> Result<Found, E> {
        Ok(match (self, value) {
            (Self::Expiration, false) => Found::False,
            _ => Found::Nothing,
        })
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<Found, E> {
        Ok(Found::Nothing)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Found, A::Error> {
        let mut texts = Vec::new();
        loop {
            if matches!(self, Self::Texts) && texts.len() < MAX_IDS {
                match seq.next_element::<Text>()? {
                    Some(Text(Some(text))) => texts.push(text),
                    Some(Text(None)) => {}
                    None => break,
                }
            } else if seq.next_element::<IgnoredAny>()?.is_none() {
                break;
            }
        }
        Ok(match self {
            Self::Texts => Found::Texts(texts),
            _ => Found::Nothing,
        })
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Found, A::Error> {
        while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
        Ok(Found::Nothing)
    }
}

/// A date in seconds as txAdmin writes them, within reason.
fn seconds(value: Option<f64>) -> Option<Timestamp> {
    value
        .filter(|seconds| seconds.is_finite() && *seconds > 0.0 && *seconds < 2.0e11)
        .and_then(|seconds| {
            #[expect(clippy::cast_possible_truncation, reason = "within the range checked above")]
            Timestamp::from_second(seconds.floor() as i64).ok()
        })
}

/// A ban, or `None` when it lacks what txAdmin always writes: an id, something to hold, a
/// reason, an author, a date, an expiration, and a revocation either whole or empty.
fn ban_record(action: &Action, now: Timestamp) -> Option<BanRecord> {
    let id = parse_ban_code(action.id.0.as_deref()?)?;
    let reason = imported_line(action.reason.0.as_deref()?, MAX_REASON_CHARS)?;
    let by = imported_line(action.author.0.as_deref()?, MAX_AUTHOR_CHARS)?;
    let at = seconds(action.timestamp.0)?.min(now);
    let ends_at = match action.expiration {
        Expiration::Unreadable => return None,
        Expiration::Never => None,
        Expiration::At(expiration) => Some(seconds(Some(expiration))?),
    };
    let lifted = match (
        action.revocation.timestamp.0,
        action.revocation.author.0.as_deref(),
    ) {
        (None, None) => None,
        (Some(when), Some(author)) => Some((
            seconds(Some(when))?.min(now),
            imported_line(author, MAX_AUTHOR_CHARS)?,
        )),
        _ => return None,
    };
    let mut license = None;
    let mut held = Vec::new();
    // One by one: a ban typed by hand in txAdmin may hold several licences.
    for id in &action.ids.0 {
        let parsed = Identifiers::parse([id.as_str()], []);
        if let Some(found) = parsed.license {
            if let Some(hex) = found.strip_prefix("license:") {
                held.push((LICENSE.to_owned(), hex.to_owned()));
            }
            license.get_or_insert(found);
        }
        held.extend(
            parsed
                .others
                .into_iter()
                .map(|other| (other.kind.as_str().to_owned(), other.value)),
        );
    }
    let tokens = Identifiers::parse([], action.hwids.0.iter().map(String::as_str));
    held.extend(
        tokens
            .others
            .into_iter()
            .map(|token| (token.kind.as_str().to_owned(), token.value)),
    );
    held.sort();
    held.dedup();
    if held.is_empty() {
        return None;
    }
    Some(BanRecord {
        id,
        license,
        held,
        name: action.player_name.0.as_deref().and_then(clean_name),
        reason,
        by,
        at,
        ends_at,
        lifted,
    })
}

fn record(entry: &Entry, now: Timestamp) -> Option<Record> {
    let license = entry.license.0.as_deref()?.trim().to_ascii_lowercase();
    let hex = license.strip_prefix("license:").unwrap_or(&license);
    if hex.len() != 40 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let license = format!("license:{hex}");
    #[expect(
        clippy::cast_possible_truncation,
        reason = "below a century of minutes, checked just before"
    )]
    let play_ms = match entry
        .play_time
        .0
        .filter(|minutes| minutes.is_finite() && *minutes > 0.0)
    {
        Some(minutes) if minutes <= MAX_MINUTES => (minutes.floor() as i64) * 60_000,
        Some(_) => return None,
        None => 0,
    };
    let date = |value: &Number| seconds(value.0).map(|at| at.min(now));
    let (joined, last) = match (date(&entry.ts_joined), date(&entry.ts_last_connection)) {
        (Some(joined), Some(last)) => (joined.min(last), joined.max(last)),
        (Some(one), None) | (None, Some(one)) => (one, one),
        (None, None) => (now, now),
    };
    let ids = entry
        .ids
        .0
        .iter()
        .map(|id| id.trim())
        .filter(|id| !id.eq_ignore_ascii_case(&license) && !id.to_ascii_lowercase().starts_with("ip:"));
    let shown = Identifiers::parse(ids, entry.hwids.0.iter().map(String::as_str));
    Some(Record {
        license,
        name: entry.display_name.0.as_deref().and_then(clean_name),
        play_ms,
        joined,
        last,
        others: shown
            .others
            .into_iter()
            .map(|identifier| (identifier.kind, identifier.value))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::{Value, json};

    use super::*;

    const HEX: &str = "0123456789abcdef0123456789abcdef01234567";

    fn now() -> Timestamp {
        "2026-10-31T12:00:00Z".parse().unwrap()
    }

    fn written(database: &Value) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("playersDB.json");
        fs::write(&path, database.to_string()).unwrap();
        (dir, path)
    }

    fn player() -> Value {
        json!({
            "license": HEX,
            "ids": [format!("license:{HEX}"), "discord:123456789012345678", "ip:192.0.2.7", "steam:x", "license2:ffffffffffffffffffffffffffffffffffffffff"],
            "hwids": [format!("4:{}", "ab".repeat(32)), "bad"],
            "displayName": "Ada\u{202E}",
            "pureName": "ada",
            "playTime": 125,
            "tsJoined": 1_700_000_000,
            "tsLastConnection": 1_760_000_000,
            "notes": { "text": "never read", "lastAdmin": null, "tsLastEdit": null },
        })
    }

    #[test]
    fn a_player_comes_in_with_their_licence_prefixed_and_minutes_in_milliseconds() {
        let (_dir, path) = written(&json!({ "version": 5, "players": [player()], "actions": [] }));

        let parsed = read(&path, now()).unwrap();

        assert_eq!(parsed.invalid, 0);
        let record = &parsed.records[0];
        assert_eq!(record.license, format!("license:{HEX}"));
        assert_eq!(record.play_ms, 125 * 60_000);
        assert_eq!(record.name.as_deref(), Some("Ada"));
        assert_eq!(record.joined, Timestamp::from_second(1_700_000_000).unwrap());
        assert_eq!(record.last, Timestamp::from_second(1_760_000_000).unwrap());
        let kinds: Vec<IdentifierKind> = record.others.iter().map(|(kind, _)| *kind).collect();
        assert_eq!(
            kinds,
            [
                IdentifierKind::License2,
                IdentifierKind::Discord,
                IdentifierKind::Token
            ]
        );
    }

    /// A database as txAdmin 8 writes it, its actions first, with every kind of ban it makes.
    fn sample() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/players/testdata/playersDB.json")
    }

    fn token(kind: u8, digit: char) -> (String, String) {
        (
            "token".to_owned(),
            format!("{kind}:{}", digit.to_string().repeat(64)),
        )
    }

    #[test]
    fn bans_come_in_with_what_they_hold_their_dates_and_their_revocation_and_warnings_stay_out() {
        let parsed = read(&sample(), now()).unwrap();

        assert_eq!(parsed.records.len(), 2);
        let ids: Vec<&str> = parsed.bans.iter().map(|ban| ban.id.as_str()).collect();
        assert_eq!(
            ids,
            ["BXQ2-7KAD", "B4M9-PL2E", "B7C3-1Z9Q", "BR8T-W3NE", "BL5G-Q7YV"]
        );
        assert_eq!(parsed.bans_invalid, 2);

        let first = &parsed.bans[0];
        assert_eq!(
            first.license.as_deref(),
            Some(format!("license:{}", "a".repeat(40)).as_str())
        );
        assert_eq!(
            first.held,
            [
                ("discord".to_owned(), "302050872383242240".to_owned()),
                ("fivem".to_owned(), "1234567".to_owned()),
                ("license".to_owned(), "a".repeat(40)),
                ("license2".to_owned(), "d".repeat(40)),
                token(2, 'e'),
                token(4, 'f'),
            ]
        );
        assert_eq!(
            (first.name.as_deref(), first.reason.as_str(), first.by.as_str()),
            (Some("Kaito"), "Aimbot on stream", "maxime")
        );
        assert_eq!(first.at, Timestamp::from_second(1_720_000_000).unwrap());
        assert_eq!((first.ends_at, first.lifted.clone()), (None, None));

        let temporary = &parsed.bans[1];
        assert_eq!(temporary.reason, "Combat logging, third time");
        assert_eq!(
            temporary.ends_at,
            Some(Timestamp::from_second(1_900_000_000).unwrap())
        );

        let revoked = &parsed.bans[3];
        assert_eq!(revoked.license, None);
        assert_eq!(
            revoked.lifted,
            Some((Timestamp::from_second(1_722_000_000).unwrap(), "sarah".to_owned()))
        );

        let typed = &parsed.bans[4];
        assert_eq!(typed.name, None);
        assert_eq!(
            typed.license.as_deref(),
            Some(format!("license:{}", "c".repeat(40)).as_str())
        );
        let licences = typed.held.iter().filter(|(kind, _)| kind == "license").count();
        assert_eq!(licences, 2);
    }

    #[test]
    fn a_ban_without_its_id_its_reason_its_author_or_a_whole_revocation_is_not_read() {
        let ban = |change: &dyn Fn(&mut Value)| {
            let mut ban = json!({
                "id": "BXQ2-7KAD", "type": "ban", "ids": [format!("license:{HEX}")], "hwids": [],
                "playerName": "Kaito", "reason": "Aimbot", "author": "maxime", "timestamp": 1_760_000_000,
                "expiration": false, "revocation": { "timestamp": null, "author": null },
            });
            change(&mut ban);
            ban
        };
        let actions = vec![
            ban(&|ban| ban["id"] = json!("nonsense")),
            ban(&|ban| ban["reason"] = json!(" \n\t ")),
            ban(&|ban| ban["author"] = json!(null)),
            ban(&|ban| ban["timestamp"] = json!("yesterday")),
            ban(&|ban| ban["expiration"] = json!(true)),
            ban(&|ban| ban["revocation"]["author"] = json!("sarah")),
            ban(&|ban| ban["ids"] = json!(["ip:192.0.2.7", "steam:x"])),
            ban(&|ban| ban["reason"] = json!("x".repeat(5000))),
        ];
        let (_dir, path) = written(&json!({ "version": 5, "actions": actions, "players": [] }));

        let parsed = read(&path, now()).unwrap();

        assert_eq!(parsed.bans_invalid, 7);
        assert_eq!(parsed.bans[0].reason.chars().count(), MAX_REASON_CHARS);
    }

    #[test]
    fn a_file_without_actions_has_no_bans() {
        let (_dir, path) = written(&json!({ "version": 4, "players": [player()] }));

        let parsed = read(&path, now()).unwrap();

        assert_eq!((parsed.bans.len(), parsed.bans_invalid), (0, 0));
    }

    #[test]
    fn dates_in_the_future_are_clamped_to_the_import() {
        let mut future = player();
        future["tsLastConnection"] = json!(4_000_000_000_u64);
        let (_dir, path) = written(&json!({ "version": 4, "players": [future] }));

        let parsed = read(&path, now()).unwrap();

        assert_eq!(parsed.records[0].last, now());
    }

    #[test]
    fn a_player_without_a_valid_licence_or_with_an_absurd_play_time_is_skipped() {
        let mut no_licence = player();
        no_licence["license"] = json!("abc");
        let mut absurd = player();
        absurd["playTime"] = json!(1e300);
        let (_dir, path) = written(&json!({ "version": 5, "players": [no_licence, absurd, player()] }));

        let parsed = read(&path, now()).unwrap();

        assert_eq!(parsed.records.len(), 1);
        assert_eq!(parsed.invalid, 2);
    }

    #[test]
    fn other_versions_are_refused() {
        for version in [3, 6] {
            let (_dir, path) = written(&json!({ "version": version, "players": [player()] }));

            assert_eq!(
                read(&path, now()),
                Err(PlayersFileProblem::UnsupportedVersion),
                "{version}"
            );
        }
    }

    #[test]
    fn a_truncated_or_foreign_file_is_refused_whole() {
        let dir = tempfile::tempdir().unwrap();
        let truncated = dir.path().join("truncated.json");
        let text = json!({ "version": 5, "players": [player(), player()] }).to_string();
        fs::write(&truncated, &text[..text.len() - 10]).unwrap();
        let foreign = dir.path().join("foreign.json");
        fs::write(&foreign, r#"{"hello":"world"}"#).unwrap();

        assert_eq!(
            read(&truncated, now()),
            Err(PlayersFileProblem::NotPlayersDatabase)
        );
        assert_eq!(read(&foreign, now()), Err(PlayersFileProblem::NotPlayersDatabase));
        assert_eq!(
            read(&dir.path().join("missing.json"), now()),
            Err(PlayersFileProblem::Missing)
        );
        assert_eq!(read(dir.path(), now()), Err(PlayersFileProblem::NotAFile));
    }

    #[test]
    fn odd_values_are_skipped_and_lists_are_capped() {
        let mut odd = player();
        odd["ids"] = Value::from(vec![Value::from(0); 10_000]);
        odd["displayName"] = json!({ "nested": ["anything"] });
        odd["hwids"] = Value::from(vec![Value::from(format!("4:{}", "cd".repeat(32))); 500]);
        let (_dir, path) = written(&json!({ "players": [odd], "version": 5, "extra": [[[1]]] }));

        let parsed = read(&path, now()).unwrap();

        assert_eq!(parsed.invalid, 0);
        assert_eq!(parsed.records[0].name, None);
        assert_eq!(parsed.records[0].others.len(), 1);
    }

    #[test]
    fn a_century_of_play_time_or_more_is_not_play_time() {
        let mut absurd = player();
        absurd["playTime"] = json!(60_000_000);
        let (_dir, path) = written(&json!({ "version": 5, "players": [absurd] }));

        assert_eq!(read(&path, now()).unwrap().invalid, 1);
    }

    #[test]
    fn a_network_or_relative_path_is_refused_before_anything_is_opened() {
        for path in [
            r"\\host\share\playersDB.json",
            r"\\.\pipe\players",
            "//host/share/playersDB.json",
            "playersDB.json",
        ] {
            assert_eq!(
                read(Path::new(path), now()),
                Err(PlayersFileProblem::NotLocal),
                "{path}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_the_files_place_is_refused() {
        let (dir, path) = written(&json!({ "version": 5, "players": [] }));
        let link = dir.path().join("link.json");
        std::os::unix::fs::symlink(&path, &link).unwrap();

        assert_eq!(read(&link, now()), Err(PlayersFileProblem::NotAFile));
    }
}
