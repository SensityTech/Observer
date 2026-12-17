//! LiveKit's room API, as far as the player views need it: listing the rooms, which tells whether
//! the server takes the key, closing a room and putting a participant out. LiveKit serves it as
//! Twirp, JSON over HTTP, at `/twirp/livekit.RoomService/<method>` on the server's own address.

use std::time::Duration;

use reqwest::header::{AUTHORIZATION, CONTENT_TYPE};
use reqwest::redirect::Policy;
use reqwest::{StatusCode, Url};
use serde_json::{Value, json};

use super::Credentials;

/// Why a call to LiveKit failed. Its name is the `reason` of `livekit_unavailable`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
    Unreachable,
    /// LiveKit refused the API key or the secret.
    Refused,
    /// LiveKit holds no such room or participant.
    Missing,
    Unexpected,
}

impl Failure {
    pub(crate) const fn reason(self) -> &'static str {
        match self {
            Self::Unreachable => "unreachable",
            Self::Refused => "refused",
            Self::Missing | Self::Unexpected => "unexpected",
        }
    }
}

pub(crate) struct Rooms {
    client: reqwest::Client,
}

impl Rooms {
    pub(crate) fn new() -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(10))
            .user_agent(concat!("Observer/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self { client })
    }

    pub(crate) async fn list(&self, credentials: &Credentials, token: String) -> Result<(), Failure> {
        self.call(credentials, token, "ListRooms", json!({})).await
    }

    /// Closing a room already gone is no failure.
    pub(crate) async fn delete(
        &self,
        credentials: &Credentials,
        token: String,
        room: &str,
    ) -> Result<(), Failure> {
        self.call(credentials, token, "DeleteRoom", json!({ "room": room }))
            .await
            .or_else(gone)
    }

    pub(crate) async fn remove(
        &self,
        credentials: &Credentials,
        token: String,
        room: &str,
        identity: &str,
    ) -> Result<(), Failure> {
        self.call(
            credentials,
            token,
            "RemoveParticipant",
            json!({ "room": room, "identity": identity }),
        )
        .await
        .or_else(gone)
    }

    async fn call(
        &self,
        credentials: &Credentials,
        token: String,
        method: &str,
        body: Value,
    ) -> Result<(), Failure> {
        let url = endpoint(&credentials.url, method).ok_or(Failure::Unexpected)?;
        let response = self
            .client
            .post(url)
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .header(CONTENT_TYPE, "application/json")
            .body(body.to_string())
            .send()
            .await
            .map_err(|_| Failure::Unreachable)?;
        match response.status() {
            status if status.is_success() => Ok(()),
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(Failure::Refused),
            StatusCode::NOT_FOUND => Err(Failure::Missing),
            _ => Err(Failure::Unexpected),
        }
    }
}

fn gone(failure: Failure) -> Result<(), Failure> {
    if failure == Failure::Missing {
        Ok(())
    } else {
        Err(failure)
    }
}

/// The room API's address for `method` on the server at `url`: its HTTP twin, path kept.
pub(crate) fn endpoint(url: &str, method: &str) -> Option<Url> {
    let mut parsed = Url::parse(url).ok()?;
    let scheme = match parsed.scheme() {
        "wss" => "https",
        "ws" => "http",
        _ => return None,
    };
    parsed.set_scheme(scheme).ok()?;
    let path = format!(
        "{}/twirp/livekit.RoomService/{method}",
        parsed.path().trim_end_matches('/')
    );
    parsed.set_path(&path);
    Some(parsed)
}
