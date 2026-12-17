//! The player views' resource and what passes through it. Observer writes the resource into the
//! build beside the bridge, under a name drawn for each start, and asks it on loopback for the
//! views it wants (`resource/observer_view/server.js`). A watched player's game publishes its view
//! to the owner's LiveKit server, with the token the ask carries, and tells the resource's HTTP
//! handler on FXServer's own endpoint how it goes; the answer says it for each view.
//!
//! The same ask names the marked players whose game keeps the last minutes of its view, and the
//! answer brings what those games uploaded of a death since the last ask: a run of records, the kind
//! on one byte, the timestamp in microseconds on eight, the length on four, little-endian, then the
//! bytes. The panel reads the same records.

use std::fs;
use std::io;
use std::net::SocketAddr;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
pub use hyper::body::Bytes;
use hyper::{Method, StatusCode};
use jiff::Timestamp;
use observer_domain::recordings::RecordingRole;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::health::{self, ProbeError};
use crate::layout::Layout;

/// The server convar that holds the key Observer's asks carry, set on stdin at each start.
pub const KEY_CONVAR: &str = "observer_view_key";
const KEY_HEADER: &str = "x-observer-key";

/// What a watched player's game is asked for: enough to tell what a player does, at about a
/// megabit a second.
pub const QUALITY: Quality = Quality {
    width: 960,
    height: 540,
    fps: 20,
    kbps: 1000,
};

/// What a marked player's game keeps of its view, for minutes on end: enough to tell what happened
/// around a death, at half a megabit a second.
pub const BUFFER_QUALITY: Quality = Quality {
    width: 640,
    height: 360,
    fps: 15,
    kbps: 500,
};

const FILES: [(&str, &str); 5] = [
    (
        "fxmanifest.lua",
        include_str!("../../../resource/observer_view/fxmanifest.lua"),
    ),
    (
        "client.lua",
        include_str!("../../../resource/observer_view/client.lua"),
    ),
    (
        "server.js",
        include_str!("../../../resource/observer_view/server.js"),
    ),
    (
        "page.html",
        include_str!("../../../resource/observer_view/page.html"),
    ),
    // LiveKit's client, as `web/package.json` pins it for the panel, which reads the same.
    (
        "livekit-client.umd.js",
        include_str!("../../../resource/observer_view/livekit-client.umd.js"),
    ),
];

pub const RECORD_HEAD: usize = 13;
/// What one record may weigh: a key frame of the largest quality is a few hundred kilobytes.
pub const MAX_RECORD: usize = 1024 * 1024;
/// The script answers an ask within a second when nothing comes; the rest is room.
const PULL_TIMEOUT: Duration = Duration::from_secs(5);
/// The clips of deaths the script kept while Observer was slow, in base64.
const MAX_ANSWER: usize = 64 * 1024 * 1024;

/// Puts the resource into the build's `system_resources` as `name`. The bridge's install, which
/// runs first, removes the folders of earlier starts: both are named alike.
pub fn install(layout: &Layout, name: &str) -> io::Result<()> {
    let dir = layout.system_resources().join(name);
    fs::create_dir(&dir)?;
    for (file, content) in FILES {
        fs::write(dir.join(file), content)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Quality {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub kbps: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordKind {
    Frame,
    KeyFrame,
    /// The stream's codec and size, as JSON, before its first frame.
    Settings,
    /// The page's report of why it stopped, as JSON. The script keeps it for itself.
    Report,
}

impl RecordKind {
    fn of(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::Frame),
            1 => Some(Self::KeyFrame),
            2 => Some(Self::Settings),
            3 => Some(Self::Report),
            _ => None,
        }
    }
}

/// One record, as uploaded: [`Record::bytes`] holds it whole, head included, to go to the panel
/// as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub kind: RecordKind,
    pub timestamp_us: i64,
    pub bytes: Bytes,
}

