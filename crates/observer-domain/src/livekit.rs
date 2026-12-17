//! The owner's LiveKit server, which carries the player views: a watched player's game publishes
//! its view there, and the staff who watch subscribe to it. Observer signs the tokens of both with
//! the server's API key and secret, which never leave Observer. Requests that carry a secret do not
//! derive `Debug`.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::backups::Secret;

/// `GET /api/settings/livekit`: the owner's LiveKit server, without its secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LiveKitSettings {
    /// Such as `wss://live.example.com`: where the games and the panels reach the server.
    pub url: String,
    pub api_key: String,
    /// Sent back with a change, which fails with `conflict` if the settings changed in between.
    pub version: i64,
    #[ts(as = "String")]
    pub updated_at: Timestamp,
}

/// `PUT /api/settings/livekit`. The secret left out keeps the stored one; the first save needs it.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct LiveKitSettingsRequest {
    pub url: String,
    pub api_key: String,
    #[serde(default)]
    #[ts(optional)]
    pub api_secret: Option<Secret>,
    /// The version read, or nothing for the first save.
    #[serde(default)]
    #[ts(optional)]
    pub version: Option<i64>,
}

/// Where and how a panel or a game joins the room of one view.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LiveKitJoin {
    pub url: String,
    /// A token for this room only, signed by Observer, valid for minutes.
    pub token: String,
}

impl std::fmt::Debug for LiveKitJoin {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LiveKitJoin")
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}
