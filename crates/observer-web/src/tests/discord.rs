//! Signing in with Discord over HTTP: the owner's settings, the sign-in from the panel's address
//! through the fake Discord and back, the cookie that binds it to its browser, and who may see
//! the settings.

use axum::body::Body;
use axum::http::{HeaderValue, Method, Request, StatusCode, header};
use observer_app::discord::fake::{BOT_TOKEN, CLIENT_ID, CLIENT_SECRET, FakeUser, GUILD};
use serde_json::{Value, json};

use super::{OWNER_PASSWORD, Server, Session};

const PANEL: &str = "https://observer.test:40125";
const MODERATOR: &str = "300";
const USERS_MANAGE: &str = "80";

impl Server {
    /// The owner sets the fake Discord up and links a role `Moderators` to its moderator role.
    async fn with_discord(&self, owner: &Session) {
        self.discord.set_roles(&[(MODERATOR, "Moderator")]);
        let settings = json!({
            "clientId": CLIENT_ID,
            "guildId": GUILD,
            "panelAddress": PANEL,
            "clientSecret": CLIENT_SECRET,
            "botToken": BOT_TOKEN,
        });
        let saved = self
            .call(Method::PUT, "/api/settings/discord", Some(owner), Some(settings))
            .await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.text);
        let body = json!({ "name": "Moderators", "permissions": "20000000" });
        let role = self
            .call(Method::POST, "/api/roles", Some(owner), Some(body))
            .await
            .json();
        let links = json!({ "links": [MODERATOR], "version": role["version"] });
        let linked = self
            .call(
                Method::PUT,
                &format!("/api/roles/{}/discord", role["id"]),
                Some(owner),
                Some(links),
            )
            .await;
        assert_eq!(linked.status, StatusCode::OK, "{}", linked.text);
        assert_eq!(linked.json()["discordLinks"], json!([MODERATOR]));
    }

    /// A request of the panel at its HTTPS address, through the trusted proxy.
    fn over_https(method: Method, path: &str, cookie: Option<&str>, body: Option<Value>) -> Request<Body> {
        let mut request = Self::request(method, path, None, body);
        let headers = request.headers_mut();
        headers.insert(header::ORIGIN, HeaderValue::from_static(PANEL));
        headers.insert("x-forwarded-proto", HeaderValue::from_static("https"));
        if let Some(cookie) = cookie {
            headers.insert(header::COOKIE, HeaderValue::from_str(cookie).unwrap());
        }
        request
    }
}

/// Each `Set-Cookie`, whole.
fn cookies(reply: &super::Reply) -> Vec<String> {
    reply
        .headers
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|cookie| cookie.to_str().unwrap().to_owned())
        .collect()
}

/// A browser's way through Discord as `user`: its binding cookie as `name=value`, and where the
/// callback sends it when it comes back with `cookie`, or with its own binding when `None`.
async fn through_discord(server: &Server, user: &FakeUser, cookie: Option<&str>) -> (String, String) {
    let started = server
        .send(Server::over_https(
            Method::POST,
            "/api/auth/discord/start",
            None,
            Some(json!({})),
        ))
        .await;
    assert_eq!(started.status, StatusCode::OK, "{}", started.text);
    let binding = cookies(&started).remove(0);
    assert!(
        binding.ends_with("; Path=/api/auth/discord; HttpOnly; SameSite=Lax; Max-Age=600; Secure"),
        "{binding}"
    );
    let binding = binding.split(';').next().unwrap().to_owned();
    let back = server
        .discord
        .consent(started.json()["url"].as_str().unwrap(), user);
    let returned = server
        .send(Server::over_https(
            Method::GET,
            back.strip_prefix(PANEL).unwrap(),
            Some(cookie.unwrap_or(&binding)),
            None,
        ))
        .await;
    assert_eq!(returned.status, StatusCode::SEE_OTHER);
    let location = returned.headers[header::LOCATION].to_str().unwrap().to_owned();
    (binding, location)
}

fn finish(binding: &str, location: &str) -> Request<Body> {
    let grant = location
        .strip_prefix(&format!("{PANEL}/login#discord="))
        .unwrap_or_else(|| panic!("{location}"));
    Server::over_https(
        Method::POST,
        "/api/auth/discord/finish",
        Some(binding),
        Some(json!({ "grant": grant })),
    )
}

#[tokio::test]
async fn a_moderator_signs_in_with_discord_from_the_panels_address() {
    let server = Server::behind_proxy().await;
    let owner = server.owner().await;
    server.with_discord(&owner).await;
    let ada = FakeUser::new("500000000000000001", "ada.lovelace");
    server.discord.set_member(&ada, Some(&[MODERATOR]));

    let offered = server.get("/api/auth/discord").await;
    let plain = server
        .call(Method::POST, "/api/auth/discord/start", None, Some(json!({})))
        .await;
    let (_, stranger) = through_discord(&server, &ada, Some("nobody=1")).await;
    let (_, theirs) = through_discord(&server, &ada, None).await;
    let (binding, location) = through_discord(&server, &ada, None).await;
    let elsewhere = server.send(finish(&binding, &theirs)).await;
    let finished = server.send(finish(&binding, &location)).await;
    let twice = server.send(finish(&binding, &location)).await;

    assert_eq!(offered.json(), json!({ "enabled": true, "panelAddress": PANEL }));
    assert_eq!(plain.code(), "discord_wrong_address");
    assert_eq!(
        stranger,
        format!("{PANEL}/login#discord-error=discord_flow_expired")
    );
    assert_eq!(elsewhere.code(), "discord_flow_expired");
    assert_eq!(twice.code(), "discord_flow_expired");
    assert_eq!(finished.status, StatusCode::OK, "{}", finished.text);
    assert_eq!(finished.json()["me"]["username"], "ada.lovelace");
    assert_eq!(finished.json()["me"]["discord"], true);
    let set = cookies(&finished);
    assert!(set[0].contains("SameSite=Strict"), "{set:?}");
    assert!(set[1].ends_with("Max-Age=0; Secure"), "{set:?}");
    let session = finished.session();
    let me = server
        .call(Method::GET, "/api/auth/me", Some(&session), None)
        .await;
    assert_eq!(me.json()["permissions"], "20014000");
    let password = server
        .call(
            Method::POST,
            "/api/auth/reauth",
            Some(&session),
            Some(json!({ "password": "" })),
        )
        .await;
    assert_eq!(password.code(), "discord_account");
}

