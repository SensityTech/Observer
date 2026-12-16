//! Signing in with Discord: the owner's application, the links between Observer's roles and the
//! roles of the community's Discord server, and what the panel sends and receives for a sign-in.
//! Requests that carry a secret do not derive `Debug`.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::backups::Secret;

/// `GET /api/settings/discord`: the owner's Discord application, without its secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiscordSettings {
    pub client_id: String,
    /// The community's Discord server, whose roles give access.
    pub guild_id: String,
    /// Such as `https://panel.example.com`: the address staff open the panel at.
    pub panel_address: String,
    /// What to add to the application's redirects on Discord's developer portal.
    pub redirect_uri: String,
    /// Sent back with a change, which fails with `conflict` if the settings changed in between.
    pub version: i64,
    #[ts(as = "String")]
    pub updated_at: Timestamp,
    /// The last time the roles of every Discord account were read, and whether it worked.
    pub last_sync: Option<DiscordSync>,
}

/// One pass over the Discord accounts' roles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiscordSync {
    #[ts(as = "String")]
    pub at: Timestamp,
    /// Why the pass stopped or skipped accounts, as an `ErrorCode` param `reason`; `None` when every
    /// account was read.
    pub failure: Option<String>,
}

/// `PUT /api/settings/discord`. A secret left out keeps the stored one; the first save needs both.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DiscordSettingsRequest {
    pub client_id: String,
    pub guild_id: String,
    pub panel_address: String,
    #[serde(default)]
    #[ts(optional)]
    pub client_secret: Option<Secret>,
    #[serde(default)]
    #[ts(optional)]
    pub bot_token: Option<Secret>,
    /// The version read, or nothing for the first save.
    #[serde(default)]
    #[ts(optional)]
    pub version: Option<i64>,
}

/// A role of the community's Discord server, as its bot reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiscordRole {
    pub id: String,
    pub name: String,
    /// `0xRRGGBB`, 0 for none.
    pub color: u32,
    /// Higher is above in the server's list.
    pub position: i64,
    /// Held by a bot or an integration, never given by hand.
    pub managed: bool,
    /// `@everyone`: every member of the server holds it.
    pub everyone: bool,
}

/// `PUT /api/roles/{id}/discord`: every Discord role that gives the Observer role.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DiscordLinksRequest {
    pub links: Vec<String>,
    pub version: i64,
}

/// `GET /api/auth/discord`: whether the sign-in page offers Discord, and at which address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiscordSignIn {
    pub enabled: bool,
    /// The panel's address for a Discord sign-in. A browser elsewhere must go there first.
    pub panel_address: Option<String>,
}

/// Where to send the browser: Discord's page asking the user to let Observer see who they are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiscordRedirect {
    pub url: String,
}

/// `POST /api/auth/discord/finish`. The grant comes from the sign-in page's fragment.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DiscordFinishRequest {
    pub grant: String,
    /// See `LoginRequest::remember`.
    #[serde(default)]
    pub remember: bool,
}

/// `POST /api/auth/discord/reauth`: confirming who one is through Discord, then coming back.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DiscordReauthRequest {
    /// A path of the panel, such as `/settings`.
    pub return_to: String,
}
