//! How long the password entered again keeps sensitive actions open, as the owner chooses it, and
//! what asks for it within ten minutes whatever they chose.

use axum::http::{Method, StatusCode};
use jiff::SignedDuration;
use serde_json::json;

use super::{Reply, Server, Session};
use crate::api::routes;
use crate::gate::Gate;

const SETTINGS: &str = "/api/settings/reauthentication";
const BAN_SETTINGS: &str = "/api/servers/default/bans/settings";
const SETTINGS_MANAGE: &str = "400";
const USERS_MANAGE: &str = "80";

impl Server {
    async fn choose(&self, owner: &Session, window: &str) -> Reply {
        self.call(
            Method::PUT,
            SETTINGS,
            Some(owner),
            Some(json!({ "window": window })),
        )
        .await
    }

    /// A change behind `Reauthenticated(SETTINGS_MANAGE)`, which follows the owner's choice.
    async fn change_ban_settings(&self, session: &Session) -> Reply {
        let settings =
            json!({ "message": "Banned: {reason}", "language": "fr", "tokenMatches": 2, "templates": [] });
        self.call(Method::PUT, BAN_SETTINGS, Some(session), Some(settings))
            .await
    }
}

#[tokio::test]
async fn the_password_entered_again_lasts_as_long_as_the_owner_chooses() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let read = server.call(Method::GET, SETTINGS, Some(&owner), None).await;
    assert_eq!(read.json(), json!({ "window": "tenMinutes" }));

    for (window, open, shut) in [
        (
            "tenMinutes",
            SignedDuration::from_mins(9),
            SignedDuration::from_mins(11),
        ),
        (
            "oneHour",
            SignedDuration::from_mins(59),
            SignedDuration::from_mins(61),
        ),
        (
            "eightHours",
            SignedDuration::from_mins(479),
            SignedDuration::from_mins(481),
        ),
    ] {
        server.reauthenticate(&owner).await;
        let chosen = server.choose(&owner, window).await;
        assert_eq!(chosen.status, StatusCode::NO_CONTENT, "{}", chosen.text);

        server.clock.advance(open);
        let within = server.change_ban_settings(&owner).await;
        server.clock.advance(shut - open);
        let past = server.change_ban_settings(&owner).await;

        assert_eq!(within.status, StatusCode::OK, "{window}: {}", within.text);
        assert_eq!(past.status, StatusCode::FORBIDDEN, "{window}");
        assert_eq!(past.code(), "reauth_required", "{window}");
    }
}

#[tokio::test]
async fn once_the_owner_chooses_sign_in_only_no_session_is_asked_again() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let manager = server.member(&owner, "sarah", SETTINGS_MANAGE).await;
    assert_eq!(
        server.choose(&owner, "signIn").await.status,
        StatusCode::NO_CONTENT
    );

    for _ in 0..3 {
        server.clock.advance(SignedDuration::from_hours(11));
        let by_owner = server.change_ban_settings(&owner).await;
        let by_manager = server.change_ban_settings(&manager).await;
        assert_eq!(by_owner.status, StatusCode::OK, "{}", by_owner.text);
        assert_eq!(by_manager.status, StatusCode::OK, "{}", by_manager.text);
    }
    let read = server.call(Method::GET, SETTINGS, Some(&owner), None).await;
    assert_eq!(read.json(), json!({ "window": "signIn" }));
}

