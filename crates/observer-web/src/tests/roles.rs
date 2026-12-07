//! Roles over HTTP: read and changed by whoever manages accounts, given to an account by hand
//! with its own permissions, and counted in what it holds.

use axum::http::{Method, StatusCode};
use serde_json::json;

use super::{Server, Session};

const DASHBOARD_VIEW: &str = "1";
const USERS_MANAGE: &str = "80";
const PLAYERS_KICK: &str = "20000000";

#[tokio::test]
async fn roles_are_managed_with_the_accounts_and_add_to_what_an_account_holds() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let dashboard = server.member(&owner, "grace", DASHBOARD_VIEW).await;
    let manager = server.member(&owner, "hopper", USERS_MANAGE).await;

    let unseen = server
        .call(Method::GET, "/api/roles", Some(&dashboard), None)
        .await;
    let body = json!({ "name": "Moderators", "permissions": PLAYERS_KICK });
    let refused = server
        .call(Method::POST, "/api/roles", Some(&manager), Some(body.clone()))
        .await;
    let created = server
        .call(Method::POST, "/api/roles", Some(&owner), Some(body))
        .await;
    let listed = server.call(Method::GET, "/api/roles", Some(&manager), None).await;

    assert_eq!(unseen.status, StatusCode::FORBIDDEN);
    assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.text);
    assert_eq!(refused.code(), "escalation");
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
    let role = created.json();
    assert_eq!(listed.json()[0]["name"], "Moderators");
    assert_eq!(listed.json()[0]["holders"], 0);

    let users = server
        .call(Method::GET, "/api/users", Some(&owner), None)
        .await
        .json();
    let grace = users
        .as_array()
        .unwrap()
        .iter()
        .find(|user| user["username"] == "grace")
        .unwrap()
        .clone();
    let given = server
        .call(
            Method::PATCH,
            &format!("/api/users/{}", grace["id"]),
            Some(&owner),
            Some(
                json!({ "permissions": DASHBOARD_VIEW, "roles": [role["id"]], "version": grace["version"] }),
            ),
        )
        .await;
    assert_eq!(given.status, StatusCode::OK, "{}", given.text);
    assert_eq!(given.json()["ownPermissions"], DASHBOARD_VIEW);
    assert_eq!(given.json()["roles"], json!([role["id"]]));
    assert_eq!(given.json()["permissions"], "20014001");

    let renamed = server
        .call(
            Method::PATCH,
            &format!("/api/roles/{}", role["id"]),
            Some(&owner),
            Some(json!({ "name": "Mods", "permissions": PLAYERS_KICK, "version": role["version"] })),
        )
        .await;
    let stale = server
        .call(
            Method::PATCH,
            &format!("/api/roles/{}", role["id"]),
            Some(&owner),
            Some(json!({ "name": "Staff", "permissions": PLAYERS_KICK, "version": role["version"] })),
        )
        .await;
    let invalid = server
        .call(
            Method::POST,
            "/api/roles",
            Some(&owner),
            Some(json!({ "name": " padded", "permissions": "0" })),
        )
        .await;
    let deleted = server
        .call(
            Method::DELETE,
            &format!("/api/roles/{}", role["id"]),
            Some(&owner),
            None,
        )
        .await;

    assert_eq!(renamed.status, StatusCode::OK, "{}", renamed.text);
    assert_eq!(renamed.json()["holders"], 1);
    assert_eq!(stale.code(), "conflict");
    assert_eq!(invalid.code(), "invalid_role_name");
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
}

const CONSOLE_VIEW: &str = "2";
const AUDIT_VIEW: &str = "100";

#[tokio::test]
async fn a_role_limited_to_a_server_opens_that_server_s_routes_alone() {
    let server = Server::new().await;
    let owner = server.owner().await;
    server.member(&owner, "grace", DASHBOARD_VIEW).await;
    let now = server.clock.now();
    server
        .db
        .write(move |tx| observer_store::servers::insert(tx, "test", "Test", now))
        .await
        .unwrap()
        .unwrap();
    let role = |name: &str, permissions: &str, servers: &[&str]| json!({ "name": name, "permissions": permissions, "servers": servers });
    let create = |body| server.call(Method::POST, "/api/roles", Some(&owner), Some(body));
    let on_test = create(role("Test console", CONSOLE_VIEW, &["test"])).await;
    let on_default = create(role("Default console", CONSOLE_VIEW, &["default"])).await;
    let auditors = create(role("Test audit", AUDIT_VIEW, &["test"])).await;
    let nowhere = create(role("Nowhere", CONSOLE_VIEW, &["staging"])).await;
    assert_eq!(on_test.status, StatusCode::CREATED, "{}", on_test.text);
    assert_eq!(on_test.json()["servers"], json!(["test"]));
    assert_eq!(auditors.code(), "limited_observer_permissions");
    assert_eq!(auditors.json()["params"]["permissions"], AUDIT_VIEW);
    assert_eq!(nowhere.code(), "server_not_found");

    let findings = "/api/servers/default/console/findings";

    let grace = give(&server, &owner, DASHBOARD_VIEW, json!([on_test.json()["id"]])).await;
    let refused = server.call(Method::GET, findings, Some(&grace), None).await;
    let listed = server.call(Method::GET, "/api/servers", Some(&grace), None).await;
    let grace = give(&server, &owner, DASHBOARD_VIEW, json!([on_default.json()["id"]])).await;
    let allowed = server.call(Method::GET, findings, Some(&grace), None).await;
    let me = server.call(Method::GET, "/api/auth/me", Some(&grace), None).await;

    assert_eq!(refused.code(), "forbidden");
    assert_eq!(listed.json()["servers"][0]["permissions"], DASHBOARD_VIEW);
    assert_eq!(allowed.status, StatusCode::OK, "{}", allowed.text);
    assert_eq!(me.json()["permissions"], DASHBOARD_VIEW, "Observer's own routes");
}

