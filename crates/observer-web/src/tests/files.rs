//! File access over HTTP: who reads and writes the groups, and who gives them to whom.

use axum::http::{Method, StatusCode};
use serde_json::json;

use super::Server;

fn textures() -> serde_json::Value {
    json!({
        "name": "Mappers",
        "rules": [{
            "effect": "allow",
            "folder": "resources/[maps]",
            "depth": "tree",
            "names": ["*.ytd"],
            "rights": ["list", "read", "create", "modify"],
        }],
    })
}

#[tokio::test]
async fn groups_are_the_owners_to_write_and_a_manager_gives_them_within_reach() {
    let server = Server::new().await;
    let owner = server.owner().await;
    // FILES_MANAGE (0x2000) and DASHBOARD_VIEW: within reach of linus, not of ken's SERVER_CONTROL.
    let manager = server.member(&owner, "grace", "2001").await;
    server.member(&owner, "linus", "1").await;
    server.member(&owner, "ken", "8").await;
    let linus = server.user_id(&owner, "linus").await;
    let ken = server.user_id(&owner, "ken").await;

    let refused = server
        .call(
            Method::POST,
            "/api/servers/default/files/groups",
            Some(&manager),
            Some(textures()),
        )
        .await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.text);
    let created = server
        .call(
            Method::POST,
            "/api/servers/default/files/groups",
            Some(&owner),
            Some(textures()),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
    let group = created.json();
    assert_eq!(group["reach"], "assets");
    assert_eq!(group["rules"][0]["folder"], "resources/[maps]");

    let listed = server
        .call(
            Method::GET,
            "/api/servers/default/files/groups",
            Some(&manager),
            None,
        )
        .await;
    assert_eq!(listed.status, StatusCode::OK);
    assert_eq!(listed.json().as_array().unwrap().len(), 1);

    let body = json!({ "groups": [group["id"]] });
    let given = server
        .call(
            Method::PUT,
            &format!("/api/files/accesses/users/{linus}"),
            Some(&manager),
            Some(body.clone()),
        )
        .await;
    assert_eq!(given.status, StatusCode::NO_CONTENT, "{}", given.text);
    let stronger = server
        .call(
            Method::PUT,
            &format!("/api/files/accesses/users/{ken}"),
            Some(&manager),
            Some(body),
        )
        .await;
    assert_eq!(stronger.status, StatusCode::FORBIDDEN);
    assert_eq!(stronger.json()["code"], "hierarchy");

    let broken = json!({
        "name": "Broken",
        "rules": [{ "effect": "allow", "folder": "resources/**", "depth": "tree", "rights": ["list"] }],
    });
    let invalid = server
        .call(
            Method::POST,
            "/api/servers/default/files/groups",
            Some(&owner),
            Some(broken),
        )
        .await;
    assert_eq!(invalid.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(invalid.json()["params"], json!({ "index": 0, "field": "folder" }));
}

/// A throwaway public key, made for these tests.
const KEY: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIHVxIho0YkjaiYCfuVODbF9qWydNFowI8MproaBig3sF linus@laptop";

#[tokio::test]
async fn an_account_adds_and_removes_its_own_keys_with_the_password_again() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let linus = server.member(&owner, "linus", "1").await;

    let added = server
        .call(
            Method::POST,
            "/api/account/files/keys",
            Some(&linus),
            Some(json!({ "publicKey": KEY })),
        )
        .await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.text);
    let key = added.json();
    assert_eq!(key["algorithm"], "ssh-ed25519");
    assert_eq!(key["comment"], "linus@laptop");
    let again = server
        .call(
            Method::POST,
            "/api/account/files/keys",
            Some(&linus),
            Some(json!({ "publicKey": KEY })),
        )
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.json()["code"], "key_in_use");
    let rsa = server
        .call(
            Method::POST,
            "/api/account/files/keys",
            Some(&linus),
            Some(json!({ "publicKey": "ssh-rsa AAAAB3NzaC1yc2E= old" })),
        )
        .await;
    assert_eq!(rsa.json()["params"]["reason"], "algorithm");

    let mine = server
        .call(Method::GET, "/api/account/files", Some(&linus), None)
        .await;
    assert_eq!(mine.json()["login"], "linus");
    assert_eq!(mine.json()["keys"].as_array().unwrap().len(), 1);
    assert_eq!(mine.json()["groups"], json!([]));

    let removed = server
        .call(
            Method::DELETE,
            &format!("/api/account/files/keys/{}", key["id"]),
            Some(&linus),
            None,
        )
        .await;
    assert_eq!(removed.status, StatusCode::NO_CONTENT);
    let mine = server
        .call(Method::GET, "/api/account/files", Some(&linus), None)
        .await;
    assert_eq!(mine.json()["keys"], json!([]));
}

