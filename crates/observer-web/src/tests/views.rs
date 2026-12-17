//! The player views: off until the owner turns them on, behind their own permission, and a view's
//! socket behind a ticket as well.

use axum::http::{Method, StatusCode};
use observer_domain::views::PROTOCOL;
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;

use super::live::receive;
use super::{HOST, ORIGIN, Reply, Server, Session};

const VIEWS: &str = "/api/servers/default/views";
const STATUS: &str = "/api/servers/default/views/status";
const PLAYERS_VIEW: &str = "4000";
const PLAYERS_WATCH: &str = "8000004000";

impl Server {
    async fn turn_views(&self, owner: &Session, enabled: bool) -> Reply {
        self.call(
            Method::PUT,
            "/api/features/views",
            Some(owner),
            Some(json!({ "enabled": enabled })),
        )
        .await
    }

    /// The upgrade the panel sends for the view of the player under `net_id`, and the socket's
    /// first message; a refusal of the gate answers with its status.
    async fn watch(&self, session: &Session, net_id: &str) -> Result<Value, StatusCode> {
        let ticket = self.ticket(session).await;
        let mut request = format!("ws://{HOST}{VIEWS}/{net_id}?ticket={ticket}")
            .into_client_request()
            .unwrap();
        let headers = request.headers_mut();
        headers.insert("origin", HeaderValue::from_static(ORIGIN));
        headers.insert("cookie", HeaderValue::from_str(&session.cookie).unwrap());
        headers.insert("sec-websocket-protocol", HeaderValue::from_static(PROTOCOL));
        let mut socket = self.handshake(request).await?;
        Ok(receive(&mut socket).await)
    }
}

#[tokio::test]
async fn the_player_views_are_off_until_the_owner_turns_them_on() {
    let server = Server::new().await;
    let owner = server.owner().await;

    let off = server.call(Method::GET, VIEWS, Some(&owner), None).await;
    let switches = server
        .call(Method::GET, "/api/features", Some(&owner), None)
        .await;
    let turned_on = server.turn_views(&owner, true).await;
    let on = server.call(Method::GET, VIEWS, Some(&owner), None).await;

    assert_eq!(off.status, StatusCode::NOT_FOUND);
    assert_eq!(off.code(), "feature_disabled");
    assert_eq!(off.json()["params"]["feature"], "views");
    let views = switches.json()["features"]
        .as_array()
        .unwrap()
        .iter()
        .find(|feature| feature["feature"] == "views")
        .cloned()
        .unwrap();
    assert_eq!(
        (&views["enabled"], &views["running"]),
        (&json!(false), &json!(false))
    );
    assert_eq!(views["turnOn"], "nextServerStart");
    assert_eq!(views["requires"], json!(["players"]));
    assert_eq!(turned_on.status, StatusCode::OK, "{}", turned_on.text);
    assert_eq!(on.status, StatusCode::OK, "{}", on.text);
    assert_eq!(
        on.json(),
        json!({ "views": [], "limits": { "players": 3, "viewers": 10, "minutes": 30 } })
    );
}

#[tokio::test]
async fn watching_a_player_takes_its_own_permission_and_a_ticket() {
    let server = Server::new().await;
    let owner = server.owner().await;
    server.turn_views(&owner, true).await;
    let viewer = server.member(&owner, "grace", PLAYERS_VIEW).await;
    let watcher = server.member(&owner, "hopper", PLAYERS_WATCH).await;

    let listed = server.call(Method::GET, VIEWS, Some(&viewer), None).await;
    let refused = server.watch(&viewer, "1").await;
    let allowed = server.call(Method::GET, VIEWS, Some(&watcher), None).await;
    // Past its gate, a view needs a running server, which the open socket says.
    let stopped = server.watch(&watcher, "1").await.unwrap();

    assert_eq!(listed.status, StatusCode::FORBIDDEN);
    assert_eq!(refused.err(), Some(StatusCode::FORBIDDEN));
    assert_eq!(allowed.status, StatusCode::OK, "{}", allowed.text);
    assert_eq!(
        stopped,
        json!({ "type": "refused", "error": { "code": "server_not_running", "params": {} } })
    );
}

#[tokio::test]
async fn the_views_say_whether_they_run_to_who_may_watch_even_while_they_are_off() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let viewer = server.member(&owner, "grace", PLAYERS_VIEW).await;

    let off = server.call(Method::GET, STATUS, Some(&owner), None).await;
    let refused = server.call(Method::GET, STATUS, Some(&viewer), None).await;
    server.turn_views(&owner, true).await;
    let on = server.call(Method::GET, STATUS, Some(&owner), None).await;

    assert_eq!(off.status, StatusCode::OK, "{}", off.text);
    assert_eq!(off.json(), json!({ "running": false, "livekit": false }));
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(on.json(), json!({ "running": true, "livekit": false }));
}

#[tokio::test]
async fn a_view_is_refused_while_the_feature_is_off_even_with_the_permission() {
    let server = Server::new().await;
    let owner = server.owner().await;

    assert_eq!(server.watch(&owner, "1").await.err(), Some(StatusCode::NOT_FOUND));
}