/// Gives grace her own permissions and these roles by hand, and signs her in again since that ends
/// her sessions.
pub(super) async fn give(server: &Server, owner: &Session, own: &str, roles: serde_json::Value) -> Session {
    let id = server.user_id(owner, "grace").await;
    let users = server.call(Method::GET, "/api/users", Some(owner), None).await;
    let version = users
        .json()
        .as_array()
        .unwrap()
        .iter()
        .find(|user| user["id"] == id)
        .unwrap()["version"]
        .clone();
    let given = server
        .call(
            Method::PATCH,
            &format!("/api/users/{id}"),
            Some(owner),
            Some(json!({ "permissions": own, "roles": roles, "version": version })),
        )
        .await;
    assert_eq!(given.status, StatusCode::OK, "{}", given.text);
    server.login("grace", "grace chose this one").await.session()
}

#[tokio::test]
async fn an_account_limited_to_a_server_opens_that_server_s_routes_alone() {
    let server = Server::new().await;
    let owner = server.owner().await;
    server.member(&owner, "grace", DASHBOARD_VIEW).await;
    let now = server.clock.now();
    server
        .db
        .write(move |tx| observer_store::servers::insert(tx, "test", "Test", now))
        .await
        .unwrap()
        .unwrap();
    let id = server.user_id(&owner, "grace").await;
    let path = format!("/api/users/{id}");
    let limit = |permissions: &str, servers: serde_json::Value, version: serde_json::Value| {
        server.call(
            Method::PATCH,
            &path,
            Some(&owner),
            Some(json!({ "permissions": permissions, "servers": servers, "roles": [], "version": version })),
        )
    };
    let version = |user: &serde_json::Value| user["version"].clone();
    let users = server.call(Method::GET, "/api/users", Some(&owner), None).await;
    let grace = users
        .json()
        .as_array()
        .unwrap()
        .iter()
        .find(|user| user["id"] == id)
        .unwrap()
        .clone();

    let auditor = limit(AUDIT_VIEW, json!(["test"]), version(&grace)).await;
    let nowhere = limit(CONSOLE_VIEW, json!([]), version(&grace)).await;
    let on_test = limit(CONSOLE_VIEW, json!(["test"]), version(&grace)).await;
    assert_eq!(auditor.code(), "limited_observer_permissions");
    assert_eq!(auditor.json()["params"]["permissions"], AUDIT_VIEW);
    assert_eq!(nowhere.code(), "invalid_request");
    assert_eq!(on_test.status, StatusCode::OK, "{}", on_test.text);
    assert_eq!(on_test.json()["servers"], json!(["test"]));

    let findings = "/api/servers/default/console/findings";
    let grace = server.login("grace", "grace chose this one").await.session();
    let refused = server.call(Method::GET, findings, Some(&grace), None).await;
    let listed = server.call(Method::GET, "/api/servers", Some(&grace), None).await;
    let on_default = limit(CONSOLE_VIEW, json!(["default"]), version(&on_test.json())).await;
    assert_eq!(on_default.status, StatusCode::OK, "{}", on_default.text);
    let grace = server.login("grace", "grace chose this one").await.session();
    let allowed = server.call(Method::GET, findings, Some(&grace), None).await;
    let me = server.call(Method::GET, "/api/auth/me", Some(&grace), None).await;

    assert_eq!(refused.code(), "forbidden");
    assert_eq!(listed.json()["servers"], json!([]), "{}", listed.text);
    assert_eq!(allowed.status, StatusCode::OK, "{}", allowed.text);
    assert_eq!(me.json()["permissions"], "0", "Observer's own routes");
}