impl Record {
    pub fn payload(&self) -> &[u8] {
        &self.bytes[RECORD_HEAD..]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RecordError {
    #[error("a record is cut short")]
    Truncated,
    #[error("a record is of no known kind")]
    UnknownKind,
    #[error("a record is larger than Observer takes")]
    TooLarge,
}

/// Reads a run of records, sharing `bytes` rather than copying it.
pub fn records(bytes: &Bytes) -> Result<Vec<Record>, RecordError> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let head = bytes.get(at..at + RECORD_HEAD).ok_or(RecordError::Truncated)?;
        let kind = RecordKind::of(head[0]).ok_or(RecordError::UnknownKind)?;
        let timestamp_us = i64::from_le_bytes(head[1..9].try_into().map_err(|_| RecordError::Truncated)?);
        let length = u32::from_le_bytes(head[9..13].try_into().map_err(|_| RecordError::Truncated)?);
        let length = usize::try_from(length).map_err(|_| RecordError::TooLarge)?;
        if length > MAX_RECORD {
            return Err(RecordError::TooLarge);
        }
        let end = at + RECORD_HEAD + length;
        if end > bytes.len() {
            return Err(RecordError::Truncated);
        }
        found.push(Record {
            kind,
            timestamp_us,
            bytes: bytes.slice(at..end),
        });
        at = end;
    }
    Ok(found)
}

/// A record as a game writes it: for tests and the fake FXServer.
pub fn encode_record(kind: RecordKind, timestamp_us: i64, payload: &[u8]) -> Vec<u8> {
    let byte = match kind {
        RecordKind::Frame => 0,
        RecordKind::KeyFrame => 1,
        RecordKind::Settings => 2,
        RecordKind::Report => 3,
    };
    let length = u32::try_from(payload.len()).unwrap_or(u32::MAX);
    let mut record = Vec::with_capacity(RECORD_HEAD + payload.len());
    record.push(byte);
    record.extend_from_slice(&timestamp_us.to_le_bytes());
    record.extend_from_slice(&length.to_le_bytes());
    record.extend_from_slice(payload);
    record
}

/// A view Observer wants, as the script reads it. `token` is what the player's game reports
/// under; `license` names who the server id must still be; `publish` where its view goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewAsk {
    pub view: String,
    pub player: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    pub token: String,
    pub publish: Publish,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub kbps: u32,
    pub for_ms: u64,
}

/// The LiveKit server and the token a watched player's game publishes its view with.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct Publish {
    pub url: String,
    pub token: String,
}

impl std::fmt::Debug for Publish {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Publish")
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

/// The marked players whose game keeps its view, by server id, and how. Absent, or without
/// players, no game keeps anything and those that did stop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BufferAsk {
    pub players: Vec<u32>,
    pub minutes: u8,
    /// Whether the killer's game is asked for its view too, when it keeps one.
    pub killer: bool,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub kbps: u32,
}

#[derive(Serialize)]
struct Ask<'a> {
    views: &'a [ViewAsk],
    #[serde(skip_serializing_if = "Option::is_none")]
    buffer: Option<&'a BufferAsk>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FeedState {
    /// The game was told and has not said it publishes yet.
    Asking,
    Live,
    Ended,
}

/// Why the script ended a view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FeedEnd {
    Left,
    Unsupported,
    Failed,
    TimeUp,
    Stopped,
}

#[derive(Deserialize)]
struct RawAnswer {
    #[serde(default)]
    views: Vec<Feed>,
    #[serde(default)]
    recordings: Vec<Value>,
    #[serde(default)]
    dropped: u64,
}

/// What the script answered: the views, and what the games sent of deaths since the last ask.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    pub feeds: Vec<Feed>,
    pub deaths: Vec<Death>,
    /// The recordings the script let go, holding more than it keeps.
    pub dropped: u64,
    /// The entries of `recordings` Observer could not read, left out.
    pub refused: usize,
}

/// A death the script made a recording of, and what came of each player's view since the last
/// ask: a part comes over several answers, until it is `done`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Death {
    pub id: String,
    /// The server ids of the victim and the killer.
    pub victim: u32,
    pub killer: Option<u32>,
    pub cause: Option<String>,
    pub at: Option<Timestamp>,
    pub parts: Vec<DeathPart>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeathPart {
    pub role: RecordingRole,
    pub done: bool,
    /// Records, as the game wrote them.
    pub bytes: Bytes,
}

