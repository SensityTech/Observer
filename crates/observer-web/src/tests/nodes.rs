//! What a hub's user reaches on this Observer as a node: each route's own gate, with what the hub
//! vouches the user holds, within what this node lets its hub do.

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Method, Request, StatusCode, header};
use observer_app::Client;
use observer_domain::audit::{ActorKind, AuditAction, AuditFilter};
use observer_domain::permissions::Permissions as P;
use observer_link::wire::Who;
use serde_json::{Value, json};

use super::live::{receive, send};
use super::roles::give;
use super::{Reply, Server};
use crate::node_link::Relayed;

const LAUNCH: &str = "/api/servers/default/launch";
const FINDINGS: &str = "/api/servers/default/console/findings";
const LOGS: &str = "/api/servers/default/logs";

fn who(name: &str, owner: bool, permissions: P, reauthenticated: bool) -> Who {
    Who {
        id: 7,
        name: name.to_owned(),
        owner,
        permissions,
        reauthenticated,
    }
}

impl Server {
    /// A request as the node's link to its hub hands it to the router: no cookie, no session key,
    /// no origin.
    async fn relayed(
        &self,
        method: Method,
        path: &str,
        who: Who,
        host_code: bool,
        body: Option<Value>,
    ) -> Reply {
        let hub = SocketAddr::from(([192, 0, 2, 9], 40131));
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
            .unwrap();
        request.extensions_mut().insert(ConnectInfo(hub));
        request.extensions_mut().insert(Relayed {
            who,
            host_code,
            client: Client::new(hub.ip(), Some("observer-hub")),
        });
        self.send(request).await
    }

    async fn denials(&self) -> Vec<observer_domain::audit::AuditEntry> {
        let filter = AuditFilter {
            action: Some(AuditAction::PermissionDenied),
            ..AuditFilter::default()
        };
        self.audit.page(filter).await.unwrap().entries
    }
}

#[tokio::test]
async fn the_hub_s_owner_reaches_the_owner_s_routes_unless_the_node_keeps_host_code_back() {
    let server = Server::new().await;
    server.owner().await;
    let owner = who("ada", true, P::all(), false);

    let open = server
        .relayed(Method::GET, LAUNCH, owner.clone(), true, None)
        .await;
    let capped = server.relayed(Method::GET, LAUNCH, owner, false, None).await;

    assert_eq!(open.status, StatusCode::OK, "{}", open.text);
    assert_eq!(capped.status, StatusCode::FORBIDDEN);
    assert_eq!(capped.json()["code"], "node_capped");
    let denial = server.denials().await.into_iter().next().unwrap();
    assert_eq!(denial.actor_kind, ActorKind::Hub);
    assert_eq!(denial.actor_name.as_deref(), Some("hub:ada"));
    assert_eq!(denial.details["hubCapped"], json!(true));
    assert_eq!(denial.server.as_deref(), Some("default"));
}

#[tokio::test]
async fn a_change_only_the_owner_makes_takes_the_password_entered_lately_at_the_hub() {
    let server = Server::new().await;
    server.owner().await;
    let body = json!({});

    let stale = server
        .relayed(
            Method::PUT,
            LAUNCH,
            who("ada", true, P::all(), false),
            true,
            Some(body),
        )
        .await;

    assert_eq!(stale.status, StatusCode::FORBIDDEN);
    assert_eq!(stale.json()["code"], "reauth_required");
}

#[tokio::test]
async fn a_hub_user_holds_what_the_hub_vouches_for_and_a_refusal_names_them() {
    let server = Server::new().await;
    server.owner().await;

    let reader = server
        .relayed(
            Method::GET,
            FINDINGS,
            who("grace", false, P::CONSOLE_VIEW, false),
            true,
            None,
        )
        .await;
    let nobody = server
        .relayed(
            Method::GET,
            FINDINGS,
            who("alan", false, P::NONE, false),
            true,
            None,
        )
        .await;
    let control = server
        .relayed(
            Method::POST,
            "/api/servers/default/start",
            who("alan", false, P::CONSOLE_VIEW, false),
            true,
            Some(json!({})),
        )
        .await;

    assert_eq!(reader.status, StatusCode::OK, "{}", reader.text);
    assert_eq!(nobody.status, StatusCode::FORBIDDEN);
    assert_eq!(control.status, StatusCode::FORBIDDEN);
    let denial = server.denials().await.into_iter().next().unwrap();
    assert_eq!(denial.actor_kind, ActorKind::Hub);
    assert_eq!(denial.actor_name.as_deref(), Some("hub:alan"));
    assert_eq!(denial.ip.as_deref(), Some("192.0.2.9"));
}

