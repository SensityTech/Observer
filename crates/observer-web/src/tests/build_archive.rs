//! The build archive over HTTP: whoever sees the builds sees what it keeps, without its folder;
//! keeping and removing take the builds' permission, removing with the password again; its
//! settings and imports are the owner's, with the password again.

use axum::http::{Method, StatusCode};
use jiff::SignedDuration;
use serde_json::json;

use super::{OWNER_PASSWORD, Server};

#[tokio::test]
async fn whoever_sees_the_builds_sees_the_archive_and_only_the_owner_its_folder() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let viewer = server.member(&owner, "grace", "20").await;
    let console = server.member(&owner, "lin", "2").await;

    let read = server
        .call(Method::GET, "/api/build-archive", Some(&owner), None)
        .await;
    let seen = server
        .call(Method::GET, "/api/build-archive", Some(&viewer), None)
        .await;
    let refused = server
        .call(Method::GET, "/api/build-archive", Some(&console), None)
        .await;

    assert_eq!(read.status, StatusCode::OK, "{}", read.text);
    assert_eq!(read.json()["settings"]["mode"], "current");
    assert!(
        read.json()["folder"]
            .as_str()
            .is_some_and(|folder| folder.ends_with("build-archive"))
    );
    assert_eq!(seen.status, StatusCode::OK);
    assert_eq!(seen.json()["folder"], json!(null));
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(refused.json()["params"]["permission"], "artifactsView");
}

#[tokio::test]
async fn the_settings_and_imports_are_the_owner_s_with_the_password_again() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let builder = server.member(&owner, "kenji", "40").await;
    let change = json!({
        "settings": { "mode": "every", "folder": null, "budgetGib": 50, "rateMib": 10 },
        "version": null,
    });
    let import = json!({ "program": "fxServer", "build": 4752, "path": "C:/old/server.zip" });

    let by_builder = server
        .call(
            Method::PUT,
            "/api/build-archive/settings",
            Some(&builder),
            Some(change.clone()),
        )
        .await;
    let import_by_builder = server
        .call(
            Method::POST,
            "/api/build-archive/import",
            Some(&builder),
            Some(import),
        )
        .await;
    server.clock.advance(SignedDuration::from_mins(11));
    let stale = server
        .call(
            Method::PUT,
            "/api/build-archive/settings",
            Some(&owner),
            Some(change.clone()),
        )
        .await;
    server
        .call(
            Method::POST,
            "/api/auth/reauth",
            Some(&owner),
            Some(json!({ "password": OWNER_PASSWORD })),
        )
        .await;
    let saved = server
        .call(
            Method::PUT,
            "/api/build-archive/settings",
            Some(&owner),
            Some(change),
        )
        .await;

    assert_eq!(by_builder.status, StatusCode::FORBIDDEN);
    assert_eq!(by_builder.code(), "owner_only");
    assert_eq!(import_by_builder.code(), "owner_only");
    assert_eq!(stale.code(), "reauth_required");
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text);
    assert_eq!(saved.json()["settings"]["mode"], "every");
    assert_eq!(saved.json()["version"], 1);
}

#[tokio::test]
async fn a_build_the_archive_does_not_keep_is_not_found_and_an_unknown_program_neither() {
    let server = Server::new().await;
    let owner = server.owner().await;

    let pin = server
        .call(
            Method::PUT,
            "/api/build-archive/fxServer/38787",
            Some(&owner),
            Some(json!({ "pinned": true })),
        )
        .await;
    let program = server
        .call(
            Method::PUT,
            "/api/build-archive/redm/38787",
            Some(&owner),
            Some(json!({ "pinned": true })),
        )
        .await;

    assert_eq!(pin.status, StatusCode::NOT_FOUND, "{}", pin.text);
    assert_eq!(pin.code(), "archived_build_not_found");
    assert_eq!(program.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn keeping_and_removing_take_the_builds_permission_and_removing_the_password_again() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let viewer = server.member(&owner, "grace", "20").await;

    let look = server
        .call(Method::POST, "/api/build-archive/look", Some(&viewer), None)
        .await;
    server.clock.advance(SignedDuration::from_mins(11));
    let remove = server
        .call(
            Method::POST,
            "/api/build-archive/fxServer/38787/remove",
            Some(&owner),
            Some(json!({ "lastCopy": false })),
        )
        .await;

    assert_eq!(look.status, StatusCode::FORBIDDEN);
    assert_eq!(look.json()["params"]["permission"], "artifactsManage");
    assert_eq!(remove.code(), "reauth_required");
}