/// Whether `id` may name a recording: it becomes a folder's name.
pub fn is_recording_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn server_id(value: &Value) -> Option<u32> {
    match value {
        Value::Number(number) => number.as_u64().and_then(|id| u32::try_from(id).ok()),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

fn death(value: &Value) -> Option<Death> {
    let id = value.get("id")?.as_str()?.to_owned();
    if !is_recording_id(&id) {
        return None;
    }
    let victim = server_id(value.get("victim")?)?;
    let killer = match value.get("killer") {
        None | Some(Value::Null) => None,
        Some(killer) => Some(server_id(killer)?),
    };
    let cause = match value.get("cause") {
        Some(Value::Number(number)) => Some(number.to_string()),
        Some(Value::String(text)) if !text.is_empty() => Some(text.chars().take(64).collect()),
        _ => None,
    };
    let at = match value.get("at") {
        Some(Value::Number(number)) => number
            .as_i64()
            .and_then(|ms| Timestamp::from_millisecond(ms).ok()),
        Some(Value::String(text)) => text.parse().ok(),
        _ => None,
    };
    let mut parts = Vec::new();
    for part in value.get("parts").and_then(Value::as_array).into_iter().flatten() {
        let role = RecordingRole::from_name(part.get("role")?.as_str()?)?;
        let records = part.get("records").and_then(Value::as_str).unwrap_or_default();
        parts.push(DeathPart {
            role,
            done: part.get("done").and_then(Value::as_bool).unwrap_or(false),
            bytes: Bytes::from(STANDARD.decode(records.as_bytes()).ok()?),
        });
    }
    Some(Death {
        id,
        victim,
        killer,
        cause,
        at,
        parts,
    })
}

/// The whole records at the head of `bytes`: their length, and the timestamps of the first and the
/// last, when there is one.
pub fn whole_records(bytes: &[u8]) -> (usize, Option<(i64, i64)>) {
    let mut at = 0;
    let mut span: Option<(i64, i64)> = None;
    while let Some(head) = bytes.get(at..at + RECORD_HEAD) {
        if RecordKind::of(head[0]).is_none() {
            break;
        }
        let mut stamp = [0; 8];
        stamp.copy_from_slice(&head[1..9]);
        let mut length = [0; 4];
        length.copy_from_slice(&head[9..13]);
        let Ok(length) = usize::try_from(u32::from_le_bytes(length)) else {
            break;
        };
        let end = at + RECORD_HEAD + length;
        if length > MAX_RECORD || end > bytes.len() {
            break;
        }
        let timestamp = i64::from_le_bytes(stamp);
        span = Some(span.map_or((timestamp, timestamp), |(first, _)| (first, timestamp)));
        at = end;
    }
    (at, span)
}

/// What the script knows of one view since the last ask.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Feed {
    pub view: String,
    pub state: FeedState,
    pub reason: Option<FeedEnd>,
    /// The game said it still publishes since the last ask.
    #[serde(default)]
    pub alive: bool,
}

/// Where Observer asks: the resource of one start on its endpoint, with that start's key.
#[derive(Clone, PartialEq, Eq)]
pub struct ViewEndpoint {
    pub generation: u32,
    pub address: SocketAddr,
    pub resource: String,
    pub key: String,
}

impl std::fmt::Debug for ViewEndpoint {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ViewEndpoint")
            .field("generation", &self.generation)
            .field("address", &self.address)
            .field("resource", &self.resource)
            .finish_non_exhaustive()
    }
}

