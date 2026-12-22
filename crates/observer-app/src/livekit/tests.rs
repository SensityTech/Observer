use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};

use axum::Router;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::routing::post;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::Timestamp;
use observer_domain::audit::AuditAction;
use observer_domain::backups::Secret;
use observer_domain::error::ErrorCode;
use observer_domain::livekit::LiveKitSettingsRequest;
use serde_json::Value;

use super::token::{Claims, VideoGrant, sign};
use super::*;
use crate::tests::Lab;

const KEY: &str = "APIkey";
const SECRET: &str = "secret of the server";
/// What a LiveKit server makes: no space.
const SERVER_SECRET: &str = "Sx9secretOfTheServer";

/// A LiveKit server's room API: it answers `status` and keeps what it was asked.
#[derive(Clone)]
struct FakeLiveKit {
    status: Arc<Mutex<StatusCode>>,
    calls: Arc<Mutex<Vec<(String, Value, Value)>>>,
    address: SocketAddr,
}

impl FakeLiveKit {
    #[expect(
        clippy::disallowed_methods,
        reason = "a fake LiveKit's routes, not Observer's API"
    )]
    async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let fake = Self {
            status: Arc::new(Mutex::new(StatusCode::OK)),
            calls: Arc::default(),
            address: listener.local_addr().unwrap(),
        };
        let app = Router::new()
            .route("/twirp/livekit.RoomService/{method}", post(answer))
            .with_state(fake.clone());
        tokio::spawn(async move { axum::serve(listener, app).await });
        fake
    }

    fn url(&self) -> String {
        format!("ws://{}", self.address)
    }

    fn answer_with(&self, status: StatusCode) {
        *self.status.lock().unwrap_or_else(PoisonError::into_inner) = status;
    }

    /// Each call: its method, the token's claims and the body.
    fn calls(&self) -> Vec<(String, Value, Value)> {
        self.calls.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

async fn answer(
    State(fake): State<FakeLiveKit>,
    Path(method): Path<String>,
    headers: HeaderMap,
    body: String,
) -> StatusCode {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .unwrap_or_default();
    fake.calls.lock().unwrap_or_else(PoisonError::into_inner).push((
        method,
        claims(token),
        serde_json::from_str(&body).unwrap_or_default(),
    ));
    *fake.status.lock().unwrap_or_else(PoisonError::into_inner)
}

fn claims(token: &str) -> Value {
    let payload = token.split('.').nth(1).unwrap_or_default();
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).unwrap_or_default()).unwrap_or_default()
}

fn request(url: &str, secret: Option<&str>, version: Option<i64>) -> LiveKitSettingsRequest {
    LiveKitSettingsRequest {
        url: url.to_owned(),
        api_key: KEY.to_owned(),
        api_secret: secret.map(Secret::new),
        version,
    }
}

#[test]
fn a_token_is_the_jwt_any_implementation_signs_from_the_same_claims() {
    let claims = Claims::new(
        KEY,
        "player-7",
        None,
        Timestamp::from_second(1_765_000_000).unwrap(),
        Duration::from_secs(600),
    );

    let token = sign(&claims, VideoGrant::publisher("view1"), &Secret::new(SECRET));

    // Signed by Python's `hmac` from the same JSON, written out by hand.
    assert_eq!(
        token,
        "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJBUElrZXkiLCJzdWIiOiJwbGF5ZXItNyIsIm5iZiI6MTc2NDk5OTk0MCwiZXhwIjoxNzY1MDAwNjAwLCJ2aWRlbyI6eyJyb29tIjoidmlldzEiLCJyb29tSm9pbiI6dHJ1ZSwiY2FuUHVibGlzaCI6dHJ1ZSwiY2FuU3Vic2NyaWJlIjpmYWxzZSwiY2FuUHVibGlzaERhdGEiOmZhbHNlLCJjYW5VcGRhdGVPd25NZXRhZGF0YSI6ZmFsc2V9fQ.apd4_UXVlCxCaETVGqWZC7rSvySqeFL9YS-dUJZNpjQ"
    );
}

#[test]
fn a_viewer_receives_the_view_hidden_and_may_publish_nothing() {
    let claims = Claims::new(KEY, "staff-1", Some("ada"), Timestamp::UNIX_EPOCH, TOKEN_FOR);

    let video = &self::claims(&sign(&claims, VideoGrant::viewer("view1"), &Secret::new(SECRET)))["video"];

    assert_eq!(video["room"], "view1");
    assert_eq!(video["roomJoin"], true);
    assert_eq!(video["canSubscribe"], true);
    assert_eq!(video["canPublish"], false);
    assert_eq!(video["canPublishData"], false);
    assert_eq!(video["hidden"], true);
}