#[tokio::test]
async fn what_gives_or_takes_a_way_in_asks_for_the_password_within_ten_minutes_whatever_the_owner_chose() {
    let server = Server::new().await;
    let owner = server.owner().await;
    assert_eq!(
        server.choose(&owner, "signIn").await.status,
        StatusCode::NO_CONTENT
    );
    server.clock.advance(SignedDuration::from_mins(11));

    let strict: Vec<_> = routes()
        .into_iter()
        .filter(|route| {
            matches!(
                route.gate,
                Gate::StrictlyReauthenticated(_) | Gate::StrictlyReauthenticatedOwner
            )
        })
        .map(|route| (route.method, route.path))
        .collect();
    for expected in [
        (Method::POST, "/users"),
        (Method::PATCH, "/users/{id}"),
        (Method::DELETE, "/users/{id}"),
        (Method::POST, "/users/{id}/reset-password"),
        (Method::POST, "/users/{id}/revoke-sessions"),
        (Method::POST, "/roles"),
        (Method::PATCH, "/roles/{id}"),
        (Method::DELETE, "/roles/{id}"),
        (Method::PUT, "/settings/discord"),
        (Method::PUT, "/roles/{id}/discord"),
        (Method::PUT, "/settings/two-factor"),
        (Method::PUT, "/settings/reauthentication"),
        (Method::POST, "/account/files/keys"),
        (Method::PUT, "/files/accesses/users/{id}"),
        (Method::POST, "/files/services"),
        (Method::POST, "/files/services/{id}/key"),
        (Method::POST, "/nodes"),
        (Method::POST, "/nodes/{node}/pairing"),
        (Method::POST, "/settings/node/pair"),
        (Method::PUT, "/settings/node"),
    ] {
        assert!(strict.contains(&expected), "{} {}", expected.0, expected.1);
    }
    for (method, path) in strict {
        let path = format!("/api{}", path.replace("{id}", "1").replace("{node}", "eu-west"));
        let reply = server
            .call(method.clone(), &path, Some(&owner), Some(json!({})))
            .await;
        assert_eq!(
            reply.status,
            StatusCode::FORBIDDEN,
            "{method} {path}: {}",
            reply.text
        );
        assert_eq!(reply.code(), "reauth_required", "{method} {path}");
    }

    // A password change always takes the current one, whatever the owner chose.
    let change = json!({ "current": "not the password", "next": "a brand new passphrase" });
    let changed = server
        .call(Method::POST, "/api/account/password", Some(&owner), Some(change))
        .await;
    assert_eq!(changed.code(), "wrong_password");

    let comfortable = server.change_ban_settings(&owner).await;
    assert_eq!(comfortable.status, StatusCode::OK, "{}", comfortable.text);

    server.clock.advance(SignedDuration::from_secs(2));
    server.reauthenticate(&owner).await;
    let body = json!({ "username": "grace", "permissions": "1" });
    let created = server
        .call(Method::POST, "/api/users", Some(&owner), Some(body))
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
}

#[tokio::test]
async fn only_the_owner_chooses_with_the_password_again_and_each_change_is_audited() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let manager = server.member(&owner, "grace", USERS_MANAGE).await;

    let read = server.call(Method::GET, SETTINGS, Some(&manager), None).await;
    let chosen = server.choose(&manager, "signIn").await;
    assert_eq!(read.code(), "owner_only");
    assert_eq!(chosen.code(), "owner_only");

    assert_eq!(
        server.choose(&owner, "signIn").await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        server.choose(&owner, "signIn").await.status,
        StatusCode::NO_CONTENT
    );
    let unknown = server.choose(&owner, "forever").await;
    assert!(unknown.status.is_client_error(), "{}", unknown.text);

    server.clock.advance(SignedDuration::from_mins(11));
    let stale = server.choose(&owner, "tenMinutes").await;
    assert_eq!(stale.code(), "reauth_required");
    server.reauthenticate(&owner).await;
    assert_eq!(
        server.choose(&owner, "tenMinutes").await.status,
        StatusCode::NO_CONTENT
    );

    let changes = server.actions(&owner, "reauth_window_changed").await;
    assert_eq!(changes.len(), 2, "{changes:?}");
    assert_eq!(
        changes[0]["details"],
        json!({ "window": { "before": "signIn", "after": "tenMinutes" } })
    );
    assert_eq!(
        changes[1]["details"],
        json!({ "window": { "before": "tenMinutes", "after": "signIn" } })
    );
    assert_eq!(changes[1]["actorName"], "ada");
}
