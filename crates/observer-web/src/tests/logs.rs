//! The log channels over HTTP: who reads them, who sees the private ones, what an odd query gets,
//! their settings, the topics that bring new lines and alerts, the export and the saved searches.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use super::live::{receive, send};
use super::{OWNER_PASSWORD, Server};

const DASHBOARD_VIEW: &str = "1";
const SETTINGS_VIEW: &str = "200";
const SETTINGS_MANAGE: &str = "600";
const LOGS_VIEW: &str = "400000000";
const LOGS_PRIVATE: &str = "800000000";
const LOGS_EXPORT: &str = "40000000000";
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
    assert_eq!(
        read.json(),
        json!({
            "settings": { "retentionDays": 30, "privateChannels": [], "channels": [], "alerts": [] },
            "roles": [],
        })
    );
    assert_eq!(by_viewer.status, StatusCode::FORBIDDEN);
    assert_eq!(wrong.code(), "invalid_logs_settings");
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.text);
    assert_eq!(
        changed.json(),
        json!({ "retentionDays": 90, "privateChannels": ["admin", "money"], "channels": [], "alerts": [] })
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
        json!(["server.logs", "server.logs.private", "server.logs.alerts"])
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

#[tokio::test]
async fn an_export_takes_its_own_permission_comes_as_the_format_asked_and_is_audited() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let reader = server.member(&owner, "grace", LOGS_VIEW).await;
    let exporter = server.member(&owner, "hopper", LOGS_EXPORT).await;
    let export = format!("{LOGS}/export");

    let refused = server
        .call(Method::GET, &format!("{export}?format=csv"), Some(&reader), None)
        .await;
    let csv = server
        .call(
            Method::GET,
            &format!("{export}?format=csv&channels=bank&level=warning"),
            Some(&exporter),
            None,
        )
        .await;
    let jsonl = server
        .call(
            Method::GET,
            &format!("{export}?format=jsonl"),
            Some(&exporter),
            None,
        )
        .await;
    let odd = server
        .call(
            Method::GET,
            &format!("{export}?format=xml"),
            Some(&exporter),
            None,
        )
        .await;
    let paged = server
        .call(
            Method::GET,
            &format!("{export}?format=csv&before=4"),
            Some(&exporter),
            None,
        )
        .await;

    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(csv.status, StatusCode::OK, "{}", csv.text);
    assert_eq!(csv.headers["content-type"], "text/csv; charset=utf-8");
    assert!(csv.text.starts_with("id,at,channel,level,text,"), "{}", csv.text);
    assert_eq!(jsonl.status, StatusCode::OK, "{}", jsonl.text);
    assert_eq!(
        jsonl.headers["content-type"],
        "application/x-ndjson; charset=utf-8"
    );
    assert_eq!(odd.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        paged.status,
        StatusCode::BAD_REQUEST,
        "an export reads from the newest line"
    );
    let audited = server.audited("logs_exported").await;
    assert_eq!(audited.len(), 2);
    assert_eq!(audited[1]["details"]["format"], "csv");
    assert_eq!(audited[1]["details"]["filter"]["channels"], "bank");
}

#[tokio::test]
async fn a_search_is_its_accounts_own_unless_shared_and_only_the_owner_deletes_anothers() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let grace = server.member(&owner, "grace", LOGS_VIEW).await;
    let alan = server.member(&owner, "alan", LOGS_VIEW).await;
    let searches = format!("{LOGS}/searches");
    let save = |name: &str, shared: bool| {
        Some(json!({
            "name": name,
            "view": { "channel": "anticheat", "search": "aimbot", "level": "warning", "period": "week" },
            "shared": shared,
        }))
    };

    let own = server
        .call(Method::POST, &searches, Some(&grace), save("Aimbots", false))
        .await;
    let shared = server
        .call(Method::POST, &searches, Some(&grace), save("Team view", true))
        .await;
    let blank = server
        .call(Method::POST, &searches, Some(&grace), save("   ", false))
        .await;
    let seen_by_alan = server.call(Method::GET, &searches, Some(&alan), None).await;
    let id = own.json()["id"].as_i64().unwrap();
    let shared_id = shared.json()["id"].as_i64().unwrap();
    let alans_edit = server
        .call(
            Method::PUT,
            &format!("{searches}/{id}"),
            Some(&alan),
            save("Mine now", true),
        )
        .await;
    let alans_delete = server
        .call(
            Method::DELETE,
            &format!("{searches}/{shared_id}"),
            Some(&alan),
            None,
        )
        .await;
    let graces_edit = server
        .call(
            Method::PUT,
            &format!("{searches}/{id}"),
            Some(&grace),
            save("Aimbots this week", false),
        )
        .await;
    let owners_delete = server
        .call(
            Method::DELETE,
            &format!("{searches}/{shared_id}"),
            Some(&owner),
            None,
        )
        .await;
    let seen_by_grace = server.call(Method::GET, &searches, Some(&grace), None).await;

    assert_eq!(own.status, StatusCode::CREATED, "{}", own.text);
    assert_eq!(own.json()["mine"], true);
    assert_eq!(own.json()["by"], "grace");
    assert_eq!(own.json()["view"]["level"], "warning");
    assert_eq!(blank.code(), "invalid_log_search");
    let alans = seen_by_alan.json();
    let names: Vec<&str> = alans["searches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|search| search["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Team view"]);
    assert_eq!(seen_by_alan.json()["searches"][0]["mine"], false);
    assert_eq!(alans_edit.status, StatusCode::NOT_FOUND);
    assert_eq!(alans_delete.status, StatusCode::NOT_FOUND);
    assert_eq!(graces_edit.json()["name"], "Aimbots this week");
    assert_eq!(owners_delete.status, StatusCode::NO_CONTENT);
    assert_eq!(seen_by_grace.json()["searches"].as_array().unwrap().len(), 1);
    assert_eq!(server.audited("log_search_saved").await.len(), 3);
    let deleted = server.audited("log_search_deleted").await;
    assert_eq!(deleted[0]["target"], "Team view");
}