#[test]
fn only_a_websocket_address_with_a_host_and_nothing_after_its_path_is_taken() {
    for url in [
        "wss://live.example.com",
        "ws://127.0.0.1:7880",
        "wss://example.com/livekit/",
    ] {
        assert!(check_url(url).is_ok(), "{url}");
    }
    assert_eq!(
        check_url(" wss://live.example.com/ ").unwrap(),
        "wss://live.example.com"
    );
    for url in [
        "https://live.example.com",
        "live.example.com",
        "wss://user:pass@live.example.com",
        "wss://live.example.com/?token=1",
        "wss://live.example.com/#room",
        "",
    ] {
        assert!(check_url(url).is_err(), "{url}");
    }
}

#[test]
fn the_panel_may_reach_the_server_s_websocket_and_its_http_twin() {
    assert_eq!(
        connect_sources("wss://live.example.com/livekit").as_deref(),
        Some("wss://live.example.com https://live.example.com")
    );
    assert_eq!(
        connect_sources("ws://192.168.1.9:7880").as_deref(),
        Some("ws://192.168.1.9:7880 http://192.168.1.9:7880")
    );
}

#[test]
fn the_room_api_lives_on_the_server_s_http_twin_under_its_path() {
    assert_eq!(
        rooms::endpoint("wss://live.example.com/livekit", "DeleteRoom")
            .unwrap()
            .as_str(),
        "https://live.example.com/livekit/twirp/livekit.RoomService/DeleteRoom"
    );
    assert_eq!(
        rooms::endpoint("ws://127.0.0.1:7880", "ListRooms")
            .unwrap()
            .as_str(),
        "http://127.0.0.1:7880/twirp/livekit.RoomService/ListRooms"
    );
}

#[tokio::test]
async fn the_server_is_saved_once_it_takes_the_key_and_audited_without_its_secret() {
    let lab = Lab::new().await;
    let owner = lab.owner().await;
    let caller = lab.caller(&owner).await;
    let fake = FakeLiveKit::start().await;
    let livekit = LiveKit::new(lab.db.clone(), lab.clock.clone()).unwrap();
    assert!(!livekit.configured());

    let saved = livekit
        .save_settings(&caller, request(&fake.url(), Some(SERVER_SECRET), None))
        .await
        .unwrap();

    assert_eq!(saved.url, fake.url());
    assert!(livekit.configured());
    let calls = fake.calls();
    assert_eq!(calls[0].0, "ListRooms");
    assert_eq!(calls[0].1["iss"], KEY);
    assert_eq!(calls[0].1["video"]["roomList"], true);
    let entry = &lab.entries(AuditAction::LivekitSettingsChanged).await[0];
    assert_eq!(entry.details["apiSecretChanged"], true);
    assert!(!entry.details.to_string().contains(SERVER_SECRET));

    let again = livekit
        .save_settings(&caller, request(&fake.url(), None, Some(saved.version)))
        .await
        .unwrap();
    assert_eq!(again.version, 2, "the secret kept");
    let stale = livekit
        .save_settings(&caller, request(&fake.url(), None, Some(saved.version)))
        .await
        .unwrap_err();
    assert_eq!(stale.code(), Some(ErrorCode::Conflict));
}

#[tokio::test]
async fn a_server_that_refuses_the_key_is_not_saved() {
    let lab = Lab::new().await;
    let owner = lab.owner().await;
    let caller = lab.caller(&owner).await;
    let fake = FakeLiveKit::start().await;
    fake.answer_with(StatusCode::UNAUTHORIZED);
    let livekit = LiveKit::new(lab.db.clone(), lab.clock.clone()).unwrap();

    let refused = livekit
        .save_settings(&caller, request(&fake.url(), Some(SERVER_SECRET), None))
        .await
        .unwrap_err();

    assert_eq!(refused.code(), Some(ErrorCode::LivekitUnavailable));
    let Error::Refused(refusal) = &refused else {
        panic!("{refused}");
    };
    assert_eq!(refusal.params["reason"], "refused");
    assert_eq!(livekit.settings().await.unwrap(), None);
    let first = livekit
        .save_settings(&caller, request(&fake.url(), None, None))
        .await
        .unwrap_err();
    assert_eq!(
        first.code(),
        Some(ErrorCode::InvalidLivekitSettings),
        "the first save needs the secret"
    );
}

