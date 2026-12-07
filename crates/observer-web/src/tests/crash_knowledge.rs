//! The crash knowledge routes: off until the owner turns the feature on, read with the drops'
//! statistics, written and shared under their own permission.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use super::{Server, Session};

const BASE: &str = "/api/servers/default/crash-knowledge";

fn note(cause: &str) -> Value {
    json!({
        "match": { "module": "GTA5.exe" },
        "title": "The game's executable crashes",
        "cause": cause,
        "playerFix": "",
        "serverFix": "",
        "resource": null,
        "links": ["https://forum.cfx.re/"],
        "confidence": "suspected",
    })
}

impl Server {
    async fn turn_crash_knowledge(&self, owner: &Session) {
        let reply = self
            .call(
                Method::PUT,
                "/api/features/crashKnowledge",
                Some(owner),
                Some(json!({ "enabled": true })),
            )
            .await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    }
}

#[tokio::test]
async fn the_crash_knowledge_is_off_until_the_owner_turns_it_on() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let off = server.call(Method::GET, BASE, Some(&owner), None).await;
    assert_eq!(off.status, StatusCode::NOT_FOUND);
    assert_eq!(off.code(), "feature_disabled");
    assert_eq!(off.json()["params"]["feature"], "crashKnowledge");

    server.turn_crash_knowledge(&owner).await;
    let on = server.call(Method::GET, BASE, Some(&owner), None).await;
    assert_eq!(on.status, StatusCode::OK, "{}", on.text);
    let explained = server
        .call(
            Method::GET,
            &format!("{BASE}/explain?range=7d"),
            Some(&owner),
            None,
        )
        .await;
    assert_eq!(explained.status, StatusCode::OK, "{}", explained.text);
    assert_eq!(explained.json()["explained"], 0);
}

#[tokio::test]
async fn a_statistics_viewer_reads_the_base_and_only_a_writer_changes_or_shares_it() {
    let server = Server::new().await;
    let owner = server.owner().await;
    server.turn_crash_knowledge(&owner).await;
    // DROPS_VIEW, then CRASH_NOTES_WRITE.
    let reader = server.member(&owner, "grace", "10000").await;
    let writer = server.member(&owner, "kenji", "10000000000").await;

    let refused = server
        .call(Method::POST, BASE, Some(&reader), Some(note("Old driver.")))
        .await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    let created = server
        .call(Method::POST, BASE, Some(&writer), Some(note("Old driver.")))
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
    let id = created.json()["id"].as_i64().unwrap();
    assert_eq!(created.json()["author"], "kenji");

    let unsafe_link = {
        let mut body = note("x");
        body["links"] = json!(["javascript:alert(1)"]);
        server.call(Method::POST, BASE, Some(&writer), Some(body)).await
    };
    assert_eq!(unsafe_link.status, StatusCode::BAD_REQUEST);
    assert_eq!(unsafe_link.code(), "invalid_crash_note");
    assert_eq!(unsafe_link.json()["params"]["problem"], "link");

    let listed = server.call(Method::GET, BASE, Some(&reader), None).await;
    assert_eq!(listed.json()["notes"][0]["note"]["cause"], "Old driver.");

    let stale = server
        .call(
            Method::PUT,
            &format!("{BASE}/{id}"),
            Some(&writer),
            Some(json!({ "version": 7, "note": note("Changed.") })),
        )
        .await;
    assert_eq!(stale.status, StatusCode::CONFLICT);
    assert_eq!(stale.json()["params"]["version"], 1);

    let reader_export = server
        .call(Method::GET, &format!("{BASE}/export"), Some(&reader), None)
        .await;
    assert_eq!(reader_export.status, StatusCode::FORBIDDEN);
    let export = server
        .call(Method::GET, &format!("{BASE}/export"), Some(&writer), None)
        .await;
    assert_eq!(export.status, StatusCode::OK);
    assert!(
        export.headers["content-disposition"]
            .to_str()
            .unwrap()
            .starts_with("attachment")
    );
    let file: Value = serde_json::from_str(&export.text).unwrap();
    assert_eq!(file["format"], "observer.crash-knowledge");

    let preview = server
        .call(
            Method::POST,
            &format!("{BASE}/import/preview"),
            Some(&writer),
            Some(json!({ "file": file, "take": [] })),
        )
        .await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.text);
    assert_eq!(preview.json()["same"], 1);

    let deleted = server
        .call(Method::DELETE, &format!("{BASE}/{id}"), Some(&writer), None)
        .await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
}
