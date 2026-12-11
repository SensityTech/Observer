//! The death recordings: off until the owner turns them on with the player views, seen and managed
//! under their own two permissions, their settings under the settings' permissions.

use axum::http::{Method, StatusCode};
use serde_json::json;

use super::{Server, Session};

const RECORDINGS: &str = "/api/servers/default/recordings";
const MARKS: &str = "/api/servers/default/recordings/marks";
const SETTINGS: &str = "/api/servers/default/recordings/settings";
const KAITO: &str = "license:00000000000000000000000000000000000000a1";
const PLAYERS_VIEW: &str = "4000";
const RECORDINGS_VIEW: &str = "80000004000";
const RECORDINGS_MANAGE: &str = "180000004000";

impl Server {
    async fn turn(&self, owner: &Session, feature: &str, enabled: bool) {
        let path = format!("/api/features/{feature}");
        let reply = self
            .call(
                Method::PUT,
                &path,
                Some(owner),
                Some(json!({ "enabled": enabled })),
            )
            .await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    }
}

#[tokio::test]
async fn the_recordings_run_once_the_owner_turns_them_on_with_the_player_views() {
    let server = Server::new().await;
    let owner = server.owner().await;

    let off = server.call(Method::GET, RECORDINGS, Some(&owner), None).await;
    server.turn(&owner, "recordings", true).await;
    let without_views = server.call(Method::GET, RECORDINGS, Some(&owner), None).await;
    server.turn(&owner, "recordings", false).await;
    server.turn(&owner, "views", true).await;
    server.turn(&owner, "recordings", true).await;
    let on = server.call(Method::GET, RECORDINGS, Some(&owner), None).await;
    server.turn(&owner, "players", false).await;
    let without_players = server.call(Method::GET, RECORDINGS, Some(&owner), None).await;

    assert_eq!(off.status, StatusCode::NOT_FOUND);
    assert_eq!(off.code(), "feature_disabled");
    assert_eq!(off.json()["params"]["feature"], "recordings");
    assert_eq!(
        without_views.status,
        StatusCode::NOT_FOUND,
        "{}",
        without_views.text
    );
    assert_eq!(without_views.json()["params"]["held"], "requires");
    assert_eq!(on.status, StatusCode::OK, "{}", on.text);
    assert_eq!(
        on.json(),
        json!({ "recordings": [], "keep": 100, "usedBytes": 0 })
    );
    assert_eq!(
        without_players.status,
        StatusCode::NOT_FOUND,
        "the players off stop the views, and the recordings with them"
    );
}

#[tokio::test]
async fn seeing_the_recordings_and_marking_a_player_take_two_permissions() {
    let server = Server::new().await;
    let owner = server.owner().await;
    server.turn(&owner, "views", true).await;
    server.turn(&owner, "recordings", true).await;
    let player_viewer = server.member(&owner, "grace", PLAYERS_VIEW).await;
    let viewer = server.member(&owner, "hopper", RECORDINGS_VIEW).await;
    let manager = server.member(&owner, "lovelace", RECORDINGS_MANAGE).await;
    let mark = format!("{MARKS}/{KAITO}");
    let note = json!({ "note": "rams people" });

    let refused = server
        .call(Method::GET, RECORDINGS, Some(&player_viewer), None)
        .await;
    let listed = server.call(Method::GET, RECORDINGS, Some(&viewer), None).await;
    let not_allowed = server
        .call(Method::PUT, &mark, Some(&viewer), Some(note.clone()))
        .await;
    let marked = server.call(Method::PUT, &mark, Some(&manager), Some(note)).await;
    let marks = server.call(Method::GET, MARKS, Some(&viewer), None).await;
    let missing = server
        .call(Method::GET, &format!("{RECORDINGS}/nothing"), Some(&viewer), None)
        .await;
    let missing_part = server
        .call(
            Method::GET,
            &format!("{RECORDINGS}/nothing/victim"),
            Some(&viewer),
            None,
        )
        .await;
    let unmarked = server.call(Method::DELETE, &mark, Some(&manager), None).await;
    let again = server.call(Method::DELETE, &mark, Some(&manager), None).await;

    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.text);
    assert_eq!(not_allowed.status, StatusCode::FORBIDDEN);
    assert_eq!(marked.status, StatusCode::OK, "{}", marked.text);
    assert_eq!(marked.json()["license"], KAITO);
    assert_eq!(marked.json()["markedBy"], "lovelace");
    assert_eq!(marked.json()["note"], "rams people");
    assert_eq!(marks.json().as_array().unwrap().len(), 1, "{}", marks.text);
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(missing.code(), "recording_not_found");
    assert_eq!(missing_part.code(), "recording_not_found");
    assert_eq!(unmarked.status, StatusCode::NO_CONTENT, "{}", unmarked.text);
    assert_eq!(again.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_recordings_settings_are_read_and_changed_under_the_settings_permissions() {
    let server = Server::new().await;
    let owner = server.owner().await;
    server.turn(&owner, "views", true).await;
    server.turn(&owner, "recordings", true).await;
    let manager = server.member(&owner, "lovelace", RECORDINGS_MANAGE).await;

    let refused = server.call(Method::GET, SETTINGS, Some(&manager), None).await;
    let read = server.call(Method::GET, SETTINGS, Some(&owner), None).await;
    let invalid = server
        .call(
            Method::PUT,
            SETTINGS,
            Some(&owner),
            Some(json!({ "minutes": 9, "keep": 100, "killer": true })),
        )
        .await;
    let changed = server
        .call(
            Method::PUT,
            SETTINGS,
            Some(&owner),
            Some(json!({ "minutes": 5, "keep": 10, "killer": false })),
        )
        .await;
    let list = server.call(Method::GET, RECORDINGS, Some(&owner), None).await;

    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(read.json(), json!({ "minutes": 2, "keep": 100, "killer": true }));
    assert_eq!(invalid.code(), "invalid_recordings_settings");
    assert_eq!(invalid.json()["params"]["minutes"], json!([1, 5]));
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.text);
    assert_eq!(
        changed.json(),
        json!({ "minutes": 5, "keep": 10, "killer": false })
    );
    assert_eq!(list.json()["keep"], 10);
}