#[tokio::test]
async fn a_join_is_signed_for_its_room_and_closing_or_putting_out_calls_the_room_api() {
    let lab = Lab::new().await;
    let owner = lab.owner().await;
    let caller = lab.caller(&owner).await;
    let fake = FakeLiveKit::start().await;
    let livekit = LiveKit::new(lab.db.clone(), lab.clock.clone()).unwrap();
    let missing = livekit.room("view1".to_owned()).await.unwrap_err();
    assert_eq!(missing.code(), Some(ErrorCode::LivekitNotConfigured));
    livekit
        .save_settings(&caller, request(&fake.url(), Some(SERVER_SECRET), None))
        .await
        .unwrap();

    let room = livekit.room("view1".to_owned()).await.unwrap();
    let join = livekit.join(&room, "player-7", None, Role::Publisher).await;
    livekit.close(room.clone());
    livekit.put_out(room, "staff-1".to_owned());
    livekit.close_all().await;

    assert_eq!(join.url, fake.url());
    assert_eq!(claims(&join.token)["video"]["canPublish"], true);
    let calls = fake.calls();
    let delete = calls.iter().find(|call| call.0 == "DeleteRoom").unwrap();
    assert_eq!(delete.2["room"], "view1");
    assert_eq!(delete.1["video"]["roomCreate"], true);
    let remove = calls.iter().find(|call| call.0 == "RemoveParticipant").unwrap();
    assert_eq!(remove.2["identity"], "staff-1");
    assert_eq!(remove.1["video"]["roomAdmin"], true);
    assert_eq!(remove.1["video"]["room"], "view1");
}

#[tokio::test]
async fn a_room_stays_on_the_server_it_was_opened_on_once_the_owner_has_another_or_none() {
    let lab = Lab::new().await;
    let owner = lab.owner().await;
    let caller = lab.caller(&owner).await;
    let first = FakeLiveKit::start().await;
    let second = FakeLiveKit::start().await;
    let livekit = LiveKit::new(lab.db.clone(), lab.clock.clone()).unwrap();
    let saved = livekit
        .save_settings(&caller, request(&first.url(), Some(SERVER_SECRET), None))
        .await
        .unwrap();
    let room = livekit.room("view1".to_owned()).await.unwrap();

    livekit
        .save_settings(&caller, request(&second.url(), None, Some(saved.version)))
        .await
        .unwrap();
    let join = livekit.join(&room, "staff-1", None, Role::Viewer).await;
    livekit.put_out(room.clone(), "staff-1".to_owned());
    livekit.close_all().await;
    livekit.remove_settings(&caller).await.unwrap();
    livekit.close(room);
    livekit.close_all().await;

    let asked = |fake: &FakeLiveKit| -> Vec<String> { fake.calls().into_iter().map(|call| call.0).collect() };
    assert_eq!(join.url, first.url());
    assert_eq!(asked(&first), ["ListRooms", "RemoveParticipant", "DeleteRoom"]);
    assert_eq!(asked(&second), ["ListRooms"]);
}

#[tokio::test]
async fn a_room_is_closed_with_the_key_saved_last_for_its_server() {
    let lab = Lab::new().await;
    let owner = lab.owner().await;
    let caller = lab.caller(&owner).await;
    let fake = FakeLiveKit::start().await;
    let livekit = LiveKit::new(lab.db.clone(), lab.clock.clone()).unwrap();
    let saved = livekit
        .save_settings(&caller, request(&fake.url(), Some(SERVER_SECRET), None))
        .await
        .unwrap();
    let room = livekit.room("view1".to_owned()).await.unwrap();
    let renewed = LiveKitSettingsRequest {
        api_key: "APIrenewed".to_owned(),
        ..request(&fake.url(), Some(SERVER_SECRET), Some(saved.version))
    };
    livekit.save_settings(&caller, renewed).await.unwrap();

    livekit.close(room);
    livekit.close_all().await;

    let calls = fake.calls();
    let delete = calls.iter().find(|call| call.0 == "DeleteRoom").unwrap();
    assert_eq!(delete.1["iss"], "APIrenewed");
}