/// The owner, `linus` and a key of his, a pipeline holding a group, then SFTP turned off.
async fn sftp_off_with_a_pipeline_and_a_key(
    server: &Server,
) -> (
    super::Session,
    super::Session,
    serde_json::Value,
    serde_json::Value,
) {
    let owner = server.owner().await;
    let linus = server.member(&owner, "linus", "1").await;
    let group = server
        .call(
            Method::POST,
            "/api/servers/default/files/groups",
            Some(&owner),
            Some(textures()),
        )
        .await
        .json();
    let pipeline = server
        .call(
            Method::POST,
            "/api/files/services",
            Some(&owner),
            Some(json!({ "name": "deploy", "groups": [group["id"]] })),
        )
        .await;
    assert_eq!(pipeline.status, StatusCode::CREATED, "{}", pipeline.text);
    let key = server
        .call(
            Method::POST,
            "/api/account/files/keys",
            Some(&linus),
            Some(json!({ "publicKey": KEY })),
        )
        .await
        .json();
    let off = server
        .call(
            Method::PUT,
            "/api/features/sftp",
            Some(&owner),
            Some(json!({ "enabled": false })),
        )
        .await;
    assert_eq!(off.status, StatusCode::OK, "{}", off.text);
    (owner, linus, pipeline.json()["access"].clone(), key)
}

#[tokio::test]
async fn a_leaked_key_is_revoked_while_sftp_is_off_and_nothing_else_about_files_answers() {
    let server = Server::new().await;
    let (owner, linus, pipeline, key) = sftp_off_with_a_pipeline_and_a_key(&server).await;
    let group = &pipeline["groups"][0];
    let service = format!("/api/files/services/{}", pipeline["id"]);
    let change = json!({
        "enabled": true,
        "groups": [group["id"]],
        "networks": [],
        "maxRate": null,
        "dailyBudget": null,
        "version": pipeline["version"],
    });

    let mine = server
        .call(Method::GET, "/api/account/files", Some(&linus), None)
        .await
        .json();
    let removed = server
        .call(
            Method::DELETE,
            &format!("/api/account/files/keys/{}", key["id"]),
            Some(&linus),
            None,
        )
        .await;
    let mine_after = server
        .call(Method::GET, "/api/account/files", Some(&linus), None)
        .await
        .json();
    let added = server
        .call(
            Method::POST,
            "/api/account/files/keys",
            Some(&linus),
            Some(json!({ "publicKey": KEY })),
        )
        .await;
    let listed = server
        .call(Method::GET, "/api/files/accesses", Some(&owner), None)
        .await;
    let changed = server
        .call(Method::PATCH, &service, Some(&owner), Some(change))
        .await;
    let turned = server
        .call(
            Method::POST,
            &format!("{service}/key"),
            Some(&owner),
            Some(json!({})),
        )
        .await;
    let sessions = server
        .call(Method::GET, "/api/files/sessions", Some(&owner), None)
        .await;
    let revoked = server
        .call(Method::DELETE, &format!("{service}/key"), Some(&owner), None)
        .await;
    let deleted = server.call(Method::DELETE, &service, Some(&owner), None).await;

    assert_eq!(mine["running"], false);
    assert_eq!(mine["keys"].as_array().unwrap().len(), 1);
    assert_eq!(removed.status, StatusCode::NO_CONTENT, "{}", removed.text);
    assert_eq!(
        mine_after,
        json!(null),
        "with no key left there is nothing to show"
    );
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.text);
    assert_eq!(listed.json()["services"][0]["name"], "deploy");
    for refused in [added, changed, turned, sessions] {
        assert_eq!(refused.code(), "feature_disabled", "{}", refused.text);
    }
    assert_eq!(revoked.status, StatusCode::NO_CONTENT, "{}", revoked.text);
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.text);
}

#[tokio::test]
async fn the_files_settings_and_sessions_answer_their_gates() {
    let server = Server::new().await;
    let owner = server.owner().await;
    // FILES_MANAGE (0x2000) and DASHBOARD_VIEW.
    let manager = server.member(&owner, "grace", "2001").await;
    let nobody = server.member(&owner, "ken", "1").await;

    let read = server
        .call(Method::GET, "/api/files/settings", Some(&manager), None)
        .await;
    let refused = server
        .call(Method::GET, "/api/files/settings", Some(&nobody), None)
        .await;
    let settings = read.json();
    let change = json!({
        "maxRate": null,
        "diskFloor": 1024,
        "maxPending": 16,
        "maxPendingPerNetwork": 4,
        "version": settings["version"],
    });
    let by_manager = server
        .call(
            Method::PUT,
            "/api/files/settings",
            Some(&manager),
            Some(change.clone()),
        )
        .await;
    let by_owner = server
        .call(Method::PUT, "/api/files/settings", Some(&owner), Some(change))
        .await;
    let sessions = server
        .call(Method::GET, "/api/files/sessions", Some(&manager), None)
        .await;
    let unknown = server
        .call(Method::DELETE, "/api/files/sessions/7", Some(&manager), None)
        .await;

    assert_eq!(read.status, StatusCode::OK, "{}", read.text);
    assert_eq!(settings["maxRate"], 50_000_000);
    assert_eq!(settings["diskFloor"], 2_147_483_648_u64);
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(by_manager.status, StatusCode::FORBIDDEN, "{}", by_manager.text);
    assert_eq!(by_owner.status, StatusCode::OK, "{}", by_owner.text);
    assert_eq!(by_owner.json()["maxPending"], 16);
    assert_eq!(by_owner.json()["maxRate"], json!(null));
    assert_eq!(sessions.json(), json!([]));
    assert_eq!(unknown.status, StatusCode::NOT_FOUND, "{}", unknown.text);
}
