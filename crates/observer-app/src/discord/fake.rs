//! A fake Discord on this host, for tests: the token endpoints, `users/@me`, through the bot, a
//! server's roles and members, and a consent page that lets one user in at once. It checks what Discord's documentation says it checks: the client's
//! id and secret, the code, the redirect and the PKCE verifier, the bearer token and the bot token.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use axum::Router;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use reqwest::Url;
use serde_json::json;
use sha2::{Digest, Sha256};

pub const CLIENT_ID: &str = "1100000000000000001";
pub const CLIENT_SECRET: &str = "fake-client-secret";
pub const BOT_TOKEN: &str = "fake.bot.token";
pub const GUILD: &str = "1200000000000000002";

/// A user of the fake Discord.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FakeUser {
    pub id: String,
    pub username: String,
    /// `mfa_enabled`, which `users/@me` leaves out while it is `None`.
    pub mfa_enabled: Option<bool>,
}

impl FakeUser {
    pub fn new(id: &str, username: &str) -> Self {
        Self {
            id: id.to_owned(),
            username: username.to_owned(),
            mfa_enabled: None,
        }
    }

    /// The same user, who turned two-factor authentication on, or off, for their Discord account.
    #[must_use]
    pub fn with_two_factor(self, on: bool) -> Self {
        Self {
            mfa_enabled: Some(on),
            ..self
        }
    }
}

#[derive(Debug, Default)]
struct World {
    roles: Vec<(String, String)>,
    members: HashMap<String, Vec<String>>,
    /// Code → (user, redirect, challenge).
    codes: HashMap<String, (FakeUser, String, String)>,
    tokens: HashMap<String, FakeUser>,
    revoked: Vec<String>,
    /// Who the consent page lets in, without asking.
    consenting: Option<FakeUser>,
    /// Answer 429 to the bot's next calls.
    rate_limited: u32,
    down: bool,
    next: u64,
}

/// The fake, listening until it is dropped.
pub struct FakeDiscord {
    pub port: u16,
    world: Arc<Mutex<World>>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for FakeDiscord {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl FakeDiscord {
    #[expect(
        clippy::disallowed_methods,
        reason = "a fake Discord's routes, not Observer's API"
    )]
    pub async fn start() -> Self {
        let world = Arc::new(Mutex::new(World::default()));
        let app = Router::new()
            .route("/api/oauth2/token", post(token))
            .route("/api/oauth2/token/revoke", post(revoke))
            .route("/api/users/@me", get(me))
            .route("/api/guilds/{guild}/roles", get(roles))
            .route("/api/guilds/{guild}/members/{user}", get(member))
            .route("/oauth2/authorize", get(authorize))
            .with_state(world.clone());
        let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
            .await
            .expect("the fake Discord binds a port");
        let port = listener.local_addr().expect("a bound port has an address").port();
        let task = tokio::spawn(async move {
            axum::serve(listener, app).await.ok();
        });
        Self { port, world, task }
    }