#[tokio::test]
async fn the_discord_settings_are_the_owners_and_never_show_a_secret() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let manager = server.member(&owner, "grace", USERS_MANAGE).await;
    let disabled = server.get("/api/auth/discord").await;
    let unset = server
        .call(Method::GET, "/api/settings/discord", Some(&owner), None)
        .await;
    server.with_discord(&owner).await;

    let read = server
        .call(Method::GET, "/api/settings/discord", Some(&owner), None)
        .await;
    let refused = server
        .call(Method::GET, "/api/settings/discord", Some(&manager), None)
        .await;
    let roles = server
        .call(Method::GET, "/api/settings/discord/roles", Some(&owner), None)
        .await;

    assert_eq!(disabled.json(), json!({ "enabled": false, "panelAddress": null }));
    assert_eq!(unset.json(), Value::Null);
    assert_eq!(read.status, StatusCode::OK, "{}", read.text);
    assert_eq!(
        read.json()["redirectUri"],
        format!("{PANEL}/api/auth/discord/callback")
    );
    assert!(!read.text.contains(CLIENT_SECRET) && !read.text.contains(BOT_TOKEN));
    assert_eq!(refused.code(), "owner_only");
    assert_eq!(roles.json()[0]["name"], "Moderator");
    assert_eq!(roles.json()[1]["everyone"], true);

    let removed = server
        .call(Method::DELETE, "/api/settings/discord", Some(&owner), None)
        .await;
    assert_eq!(removed.status, StatusCode::NO_CONTENT);
    assert_eq!(server.get("/api/auth/discord").await.json()["enabled"], false);
}

#[tokio::test]
async fn a_discord_account_needs_two_factor_on_discord_once_the_owner_requires_it() {
    let server = Server::behind_proxy().await;
    let owner = server.owner().await;
    server.with_discord(&owner).await;
    server.enroll(&owner, OWNER_PASSWORD).await;
    let kenji = FakeUser::new("500000000000000003", "kenji");
    server.discord.set_member(&kenji, Some(&[MODERATOR]));
    let (binding, location) = through_discord(&server, &kenji, None).await;
    let kenjis = server.send(finish(&binding, &location)).await.session();
    let required = server
        .call(
            Method::PUT,
            "/api/settings/two-factor",
            Some(&owner),
            Some(json!({ "required": true })),
        )
        .await;
    assert_eq!(required.status, StatusCode::NO_CONTENT, "{}", required.text);

    let held = server
        .call(Method::GET, "/api/account/sessions", Some(&kenjis), None)
        .await;
    assert_eq!(held.code(), "two_factor_setup_required");
    let me = server
        .call(Method::GET, "/api/auth/me", Some(&kenjis), None)
        .await;
    assert_eq!(me.json()["mustSetUpTwoFactor"], true);
    let grace = FakeUser::new("500000000000000002", "grace.hopper");
    server.discord.set_member(&grace, Some(&[MODERATOR]));
    let (_, refused) = through_discord(&server, &grace, None).await;
    assert_eq!(
        refused,
        format!("{PANEL}/login#discord-error=discord_two_factor_required")
    );

    let grace = grace.with_two_factor(true);
    let (binding, location) = through_discord(&server, &grace, None).await;
    let finished = server.send(finish(&binding, &location)).await;
    assert_eq!(finished.status, StatusCode::OK, "{}", finished.text);
    let session = finished.session();
    assert_eq!(finished.json()["me"]["mustSetUpTwoFactor"], false);
    assert_eq!(finished.json()["me"]["twoFactor"], false);
    let sessions = server
        .call(Method::GET, "/api/account/sessions", Some(&session), None)
        .await;
    assert_eq!(sessions.status, StatusCode::OK, "{}", sessions.text);
    let status = server
        .call(Method::GET, "/api/account/two-factor", Some(&session), None)
        .await;
    assert_eq!(status.json()["required"], true);
    let setup = server
        .call(
            Method::POST,
            "/api/account/two-factor/setup",
            Some(&session),
            Some(json!({ "password": "" })),
        )
        .await;
    assert_eq!(setup.code(), "discord_account");
    let users = server.call(Method::GET, "/api/users", Some(&owner), None).await;
    let second_factor = |name: &str| {
        users
            .json()
            .as_array()
            .unwrap()
            .iter()
            .find(|user| user["username"] == name)
            .unwrap()["twoFactor"]
            .clone()
    };
    assert_eq!(second_factor("grace.hopper"), true);
    assert_eq!(second_factor("kenji"), false);
}
