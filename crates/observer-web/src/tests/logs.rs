//! The log channels over HTTP: who reads them, who sees the private ones, what an odd query gets,
//! their settings, and the two topics that bring new lines.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use super::live::{receive, send};
use super::{OWNER_PASSWORD, Server};

const DASHBOARD_VIEW: &str = "1";
const SETTINGS_VIEW: &str = "200";
const SETTINGS_MANAGE: &str = "600";
const LOGS_VIEW: &str = "400000000";
const LOGS_PRIVATE: &str = "800000000";
const LOGS: &str = "/api/servers/default/logs";

fn names(channels: &Value) -> Vec<String> {
    channels["channels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|channel| channel["name"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn the_lines_are_read_under_their_permission_and_the_private_channels_under_another() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let nobody = server.member(&owner, "alan", DASHBOARD_VIEW).await;
    let reader = server.member(&owner, "grace", LOGS_VIEW).await;
    let trusted = server.member(&owner, "hopper", LOGS_PRIVATE).await;
    let channels = format!("{LOGS}/channels");

    let refused = server.call(Method::GET, LOGS, Some(&nobody), None).await;
    let page = server.call(Method::GET, LOGS, Some(&reader), None).await;
    let public = server.call(Method::GET, &channels, Some(&reader), None).await;
    let all = server.call(Method::GET, &channels, Some(&trusted), None).await;

    assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.text);
    assert_eq!(page.status, StatusCode::OK, "{}", page.text);
    assert_eq!(page.json(), json!({ "lines": [], "next": null }));
    assert_eq!(
        names(&public.json()),
        [
            "observer.connections",
            "observer.bans",
            "observer.kicks",
            "observer.messages",
            "observer.server",
            "observer.clothing"
        ]
    );
    assert_eq!(
        names(&all.json()),
        [
            "observer.connections",
            "observer.bans",
            "observer.kicks",
            "observer.messages",
            "observer.console",
            "observer.server",
            "observer.staff",
            "observer.clothing"
        ]
    );
    assert_eq!(
        all.json()["channels"][4],
        json!({ "name": "observer.console", "observer": true, "private": true, "lines": 0, "lastAt": null })
    );
}

#[tokio::test]
async fn a_query_naming_no_channel_or_no_licence_is_refused_rather_than_ignored() {
    let server = Server::new().await;
    let owner = server.owner().await;

    for query in [
        "channels=Bank",
        "channels=bank,",
        "player=steam:1",
        "colour=red",
        "before=first",
    ] {
        let reply = server
            .call(Method::GET, &format!("{LOGS}?{query}"), Some(&owner), None)
            .await;

        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{query}: {}", reply.text);
    }
    let named = server
        .call(
            Method::GET,
            &format!(
                "{LOGS}?channels=bank,observer.bans&player=license:abc&search=ada%20500&from=2026-12-01T00:00:00Z&to=2026-12-07T00:00:00Z&before=40&limit=500"
            ),
            Some(&owner),
            None,
        )
        .await;
    assert_eq!(named.status, StatusCode::OK, "{}", named.text);
}

#[tokio::test]
async fn the_retention_and_the_private_channels_are_settings_with_the_settings_permissions() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let reader = server.member(&owner, "grace", LOGS_VIEW).await;
    let viewer = server.member(&owner, "alan", SETTINGS_VIEW).await;
    let manager = server.member(&owner, "sarah", SETTINGS_MANAGE).await;
    let path = format!("{LOGS}/settings");
    let settings =
        |days: u16, private: &[&str]| Some(json!({ "retentionDays": days, "privateChannels": private }));

    let hidden = server.call(Method::GET, &path, Some(&reader), None).await;
    let read = server.call(Method::GET, &path, Some(&viewer), None).await;
    let by_viewer = server
        .call(Method::PUT, &path, Some(&viewer), settings(90, &[]))
        .await;
    let wrong = server
        .call(
            Method::PUT,
            &path,
            Some(&manager),
            settings(90, &["observer.bans"]),
        )
        .await;
    let changed = server
        .call(
            Method::PUT,
            &path,
            Some(&manager),
            settings(90, &["money", "admin"]),
        )
        .await;

    assert_eq!(hidden.status, StatusCode::FORBIDDEN);
    assert_eq!(read.json(), json!({ "retentionDays": 30, "privateChannels": [] }));
    assert_eq!(by_viewer.status, StatusCode::FORBIDDEN);
    assert_eq!(wrong.code(), "invalid_logs_settings");
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.text);
    assert_eq!(
        changed.json(),
        json!({ "retentionDays": 90, "privateChannels": ["admin", "money"] })
    );
    let audited = server.audited("logs_settings_changed").await;
    assert_eq!(audited.len(), 1);
    assert_eq!(audited[0]["details"]["from"]["retentionDays"], 30);
}

#[tokio::test]
async fn new_lines_are_followed_with_their_permissions_and_go_with_their_feature() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let reader = server.member(&owner, "grace", LOGS_VIEW).await;
    let public = json!({ "type": "sub", "topic": "server.logs" });
    let private = json!({ "type": "sub", "topic": "server.logs.private" });
    let mut socket = server.socket(&reader).await;
    let mut owners = server.socket(&owner).await;

    send(&mut socket, public.clone()).await;
    let snapshot = receive(&mut socket).await;
    send(&mut socket, private.clone()).await;
    let forbidden = receive(&mut socket).await;
    send(&mut owners, private).await;
    let owners_snapshot = receive(&mut owners).await;
    let reauth = server
        .call(
            Method::POST,
            "/api/auth/reauth",
            Some(&owner),
            Some(json!({ "password": OWNER_PASSWORD })),
        )
        .await;
    let switched = server
        .call(
            Method::PUT,
            "/api/features/logs",
            Some(&owner),
            Some(json!({ "enabled": false })),
        )
        .await;
    let withdrawn = receive(&mut socket).await;
    let page = server.call(Method::GET, LOGS, Some(&owner), None).await;

    assert_eq!(
        snapshot,
        json!({ "type": "snapshot", "topic": "server.logs", "data": { "latestId": null } })
    );
    assert_eq!(
        forbidden,
        json!({ "type": "unsubscribed", "topic": "server.logs.private", "reason": "forbidden" })
    );
    assert_eq!(owners_snapshot["topic"], "server.logs.private");
    assert_eq!(reauth.status, StatusCode::NO_CONTENT, "{}", reauth.text);
    assert_eq!(switched.status, StatusCode::OK, "{}", switched.text);
    let logs = &switched.json()["features"][10];
    assert_eq!(logs["feature"], "logs");
    assert_eq!(logs["reach"]["routes"], json!(["/servers/{server}/logs"]));
    assert_eq!(
        logs["reach"]["topics"],
        json!(["server.logs", "server.logs.private"])
    );
    assert_eq!(logs["reach"]["files"][0]["path"], "logs.sqlite3");
    assert_eq!(
        withdrawn,
        json!({ "type": "unsubscribed", "topic": "server.logs", "reason": "disabled" })
    );
    assert_eq!(
        page.json(),
        json!({ "code": "feature_disabled", "params": { "feature": "logs" } })
    );
}
