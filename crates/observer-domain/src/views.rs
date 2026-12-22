//! A live view of a player's game, which the staff watch in the panel: its limits, what the panel
//! lists of the views under way, and the messages of a view's socket. The player's game publishes
//! the view to the owner's LiveKit server, where the panel subscribes to it with the token the
//! socket's first message carries.

use jiff::Timestamp;
use serde::Serialize;
use ts_rs::TS;

use crate::error::ApiError;
use crate::livekit::LiveKitJoin;

/// Players watched at once on the server: each one's game encodes and uploads its view.
pub const MAX_WATCHED: usize = 3;
/// Members of the staff watching one player at once.
pub const MAX_VIEWERS: usize = 10;
/// The longest a view lasts. Opening the player again starts a new one, audited as such.
pub const MAX_MINUTES: u32 = 30;
/// How long a view outlives its last viewer, so that a reload or a change of page finds it under
/// way rather than asking the player's game again.
pub const LINGER_SECONDS: u32 = 10;
/// The subprotocol of a view's socket.
pub const PROTOCOL: &str = "observer.view.v2";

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
    /// Whether the owner set up the LiveKit server the views go through.
    pub livekit: bool,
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

/// A message of a view's socket, from Observer to the panel.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum PlayerViewMessage {
    /// The first message: who the view shows, when it ends at the latest, and where the viewer
    /// joins its room.
    Hello {
        net_id: u32,
        name: Option<String>,
        #[ts(as = "String")]
        until: Timestamp,
        livekit: LiveKitJoin,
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
    /// The player's game was asked and has not said it publishes yet.
    Asking,
    Live,
    /// The player's game has not said it still publishes for a while: a game that stopped
    /// answering, or lost its way to the server.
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
    /// The player's game cannot publish video: its browser lacks WebGL, the game's frame or what
    /// LiveKit's client needs.
    Unsupported,
    /// The player's game reported an error while it captured or published, or lost the LiveKit
    /// server.
    CaptureFailed,
    /// The player's game said nothing in time: the view's resource did not reach it, or it could
    /// not reach the LiveKit server.
    NoAnswer,
    /// The owner turned the feature off.
    Off,
    /// The owner set up another LiveKit server, and someone watched the player again.
    LivekitChanged,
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
            Self::LivekitChanged => "livekit_changed",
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
            livekit: LiveKitJoin {
                url: "wss://live.example.com".to_owned(),
                token: "jwt".to_owned(),
            },
        };
        assert_eq!(
            serde_json::to_value(&hello).unwrap(),
            serde_json::json!({
                "type": "hello", "netId": 4, "name": null, "until": "1970-01-01T00:00:00Z",
                "livekit": { "url": "wss://live.example.com", "token": "jwt" },
            })
        );
        assert!(!format!("{hello:?}").contains("jwt"), "no token in a log");
    }
}
