//! A live view of a player's game, which the staff watch in the panel: its limits, what the panel
//! lists of the views under way, and the text messages of a view's socket. The frames travel as
//! bytes beside them, in the record format `observer-fxserver` reads.

use jiff::Timestamp;
use serde::Serialize;
use ts_rs::TS;

use crate::error::ApiError;

/// Players watched at once on the server: each one's game encodes and uploads its view.
pub const MAX_WATCHED: usize = 3;
/// Members of the staff watching one player at once: Observer sends each of them the stream.
pub const MAX_VIEWERS: usize = 10;
/// The longest a view lasts. Opening the player again starts a new one, audited as such.
pub const MAX_MINUTES: u32 = 30;
/// How long a view outlives its last viewer, so that a reload or a change of page finds it under
/// way rather than asking the player's game again.
pub const LINGER_SECONDS: u32 = 10;
/// The subprotocol of a view's socket.
pub const PROTOCOL: &str = "observer.view.v1";

/// `GET /api/servers/default/views`: the views under way and their limits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlayerViews {
    pub views: Vec<WatchedPlayer>,
    pub limits: PlayerViewLimits,
}

/// `GET /api/servers/default/views/status`: whether the views run, answered while they are off so
/// that the panel offers to watch a player only when it can.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct PlayerViewsStatus {
    pub running: bool,
}

/// A player whose view is under way, and who watches it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WatchedPlayer {
    pub net_id: u32,
    pub name: Option<String>,
    #[ts(as = "String")]
    pub since: Timestamp,
    /// The usernames of the staff watching, each once.
    pub viewers: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlayerViewLimits {
    pub players: u32,
    pub viewers: u32,
    pub minutes: u32,
}

impl PlayerViewLimits {
    pub fn current() -> Self {
        Self {
            players: u32::try_from(MAX_WATCHED).unwrap_or(u32::MAX),
            viewers: u32::try_from(MAX_VIEWERS).unwrap_or(u32::MAX),
            minutes: MAX_MINUTES,
        }
    }
}

/// A text message of a view's socket, from Observer to the panel.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum PlayerViewMessage {
    /// The first message: who the view shows, and when it ends at the latest.
    Hello {
        net_id: u32,
        name: Option<String>,
        #[ts(as = "String")]
        until: Timestamp,
    },
    State {
        state: PlayerViewState,
    },
    /// How many members of the staff watch, this one included.
    Viewers {
        count: u32,
    },
    /// The last message before the socket closes.
    Ended {
        reason: PlayerViewEnd,
    },
    /// The view could not begin: the only message before the socket closes. A browser cannot read
    /// why a websocket's upgrade was refused, so the refusal comes once it is open.
    Refused {
        error: ApiError,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PlayerViewState {
    /// The player's game was asked and has sent nothing yet.
    Asking,
    Live,
    /// Nothing came from the player's game for a while: a loading screen, a pause, or a game that
    /// stopped answering.
    Stalled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PlayerViewEnd {
    /// The player left the server.
    Left,
    /// FXServer stopped or restarted.
    ServerStopped,
    /// The view reached its longest length.
    TimeUp,
    /// The player's game cannot encode video: its browser lacks the encoder or WebGL.
    Unsupported,
    /// The player's game reported an error while it captured.
    CaptureFailed,
    /// The player's game sent nothing in time: the view's resource did not reach it.
    NoAnswer,
    /// The owner turned the feature off.
    Off,
    /// The viewer's session ended or lost the permission.
    Forbidden,
}

impl PlayerViewEnd {
    /// The name the audit log keeps.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::ServerStopped => "server_stopped",
            Self::TimeUp => "time_up",
            Self::Unsupported => "unsupported",
            Self::CaptureFailed => "capture_failed",
            Self::NoAnswer => "no_answer",
            Self::Off => "off",
            Self::Forbidden => "forbidden",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_names_its_type_and_its_fields_in_camel_case() {
        let message = PlayerViewMessage::Ended {
            reason: PlayerViewEnd::ServerStopped,
        };
        assert_eq!(
            serde_json::to_value(&message).unwrap(),
            serde_json::json!({ "type": "ended", "reason": "serverStopped" })
        );
        let hello = PlayerViewMessage::Hello {
            net_id: 4,
            name: None,
            until: Timestamp::UNIX_EPOCH,
        };
        assert_eq!(
            serde_json::to_value(&hello).unwrap(),
            serde_json::json!({ "type": "hello", "netId": 4, "name": null, "until": "1970-01-01T00:00:00Z" })
        );
    }
}
