//! The clothing projects over HTTP: who reads them and who changes them, a batch of edits over a
//! revision, and the uploads, the only bodies past the API's usual cap.

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::json;

use super::{HOST, ORIGIN, Server};
use crate::SESSION_KEY_HEADER;

const DASHBOARD_VIEW: &str = "1";
const CLOTHING_VIEW: &str = "1000000000";
const CLOTHING_MANAGE: &str = "2000000000";
const CLOTHING: &str = "/api/servers/default/clothing";

#[tokio::test]
async fn the_projects_are_read_under_one_permission_and_changed_under_another() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let nobody = server.member(&owner, "alan", DASHBOARD_VIEW).await;
    let reader = server.member(&owner, "grace", CLOTHING_VIEW).await;
    let manager = server.member(&owner, "hopper", CLOTHING_MANAGE).await;
    let project = json!({ "resource": "clothes", "category": "[clothes]" });

    let refused = server.call(Method::GET, CLOTHING, Some(&nobody), None).await;
    let listed = server.call(Method::GET, CLOTHING, Some(&reader), None).await;
    let not_created = server
        .call(Method::POST, CLOTHING, Some(&reader), Some(project.clone()))
        .await;
    let created = server
        .call(Method::POST, CLOTHING, Some(&manager), Some(project))
        .await;
    let catalog = server
        .call(Method::GET, &format!("{CLOTHING}/catalog"), Some(&reader), None)
        .await;

    assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.text);
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.text);
    assert_eq!(listed.json(), json!({ "projects": [] }));
    assert_eq!(not_created.status, StatusCode::FORBIDDEN, "{}", not_created.text);
    assert_eq!(created.status, StatusCode::OK, "{}", created.text);
    assert_eq!(
        catalog.json()["behaviourFlags"][0],
        json!({ "key": "bulky", "bit": 1 })
    );

    let view = created.json();
    assert_eq!(
        view["project"]["packs"][0]["name"], "clothes",
        "the first pack is made with it"
    );
    let id = view["project"]["id"].as_str().unwrap().to_owned();
    let revision = view["revision"].as_u64().unwrap();
    let edits = format!("{CLOTHING}/{id}/edits");
    let pack = json!({ "kind": "addPack", "name": "c_pack_01", "mode": "addon", "replaceTarget": null, "autoSplit": false });
    let batch = json!({ "baseRevision": revision, "edits": [pack] });
    let edited = server
        .call(Method::POST, &edits, Some(&manager), Some(batch.clone()))
        .await;
    assert_eq!(edited.status, StatusCode::OK, "{}", edited.text);
    assert_eq!(edited.json()["project"]["packs"][1]["name"], "c_pack_01");

    let stale = server
        .call(Method::POST, &edits, Some(&manager), Some(batch))
        .await;
    assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.text);
    assert_eq!(stale.json()["code"], "clothing_revision_moved");
    assert_eq!(stale.json()["params"]["revision"], revision + 1);
}

#[tokio::test]
async fn a_file_past_the_usual_cap_goes_only_to_the_uploads() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let upload = server
        .call(Method::POST, &format!("{CLOTHING}/uploads"), Some(&owner), None)
        .await;
    assert_eq!(upload.status, StatusCode::OK, "{}", upload.text);
    let id = upload.json()["id"].as_str().unwrap().to_owned();
    let large = vec![7_u8; 3 * 1024 * 1024];

    let raw = |path: &str| {
        Request::builder()
            .method(Method::PUT)
            .uri(path)
            .header(header::HOST, HOST)
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .header(header::CONTENT_LENGTH, large.len())
            .header(header::COOKIE, &owner.cookie)
            .header(SESSION_KEY_HEADER, &owner.key)
            .body(Body::from(large.clone()))
            .unwrap()
    };
    let sent = server
        .send(raw(&format!(
            "{CLOTHING}/uploads/{id}/files?path=male/jbib_000_u.ydd"
        )))
        .await;
    assert_eq!(sent.status, StatusCode::OK, "{}", sent.text);
    assert_eq!(sent.json()["files"], 1);

    let climbing = server
        .send(raw(&format!("{CLOTHING}/uploads/{id}/files?path=../server.cfg")))
        .await;
    assert_eq!(
        climbing.json()["params"]["reason"],
        "badPath",
        "{}",
        climbing.text
    );

    let elsewhere = server.send(raw("/api/users")).await;
    assert_eq!(
        elsewhere.status,
        StatusCode::PAYLOAD_TOO_LARGE,
        "{}",
        elsewhere.text
    );
}
