//! Death recordings: the players the staff mark keep the last minutes of their view in their game,
//! and a death where one of them is the victim or the killer leaves Observer a recording of it,
//! each player's view a part of its own, in the record format of the player views.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The minutes a marked player's game may keep.
pub const MINUTES: std::ops::RangeInclusive<u8> = 1..=5;
/// The recordings a server may keep.
pub const KEEP: std::ops::RangeInclusive<u16> = 10..=1000;
/// The most characters of a mark's note.
pub const MAX_NOTE: usize = 500;

/// The recordings' settings, for each server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct RecordingsSettings {
    /// What a marked player's game keeps of its view, in minutes.
    pub minutes: u8,
    /// The most recordings the server keeps; the oldest not kept by hand go first.
    pub keep: u16,
    /// Whether the killer's view goes into a recording too, when the killer is marked.
    pub killer: bool,
}

impl Default for RecordingsSettings {
    fn default() -> Self {
        Self {
            minutes: 2,
            keep: 100,
            killer: true,
        }
    }
}

impl RecordingsSettings {
    pub fn is_valid(&self) -> bool {
        MINUTES.contains(&self.minutes) && KEEP.contains(&self.keep)
    }
}

/// Whose view a part of a recording is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RecordingRole {
    Victim,
    Killer,
}

impl RecordingRole {
    pub const ALL: [Self; 2] = [Self::Victim, Self::Killer];

    /// The name in the store, in a part's file name and in the address of its bytes.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Victim => "victim",
            Self::Killer => "killer",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.as_str() == name)
    }
}

/// A player of a recording, as the server named them at the death.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RecordingPlayer {
    /// `license:` and 40 hex digits, when the player had one.
    pub license: Option<String>,
    pub name: Option<String>,
    /// The player's profile on this server, when there is one.
    pub player: Option<i64>,
}

/// `GET /api/servers/{server}/recordings/{id}`: a death and the views Observer received of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Recording {
    pub id: String,
    #[ts(as = "String")]
    pub at: Timestamp,
    pub victim: RecordingPlayer,
    pub killer: Option<RecordingPlayer>,
    /// The hash of the weapon, as the victim's game reported it.
    pub cause: Option<String>,
    /// The length of the longest part.
    pub seconds: u32,
    /// What its parts weigh on disk.
    pub bytes: u64,
    /// The parts Observer received, each a view of its own.
    pub parts: Vec<RecordingRole>,
    /// Kept by hand: the retention never removes it.
    pub kept: bool,
    /// Every part asked for came whole. A recording whose parts stopped coming keeps what came.
    pub complete: bool,
}

/// `GET /api/servers/{server}/recordings`: the server's recordings, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RecordingList {
    pub recordings: Vec<Recording>,
    /// The most recordings the server keeps.
    pub keep: u16,
    /// What every recording weighs on disk.
    pub used_bytes: u64,
}

/// `PUT /api/servers/{server}/recordings/{id}/kept`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct RecordingKept {
    pub kept: bool,
}

/// A player the staff marked: their game keeps the last minutes of their view while they play.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RecordingMark {
    /// `license:` and 40 hex digits.
    pub license: String,
    /// The latest name of the player's profile, when there is one.
    pub name: Option<String>,
    pub player: Option<i64>,
    /// The username of who marked them.
    pub marked_by: String,
    #[ts(as = "String")]
    pub marked_at: Timestamp,
    pub note: Option<String>,
}

/// `PUT /api/servers/{server}/recordings/marks/{license}`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct RecordingMarkNote {
    pub note: Option<String>,
}

/// The `server.recordings` topic: a number that moves whenever the recordings or the marks
/// change, for the panel to read them again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RecordingsLive {
    pub revision: u64,
}

/// A licence as a mark keeps it, `license:` and 40 lowercase hex digits, from that form or the
/// digits alone.
pub fn license(text: &str) -> Option<String> {
    let lower = text.trim().to_ascii_lowercase();
    let digits = lower.strip_prefix("license:").unwrap_or(&lower);
    (digits.len() == 40 && digits.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| format!("license:{digits}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_hold_within_their_ranges() {
        assert!(RecordingsSettings::default().is_valid());
        for (minutes, keep, valid) in [
            (1, 10, true),
            (5, 1000, true),
            (0, 100, false),
            (6, 100, false),
            (2, 9, false),
            (2, 1001, false),
        ] {
            let settings = RecordingsSettings {
                minutes,
                keep,
                killer: false,
            };
            assert_eq!(settings.is_valid(), valid, "{minutes} {keep}");
        }
    }

    #[test]
    fn a_licence_is_kept_with_its_prefix_in_lowercase() {
        let digits = "0123456789ABCDEF0123456789abcdef01234567";
        let kept = Some("license:0123456789abcdef0123456789abcdef01234567".to_owned());
        assert_eq!(license(digits), kept);
        assert_eq!(license(&format!("license:{digits}")), kept);
        assert_eq!(license(&format!("LICENSE:{digits}")), kept);
        assert_eq!(license("license:0123"), None);
        assert_eq!(license(&format!("license2:{digits}")), None);
        assert_eq!(license(""), None);
    }

    #[test]
    fn a_recording_names_its_fields_in_camel_case() {
        let recording = Recording {
            id: "a1".into(),
            at: Timestamp::UNIX_EPOCH,
            victim: RecordingPlayer {
                license: None,
                name: Some("Kaito".into()),
                player: Some(4),
            },
            killer: None,
            cause: None,
            seconds: 120,
            bytes: 9,
            parts: vec![RecordingRole::Victim, RecordingRole::Killer],
            kept: false,
            complete: true,
        };
        assert_eq!(
            serde_json::to_value(&recording).unwrap(),
            serde_json::json!({
                "id": "a1",
                "at": "1970-01-01T00:00:00Z",
                "victim": { "license": null, "name": "Kaito", "player": 4 },
                "killer": null,
                "cause": null,
                "seconds": 120,
                "bytes": 9,
                "parts": ["victim", "killer"],
                "kept": false,
                "complete": true,
            })
        );
    }
}