#[tokio::test]
async fn a_hub_user_opens_no_log_channel_by_the_roles_of_the_node_s_account_with_their_number() {
    let server = Server::new().await;
    let owner = server.owner().await;
    server.audit.publish_new().await.unwrap();
    let reads = P::LOGS_PRIVATE | P::LOGS_EXPORT;
    server.member(&owner, "grace", &reads.to_hex()).await;
    let auditors = json!({ "name": "Auditors", "permissions": "0" });
    let created = server
        .call(Method::POST, "/api/roles", Some(&owner), Some(auditors))
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
    let role = created.json()["id"].clone();
    let grace = give(&server, &owner, &reads.to_hex(), json!([role])).await;
    let settings = json!({
        "retentionDays": 30,
        "privateChannels": [],
        "channels": [{ "name": "observer.staff", "retentionDays": null, "roles": [role] }],
    });
    let changed = server
        .call(
            Method::PUT,
            &format!("{LOGS}/settings"),
            Some(&owner),
            Some(settings),
        )
        .await;
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.text);
    let mut socket = server.socket(&owner).await;
    send(
        &mut socket,
        json!({ "type": "sub", "topic": "server.logs.private" }),
    )
    .await;
    receive(&mut socket).await;
    server.audit.publish_new().await.unwrap();
    let written = receive(&mut socket).await;
    assert_eq!(
        written["data"]["lines"][0]["channel"], "observer.staff",
        "{written}"
    );

    let id = server.user_id(&owner, "grace").await;
    let hopper = |owner: bool| Who {
        id,
        ..who("hopper", owner, reads, false)
    };
    let mut opened = Vec::new();
    for path in [
        LOGS.to_owned(),
        format!("{LOGS}/channels"),
        format!("{LOGS}/export?format=csv"),
    ] {
        let account = server.call(Method::GET, &path, Some(&grace), None).await;
        let hubs_owner = server.relayed(Method::GET, &path, hopper(true), true, None).await;
        let hub_user = server
            .relayed(Method::GET, &path, hopper(false), true, None)
            .await;

        assert!(
            account.text.contains("observer.staff"),
            "{path}: {}",
            account.text
        );
        assert!(
            hubs_owner.text.contains("observer.staff"),
            "{path}: {}",
            hubs_owner.text
        );
        assert_eq!(hub_user.status, StatusCode::OK, "{path}: {}", hub_user.text);
        if hub_user.text.contains("observer.staff") {
            opened.push(path);
        }
    }
    assert!(opened.is_empty(), "opened by a role of the node: {opened:?}");

    let channels = format!("{LOGS}/channels");
    let listed = server
        .relayed(Method::GET, &channels, hopper(false), true, None)
        .await;
    assert!(
        listed.text.contains("observer.console"),
        "a private channel given to no role: {}",
        listed.text
    );
}

