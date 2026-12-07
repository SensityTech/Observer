//! The player views' resource and what passes through it. Observer writes the resource into the
//! build beside the bridge, under a name drawn for each start; a watched player's game uploads its
//! view to the resource's HTTP handler on FXServer's own endpoint, and Observer takes it there on
//! loopback, by asking for the views it wants (`resource/observer_view/server.js`).
//!
//! What a game uploads is a run of records: the kind on one byte, the timestamp in microseconds on
//! eight, the length on four, little-endian, then the bytes. The panel reads the same records.

use std::fs;
use std::io;
use std::net::SocketAddr;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
pub use hyper::body::Bytes;
use hyper::{Method, StatusCode};
use serde::{Deserialize, Serialize};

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

const FILES: [(&str, &str); 4] = [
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
];

pub const RECORD_HEAD: usize = 13;
/// What one record may weigh: a key frame of the largest quality is a few hundred kilobytes.
pub const MAX_RECORD: usize = 1024 * 1024;
/// The script answers an ask within a second when nothing comes; the rest is room.
const PULL_TIMEOUT: Duration = Duration::from_secs(5);
/// Three views a megabit each for a quarter of a second, with room for a backlog the script kept
/// while Observer was slow: four mebibytes each, in base64.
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

/// A view Observer wants, as the script reads it. `token` is what the player's game uploads
/// under; `license` names who the server id must still be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewAsk {
    pub view: String,
    pub player: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    pub token: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub kbps: u32,
    pub for_ms: u64,
}

#[derive(Serialize)]
struct Ask<'a> {
    views: &'a [ViewAsk],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FeedState {
    /// The game was told and has uploaded nothing yet.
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
struct Answer {
    views: Vec<RawFeed>,
}

#[derive(Deserialize)]
struct RawFeed {
    view: String,
    state: FeedState,
    reason: Option<FeedEnd>,
    #[serde(default)]
    gap: bool,
    #[serde(default)]
    records: String,
}

/// What the script holds of one view since the last ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feed {
    pub view: String,
    pub state: FeedState,
    pub reason: Option<FeedEnd>,
    /// The script dropped records Observer was slow to take: frames break until a key frame.
    pub gap: bool,
    pub records: Vec<Record>,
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

/// Asks the script for `asks`, which starts those it does not run and stops the others, and takes
/// what their games uploaded since the last ask.
pub async fn pull(endpoint: &ViewEndpoint, asks: &[ViewAsk]) -> Result<Vec<Feed>, ProbeError> {
    let body =
        serde_json::to_vec(&Ask { views: asks }).map_err(|error| ProbeError::Invalid(error.to_string()))?;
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

fn read_answer(body: &[u8]) -> Result<Vec<Feed>, ProbeError> {
    let invalid = |reason: String| ProbeError::Invalid(reason);
    let answer: Answer = serde_json::from_slice(body).map_err(|error| invalid(error.to_string()))?;
    answer
        .views
        .into_iter()
        .map(|feed| {
            let bytes = Bytes::from(
                STANDARD
                    .decode(feed.records.as_bytes())
                    .map_err(|error| invalid(error.to_string()))?,
            );
            Ok(Feed {
                view: feed.view,
                state: feed.state,
                reason: feed.reason,
                gap: feed.gap,
                records: records(&bytes).map_err(|error| invalid(error.to_string()))?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn an_answer_gives_each_view_its_state_and_its_records() {
        let frame = encode_record(RecordKind::KeyFrame, 7, &[4, 5]);
        let body = serde_json::json!({
            "views": [
                { "view": "a", "state": "live", "reason": null, "gap": true, "records": STANDARD.encode(&frame) },
                { "view": "b", "state": "ended", "reason": "left", "gap": false, "records": "" },
                { "view": "c", "state": "asking", "reason": null, "records": "" },
            ]
        });
        let feeds = read_answer(body.to_string().as_bytes()).unwrap();
        assert_eq!(feeds[0].state, FeedState::Live);
        assert!(feeds[0].gap);
        assert_eq!(feeds[0].records[0].payload(), &[4, 5]);
        assert_eq!(feeds[1].reason, Some(FeedEnd::Left));
        assert_eq!(feeds[1].records, []);
        assert_eq!(feeds[2].state, FeedState::Asking);
    }

    #[test]
    fn an_answer_with_broken_records_is_refused() {
        let body = serde_json::json!({
            "views": [{ "view": "a", "state": "live", "reason": null, "gap": false, "records": STANDARD.encode([1, 2]) }]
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
            width: 960,
            height: 540,
            fps: 20,
            kbps: 1000,
            for_ms: 60_000,
        };
        let json = serde_json::to_value([ask]).unwrap();
        assert_eq!(
            json,
            serde_json::json!([{ "view": "v", "player": 3, "token": "t", "width": 960, "height": 540, "fps": 20, "kbps": 1000, "forMs": 60000 }])
        );
    }

    #[test]
    fn the_script_reads_its_key_from_the_convar_observer_sets() {
        let script = FILES[2].1;
        assert!(script.contains(&format!("const KEY_CONVAR = '{KEY_CONVAR}';")));
        assert!(script.contains(&format!("'{KEY_HEADER}'")));
        for name in [
            "view", "player", "license", "token", "width", "height", "fps", "kbps", "forMs",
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