    fn world(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The server's roles, as (id, name).
    pub fn set_roles(&self, roles: &[(&str, &str)]) {
        self.world().roles = roles
            .iter()
            .map(|(id, name)| ((*id).to_owned(), (*name).to_owned()))
            .collect();
    }

    /// Makes `user` a member holding `roles`, or no longer a member with `None`.
    pub fn set_member(&self, user: &FakeUser, roles: Option<&[&str]>) {
        let mut world = self.world();
        match roles {
            Some(roles) => {
                world.members.insert(
                    user.id.clone(),
                    roles.iter().map(|role| (*role).to_owned()).collect(),
                );
            }
            None => {
                world.members.remove(&user.id);
            }
        }
    }

    pub fn rate_limit(&self, calls: u32) {
        self.world().rate_limited = calls;
    }

    pub fn set_down(&self, down: bool) {
        self.world().down = down;
    }

    /// The tokens revoked so far.
    pub fn revoked(&self) -> Vec<String> {
        self.world().revoked.clone()
    }

    /// Has the consent page at `/oauth2/authorize` let `user` in, as a browser would see Discord
    /// do once they agree.
    pub fn consent_as(&self, user: &FakeUser) {
        self.world().consenting = Some(user.clone());
    }

    /// What Discord's consent page does once `user` agrees: the redirect it sends the browser to.
    pub fn consent(&self, authorize_url: &str, user: &FakeUser) -> String {
        let url = Url::parse(authorize_url).expect("the consent page's address parses");
        let query: HashMap<String, String> = url.query_pairs().into_owned().collect();
        grant(&mut self.world(), &query, user)
            .expect("the consent page is asked as Discord's documentation says")
    }
}

/// The redirect the consent page sends `user` back with, once the request is one Discord takes.
fn grant(world: &mut World, query: &HashMap<String, String>, user: &FakeUser) -> Option<String> {
    let asked = |key: &str| query.get(key).map(String::as_str);
    if asked("client_id") != Some(CLIENT_ID)
        || asked("response_type") != Some("code")
        || asked("code_challenge_method") != Some("S256")
    {
        return None;
    }
    let redirect = query.get("redirect_uri")?.clone();
    let mut back = Url::parse(&redirect).ok()?;
    world.next += 1;
    let code = format!("code{}", world.next);
    world.codes.insert(
        code.clone(),
        (user.clone(), redirect, query.get("code_challenge")?.clone()),
    );
    back.query_pairs_mut()
        .append_pair("code", &code)
        .append_pair("state", query.get("state")?)
        .append_pair("iss", "https://discord.com");
    Some(back.into())
}

/// The consent page, as it answers once the user set by `consent_as` agrees.
async fn authorize(
    State(world): State<Arc<Mutex<World>>>,
    axum::extract::RawQuery(query): axum::extract::RawQuery,
) -> Response {
    let query: HashMap<String, String> = form(&query.unwrap_or_default());
    let mut world = world.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(user) = world.consenting.clone() else {
        return StatusCode::FORBIDDEN.into_response();
    };
    match grant(&mut world, &query, &user) {
        Some(back) => (StatusCode::FOUND, [(header::LOCATION, back)]).into_response(),
        None => StatusCode::BAD_REQUEST.into_response(),
    }
}

fn form(body: &str) -> HashMap<String, String> {
    Url::parse(&format!("http://form.invalid/?{body}"))
        .map(|url| url.query_pairs().into_owned().collect())
        .unwrap_or_default()
}

fn challenge(verifier: &str) -> String {
    super::base64url(&Sha256::digest(verifier.as_bytes()))
}

/// Whether the request carries the application's id and secret, in HTTP Basic.
fn client_authenticated(headers: &HeaderMap) -> bool {
    let expected = format!("{CLIENT_ID}:{CLIENT_SECRET}");
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Basic "))
        .is_some_and(|encoded| encoded == base64_standard(expected.as_bytes()))
}

fn base64_standard(bytes: &[u8]) -> String {
    let url = super::base64url(bytes).replace('-', "+").replace('_', "/");
    let padding = (4 - url.len() % 4) % 4;
    format!("{url}{}", "=".repeat(padding))
}

fn bot(headers: &HeaderMap) -> bool {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        == Some(&format!("Bot {BOT_TOKEN}"))
}

async fn token(State(world): State<Arc<Mutex<World>>>, headers: HeaderMap, body: String) -> Response {
    let form = form(&body);
    let mut world = world.lock().unwrap_or_else(PoisonError::into_inner);
    if world.down {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    if !client_authenticated(&headers)
        || form.get("grant_type").map(String::as_str) != Some("authorization_code")
    {
        return (
            StatusCode::UNAUTHORIZED,
            axum::Json(json!({ "error": "invalid_client" })),
        )
            .into_response();
    }
    let Some((user, redirect, expected)) = form.get("code").and_then(|code| world.codes.remove(code)) else {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(json!({ "error": "invalid_grant" })),
        )
            .into_response();
    };
    let verified = form
        .get("code_verifier")
        .is_some_and(|verifier| challenge(verifier) == expected);
    if !verified || form.get("redirect_uri") != Some(&redirect) {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(json!({ "error": "invalid_grant" })),
        )
            .into_response();
    }
    world.next += 1;
    let access = format!("access{}", world.next);
    world.tokens.insert(access.clone(), user);
    axum::Json(json!({
        "access_token": access,
        "token_type": "Bearer",
        "expires_in": 604_800,
        "refresh_token": "refresh",
        "scope": "identify",
    }))
    .into_response()
}