/// Asks the script for `asks`, which starts those it does not run and stops the others, and for
/// the marked players of `buffer` to keep their view; takes how the views go and what the games
/// uploaded of deaths since the last ask.
pub async fn pull(
    endpoint: &ViewEndpoint,
    asks: &[ViewAsk],
    buffer: Option<&BufferAsk>,
) -> Result<Answer, ProbeError> {
    let body = serde_json::to_vec(&Ask { views: asks, buffer })
        .map_err(|error| ProbeError::Invalid(error.to_string()))?;
    let path = format!("/{}/pull", endpoint.resource);
    let headers = [
        (KEY_HEADER, endpoint.key.as_str()),
        ("content-type", "application/json"),
    ];
    let exchange = health::send(
        endpoint.address,
        Method::POST,
        &path,
        &headers,
        Bytes::from(body),
        MAX_ANSWER,
    );
    let (status, body) = tokio::time::timeout(PULL_TIMEOUT, exchange)
        .await
        .map_err(|_| ProbeError::TimedOut)??;
    if status != StatusCode::OK {
        return Err(ProbeError::Status(status.as_u16()));
    }
    read_answer(&body)
}

fn read_answer(body: &[u8]) -> Result<Answer, ProbeError> {
    let invalid = |reason: String| ProbeError::Invalid(reason);
    let answer: RawAnswer = serde_json::from_slice(body).map_err(|error| invalid(error.to_string()))?;
    let total = answer.recordings.len();
    let deaths: Vec<Death> = answer.recordings.iter().filter_map(death).collect();
    Ok(Answer {
        feeds: answer.views,
        refused: total - deaths.len(),
        deaths,
        dropped: answer.dropped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FXServer's JavaScript runtime names these helpers `getPlayerIdentifiers`, `getPlayerTokens`
    /// and `getPlayers` (`citizen/scripting/v8/main.js`); the capitalised names are Lua's only, and
    /// a script that calls one throws a `ReferenceError`. No test runs the resource's script.
    #[test]
    fn the_resource_script_calls_the_javascript_helpers_not_the_lua_ones() {
        let script = FILES
            .iter()
            .find(|(name, _)| *name == "server.js")
            .map(|(_, text)| *text)
            .unwrap();
        for lua_only in ["GetPlayerIdentifiers(", "GetPlayerTokens(", "GetPlayers("] {
            assert!(!script.contains(lua_only), "server.js calls {lua_only}");
        }
    }

    /// FiveM serves the page of a resource from `cerulean` on at `https://cfx-nui-<resource>/`,
    /// from which the game's browser blocks plain HTTP as mixed content but for loopback, and the
    /// page of an older one at `nui://<resource>/` (nui-resources' `ResourceUI.cpp`): the clips go
    /// to the server's plain-HTTP endpoint.
    #[test]
    fn the_page_is_served_where_it_may_send_to_the_servers_plain_http_endpoint() {
        let manifest = FILES[0].1;
        assert!(manifest.contains("fx_version 'bodacious'"), "{manifest}");
        assert!(manifest.contains("'livekit-client.umd.js'"), "{manifest}");
    }

    #[test]
    fn the_game_loads_the_livekit_client_the_panel_pins() {
        let package: Value = serde_json::from_str(include_str!("../../../web/package.json")).unwrap();
        let pinned = package["dependencies"]["livekit-client"].as_str().unwrap();
        let client = FILES[4].1;
        assert!(
            client.contains(&format!("\"{pinned}\"")),
            "the resource's client is not {pinned}"
        );
        assert!(
            FILES[3]
                .1
                .contains(r#"<script src="livekit-client.umd.js"></script>"#)
        );
    }

    #[test]
    fn records_are_read_whole_and_share_the_upload() {
        let mut upload = encode_record(RecordKind::Settings, 0, br#"{"codec":"vp8"}"#);
        upload.extend(encode_record(RecordKind::KeyFrame, 50_000, &[1, 2, 3]));
        upload.extend(encode_record(RecordKind::Frame, 100_000, &[]));
        let bytes = Bytes::from(upload);
        let found = records(&bytes).unwrap();
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].kind, RecordKind::Settings);
        assert_eq!(found[0].payload(), br#"{"codec":"vp8"}"#);
        assert_eq!(found[1].kind, RecordKind::KeyFrame);
        assert_eq!(found[1].timestamp_us, 50_000);
        assert_eq!(found[1].payload(), &[1, 2, 3]);
        assert_eq!(found[1].bytes.len(), RECORD_HEAD + 3);
        assert_eq!(found[2].kind, RecordKind::Frame);
        assert_eq!(found[2].payload(), b"");
    }

    #[test]
    fn a_record_cut_short_of_unknown_kind_or_too_large_is_refused() {
        let whole = encode_record(RecordKind::Frame, 1, &[9; 10]);
        let cut = Bytes::from(whole[..whole.len() - 1].to_vec());
        assert_eq!(records(&cut), Err(RecordError::Truncated));
        let head_only = Bytes::from(whole[..5].to_vec());
        assert_eq!(records(&head_only), Err(RecordError::Truncated));
        let mut unknown = whole.clone();
        unknown[0] = 7;
        assert_eq!(records(&Bytes::from(unknown)), Err(RecordError::UnknownKind));
        let mut huge = encode_record(RecordKind::Frame, 1, &[]);
        huge[9..13].copy_from_slice(&u32::try_from(MAX_RECORD + 1).unwrap().to_le_bytes());
        assert_eq!(records(&Bytes::from(huge)), Err(RecordError::TooLarge));
        assert_eq!(records(&Bytes::new()), Ok(Vec::new()));
    }

    #[test]
    fn an_answer_gives_each_view_its_state_and_whether_its_game_still_publishes() {
        let body = serde_json::json!({
            "views": [
                { "view": "a", "state": "live", "reason": null, "alive": true },
                { "view": "b", "state": "ended", "reason": "left", "alive": false },
                { "view": "c", "state": "asking", "reason": null },
            ]
        });
        let feeds = read_answer(body.to_string().as_bytes()).unwrap().feeds;
        assert_eq!(feeds[0].state, FeedState::Live);
        assert!(feeds[0].alive);
        assert_eq!(feeds[1].reason, Some(FeedEnd::Left));
        assert_eq!(feeds[2].state, FeedState::Asking);
        assert!(!feeds[2].alive);
    }

    #[test]
    fn an_answer_brings_each_death_and_what_came_of_its_parts() {
        let records = encode_record(RecordKind::KeyFrame, 7, &[4, 5]);
        let body = serde_json::json!({
            "views": [],
            "recordings": [
                {
                    "id": "r1", "victim": 3, "killer": "12", "cause": -1_569_615_261, "at": 1_800_000_000_000_i64,
                    "parts": [
                        { "role": "victim", "done": true, "records": STANDARD.encode(&records) },
                        { "role": "killer", "done": false, "records": "" },
                    ],
                },
                { "id": "r2", "victim": 4, "killer": null, "cause": null, "at": "2027-01-15T08:00:00Z", "parts": [] },
                { "id": "../up", "victim": 4, "parts": [] },
                { "id": "r3", "victim": "nobody", "parts": [] },
                { "id": "r4", "victim": 4, "parts": [{ "role": "witness", "records": "" }] },
            ],
            "dropped": 2,
        });
        let answer = read_answer(body.to_string().as_bytes()).unwrap();
        assert_eq!(answer.dropped, 2);
        assert_eq!(answer.refused, 3);
        let first = &answer.deaths[0];
        assert_eq!(
            (first.id.as_str(), first.victim, first.killer),
            ("r1", 3, Some(12))
        );
        assert_eq!(first.cause.as_deref(), Some("-1569615261"));
        assert_eq!(
            first.at,
            Some(Timestamp::from_millisecond(1_800_000_000_000).unwrap())
        );
        assert_eq!(first.parts[0].role, RecordingRole::Victim);
        assert!(first.parts[0].done);
        assert_eq!(first.parts[0].bytes, Bytes::from(records));
        assert_eq!(first.parts[1].role, RecordingRole::Killer);
        assert!(!first.parts[1].done);
        let second = &answer.deaths[1];
        assert_eq!((second.killer, second.cause.as_deref()), (None, None));
        assert_eq!(second.at, Some("2027-01-15T08:00:00Z".parse().unwrap()));
    }

    #[test]
    fn an_answer_of_an_older_script_has_no_deaths() {
        let answer = read_answer(br#"{ "views": [] }"#).unwrap();
        assert_eq!(answer, Answer::default());
    }

    #[test]
    fn whole_records_stop_before_one_cut_short() {
        let mut bytes = encode_record(RecordKind::Settings, 0, b"{}");
        bytes.extend(encode_record(RecordKind::KeyFrame, 1_000_000, &[1; 8]));
        bytes.extend(encode_record(RecordKind::Frame, 3_500_000, &[2; 8]));
        let whole = bytes.len();
        bytes.extend(&encode_record(RecordKind::Frame, 4_000_000, &[3; 8])[..10]);
        assert_eq!(whole_records(&bytes), (whole, Some((0, 3_500_000))));
        assert_eq!(whole_records(&[]), (0, None));
        assert_eq!(whole_records(&[9; 20]), (0, None));
    }

    #[test]
    fn an_ask_names_the_marked_players_only_when_there_is_a_buffer() {
        let buffer = BufferAsk {
            players: vec![3, 12],
            minutes: 2,
            killer: true,
            width: BUFFER_QUALITY.width,
            height: BUFFER_QUALITY.height,
            fps: BUFFER_QUALITY.fps,
            kbps: BUFFER_QUALITY.kbps,
        };
        let with = serde_json::to_value(Ask {
            views: &[],
            buffer: Some(&buffer),
        })
        .unwrap();
        assert_eq!(
            with,
            serde_json::json!({ "views": [], "buffer": { "players": [3, 12], "minutes": 2, "killer": true, "width": 640, "height": 360, "fps": 15, "kbps": 500 } })
        );
        let without = serde_json::to_value(Ask {
            views: &[],
            buffer: None,
        })
        .unwrap();
        assert_eq!(without, serde_json::json!({ "views": [] }));
    }

    #[test]
    fn a_recording_id_never_leaves_its_folder() {
        assert!(is_recording_id("a1B2-c_3"));
        for id in ["", "..", "a/b", "a\\b", "a.b", &"a".repeat(65)] {
            assert!(!is_recording_id(id), "{id}");
        }
    }

    #[test]
    fn an_answer_with_a_view_of_no_known_state_is_refused() {
        let body = serde_json::json!({
            "views": [{ "view": "a", "state": "streaming", "reason": null }]
        });
        assert!(matches!(
            read_answer(body.to_string().as_bytes()),
            Err(ProbeError::Invalid(_))
        ));
    }

    #[test]
    fn an_ask_names_its_fields_as_the_script_reads_them() {
        let ask = ViewAsk {
            view: "v".into(),
            player: 3,
            license: None,
            token: "t".into(),
            publish: Publish {
                url: "wss://live.example.com".into(),
                token: "jwt".into(),
            },
            width: 960,
            height: 540,
            fps: 20,
            kbps: 1000,
            for_ms: 60_000,
        };
        assert!(!format!("{ask:?}").contains("jwt"), "no token in a log");
        let json = serde_json::to_value([ask]).unwrap();
        assert_eq!(
            json,
            serde_json::json!([{ "view": "v", "player": 3, "token": "t", "publish": { "url": "wss://live.example.com", "token": "jwt" }, "width": 960, "height": 540, "fps": 20, "kbps": 1000, "forMs": 60000 }])
        );
    }

    #[test]
    fn the_script_reads_its_key_from_the_convar_observer_sets() {
        let script = FILES[2].1;
        assert!(script.contains(&format!("const KEY_CONVAR = '{KEY_CONVAR}';")));
        assert!(script.contains(&format!("'{KEY_HEADER}'")));
        for name in [
            "view", "player", "license", "token", "publish", "width", "height", "fps", "kbps", "forMs",
        ] {
            assert!(script.contains(&format!("ask.{name}")), "{name}");
        }
    }

    #[test]
    fn the_resource_is_written_whole_under_its_name() {
        let root = tempfile::tempdir().unwrap();
        let layout = Layout::new(root.path(), crate::layout::Flavour::Windows);
        fs::create_dir_all(layout.system_resources()).unwrap();
        install(&layout, "sys_abcdefghijkl").unwrap();
        let dir = layout.system_resources().join("sys_abcdefghijkl");
        for (file, content) in FILES {
            assert_eq!(fs::read_to_string(dir.join(file)).unwrap(), content);
        }
    }
}
