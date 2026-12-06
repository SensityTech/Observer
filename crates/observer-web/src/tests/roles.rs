//! Roles over HTTP: read and changed by whoever manages accounts, given to an account by hand
//! with its own permissions, and counted in what it holds.

use axum::http::{Method, StatusCode};
use serde_json::json;

use super::Server;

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