#[tokio::test]
async fn a_hub_user_keeps_no_search_on_the_node_and_sees_those_its_accounts_share() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let grace = server.member(&owner, "grace", &P::LOGS_VIEW.to_hex()).await;
    let searches = format!("{LOGS}/searches");
    let named = |name: &str, shared: bool| {
        Some(json!({ "name": name, "view": { "search": "aimbot" }, "shared": shared }))
    };
    let mut kept = Vec::new();
    for (name, shared) in [("Aimbots", false), ("Team view", true)] {
        let saved = server
            .call(Method::POST, &searches, Some(&grace), named(name, shared))
            .await;
        assert_eq!(saved.status, StatusCode::CREATED, "{}", saved.text);
        kept.push(format!("{searches}/{}", saved.json()["id"]));
    }
    let (own, shared) = (&kept[0], &kept[1]);
    let id = server.user_id(&owner, "grace").await;
    let hopper = |owner: bool| Who {
        id,
        ..who("hopper", owner, P::LOGS_VIEW, false)
    };
    let kenji = who("kenji", false, P::LOGS_VIEW, false);

    let seen = server
        .relayed(Method::GET, &searches, hopper(false), true, None)
        .await;
    let mut refused = Vec::new();
    for (method, path, who, body) in [
        (Method::POST, &searches, kenji, named("Mine", false)),
        (Method::POST, &searches, hopper(false), named("Mine", false)),
        (Method::PUT, own, hopper(false), named("Mine now", false)),
        (Method::DELETE, own, hopper(false), None),
        (Method::DELETE, own, hopper(true), None),
        (Method::DELETE, shared, hopper(false), None),
    ] {
        refused.push(server.relayed(method, path, who, true, body).await.status);
    }
    let left = server.call(Method::GET, &searches, Some(&grace), None).await;
    let by_the_hubs_owner = server
        .relayed(Method::DELETE, shared, hopper(true), true, None)
        .await;

    let listed = |reply: &Reply| -> Vec<(String, bool)> {
        reply.json()["searches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|search| {
                (
                    search["name"].as_str().unwrap().to_owned(),
                    search["mine"] == true,
                )
            })
            .collect()
    };
    assert_eq!(
        (listed(&seen), refused, listed(&left)),
        (
            vec![("Team view".to_owned(), false)],
            vec![StatusCode::NOT_FOUND; 6],
            vec![("Aimbots".to_owned(), true), ("Team view".to_owned(), true)]
        )
    );
    assert_eq!(by_the_hubs_owner.status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn nothing_but_the_routes_of_one_server_answers_a_hub() {
    let server = Server::new().await;
    server.owner().await;
    let owner = who("ada", true, P::all(), true);

    for path in [
        "/api/users",
        "/api/audit",
        "/api/features",
        "/api/settings/node",
        "/api/servers",
    ] {
        let reply = server.relayed(Method::GET, path, owner.clone(), true, None).await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{path}: {}", reply.text);
    }
}

#[tokio::test]
async fn a_relayed_change_needs_json_as_the_panel_s_does() {
    let server = Server::new().await;
    server.owner().await;
    let hub = SocketAddr::from(([192, 0, 2, 9], 40131));
    let mut request = Request::builder()
        .method(Method::POST)
        .uri("/api/servers/default/start")
        .header(header::CONTENT_TYPE, "text/plain")
        .body(Body::from("{}"))
        .unwrap();
    request.extensions_mut().insert(ConnectInfo(hub));
    request.extensions_mut().insert(Relayed {
        who: who("ada", true, P::all(), true),
        host_code: true,
        client: Client::new(hub.ip(), None),
    });

    let reply = server.send(request).await;

    assert_eq!(reply.json()["code"], "json_required");
}

#[tokio::test]
async fn a_hub_cannot_write_lines_of_its_own_into_the_node_s_audit_log() {
    let server = Server::new().await;
    server.owner().await;

    server
        .relayed(
            Method::POST,
            "/api/servers/default/start",
            who("eve\n2026-12-07 owner logged in", false, P::NONE, false),
            true,
            Some(json!({})),
        )
        .await;

    let denial = server.denials().await.into_iter().next().unwrap();
    let name = denial.actor_name.unwrap();
    assert!(!name.contains('\n'), "{name}");
    assert!(name.starts_with("hub:eve"), "{name}");
}

#[tokio::test]
async fn the_node_s_owner_choosing_sign_in_only_never_spares_a_hub_user_the_password() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let chosen = server
        .call(
            Method::PUT,
            "/api/settings/reauthentication",
            Some(&owner),
            Some(json!({ "window": "signIn" })),
        )
        .await;
    assert_eq!(chosen.status, StatusCode::NO_CONTENT, "{}", chosen.text);

    let stale = server
        .relayed(
            Method::PUT,
            LAUNCH,
            who("ada", true, P::all(), false),
            true,
            Some(json!({})),
        )
        .await;

    assert_eq!(stale.status, StatusCode::FORBIDDEN);
    assert_eq!(stale.json()["code"], "reauth_required");
}