async fn revoke(State(world): State<Arc<Mutex<World>>>, headers: HeaderMap, body: String) -> StatusCode {
    let form = form(&body);
    let mut world = world.lock().unwrap_or_else(PoisonError::into_inner);
    if !client_authenticated(&headers) {
        return StatusCode::UNAUTHORIZED;
    }
    if let Some(token) = form.get("token") {
        world.tokens.remove(token);
        world.revoked.push(token.clone());
    }
    StatusCode::OK
}

async fn me(State(world): State<Arc<Mutex<World>>>, headers: HeaderMap) -> Response {
    let world = world.lock().unwrap_or_else(PoisonError::into_inner);
    let user = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .and_then(|token| world.tokens.get(token));
    match user {
        Some(user) => {
            let mut body = json!({ "id": user.id, "username": user.username, "discriminator": "0" });
            if let Some(on) = user.mfa_enabled {
                body["mfa_enabled"] = json!(on);
            }
            axum::Json(body).into_response()
        }
        None => StatusCode::UNAUTHORIZED.into_response(),
    }
}

/// The answer to a call of the bot that does not reach the guild: refused, rate limited, or about
/// another guild. `None` lets it through.
fn bot_refusal(world: &mut World, headers: &HeaderMap, guild: &str) -> Option<Response> {
    if world.down {
        return Some(StatusCode::SERVICE_UNAVAILABLE.into_response());
    }
    if !bot(headers) {
        return Some(StatusCode::UNAUTHORIZED.into_response());
    }
    if world.rate_limited > 0 {
        world.rate_limited -= 1;
        return Some(
            (
                StatusCode::TOO_MANY_REQUESTS,
                [(header::RETRY_AFTER, "0.05")],
                axum::Json(
                    json!({ "message": "You are being rate limited.", "retry_after": 0.05, "global": false }),
                ),
            )
                .into_response(),
        );
    }
    if guild != GUILD {
        return Some((StatusCode::NOT_FOUND, axum::Json(json!({ "code": 10004 }))).into_response());
    }
    None
}

async fn roles(
    State(world): State<Arc<Mutex<World>>>,
    headers: HeaderMap,
    Path(guild): Path<String>,
) -> Response {
    let mut world = world.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(response) = bot_refusal(&mut world, &headers, &guild) {
        return response;
    }
    let mut roles =
        vec![json!({ "id": GUILD, "name": "@everyone", "color": 0, "position": 0, "managed": false })];
    for (index, (id, name)) in world.roles.iter().enumerate() {
        roles.push(
            json!({ "id": id, "name": name, "color": 0x0058_65f2, "position": index + 1, "managed": false }),
        );
    }
    axum::Json(roles).into_response()
}

async fn member(
    State(world): State<Arc<Mutex<World>>>,
    headers: HeaderMap,
    Path((guild, user)): Path<(String, String)>,
) -> Response {
    let mut world = world.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(response) = bot_refusal(&mut world, &headers, &guild) {
        return response;
    }
    match world.members.get(&user) {
        Some(roles) => {
            axum::Json(json!({ "roles": roles, "joined_at": "2026-01-01T00:00:00Z" })).into_response()
        }
        None => (StatusCode::NOT_FOUND, axum::Json(json!({ "code": 10007 }))).into_response(),
    }
}
