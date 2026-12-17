//! LiveKit's access tokens: JWTs signed with HMAC-SHA256 by the API secret, whose `video` claim
//! says which room their holder may join and what it may do there (LiveKit's `auth/grants.go`).

use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use observer_domain::backups::Secret;
use serde::Serialize;
use sha2::Sha256;

/// What the clocks of Observer and LiveKit may disagree by: a token is good from this far back.
const SKEW: i64 = 60;
const HEADER: &str = r#"{"alg":"HS256","typ":"JWT"}"#;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Claims<'a> {
    iss: &'a str,
    sub: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    nbf: i64,
    exp: i64,
}

impl<'a> Claims<'a> {
    pub(crate) fn new(
        api_key: &'a str,
        identity: &'a str,
        name: Option<&'a str>,
        now: Timestamp,
        lasts: Duration,
    ) -> Self {
        let now = now.as_second();
        Self {
            iss: api_key,
            sub: identity,
            name,
            nbf: now - SKEW,
            exp: now.saturating_add(i64::try_from(lasts.as_secs()).unwrap_or(i64::MAX)),
        }
    }
}

/// LiveKit reads a permission left out as given: those a holder must not have are said.
#[expect(
    clippy::struct_excessive_bools,
    reason = "LiveKit's grant is flags, each a field of its JSON"
)]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VideoGrant<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    room: Option<&'a str>,
    #[serde(skip_serializing_if = "is_false")]
    room_join: bool,
    #[serde(skip_serializing_if = "is_false")]
    room_admin: bool,
    #[serde(skip_serializing_if = "is_false")]
    room_create: bool,
    #[serde(skip_serializing_if = "is_false")]
    room_list: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    can_publish: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    can_subscribe: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    can_publish_data: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    can_update_own_metadata: Option<bool>,
    #[serde(skip_serializing_if = "is_false")]
    hidden: bool,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if hands a reference"
)]
fn is_false(value: &bool) -> bool {
    !*value
}

impl<'a> VideoGrant<'a> {
    /// A watched player's game: it publishes its view, and receives nothing.
    pub(crate) fn publisher(room: &'a str) -> Self {
        Self {
            room: Some(room),
            room_join: true,
            can_publish: Some(true),
            can_subscribe: Some(false),
            can_publish_data: Some(false),
            can_update_own_metadata: Some(false),
            ..Self::default()
        }
    }

    /// A member of the staff: they receive the view, publish nothing, and no one sees them there.
    pub(crate) fn viewer(room: &'a str) -> Self {
        Self {
            room: Some(room),
            room_join: true,
            can_publish: Some(false),
            can_subscribe: Some(true),
            can_publish_data: Some(false),
            can_update_own_metadata: Some(false),
            hidden: true,
            ..Self::default()
        }
    }

    /// Observer, to list the rooms: the check that the server takes the key.
    pub(crate) fn list() -> Self {
        Self {
            room_list: true,
            ..Self::default()
        }
    }

    /// Observer, to close a room.
    pub(crate) fn create() -> Self {
        Self {
            room_create: true,
            ..Self::default()
        }
    }

    /// Observer, to put a participant out of `room`.
    pub(crate) fn admin(room: &'a str) -> Self {
        Self {
            room: Some(room),
            room_admin: true,
            ..Self::default()
        }
    }
}

#[derive(Serialize)]
struct Payload<'a> {
    #[serde(flatten)]
    claims: &'a Claims<'a>,
    video: VideoGrant<'a>,
}

pub(crate) fn sign(claims: &Claims<'_>, video: VideoGrant<'_>, secret: &Secret) -> String {
    let payload = serde_json::to_vec(&Payload { claims, video }).unwrap_or_default();
    let signed = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(HEADER),
        URL_SAFE_NO_PAD.encode(payload)
    );
    let mut mac =
        Hmac::<Sha256>::new_from_slice(secret.expose().as_bytes()).expect("HMAC takes a key of any length");
    mac.update(signed.as_bytes());
    let signature = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    format!("{signed}.{signature}")
}
