use std::collections::HashMap;

use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use observer_app::Caller;
use observer_app::discord::{Callback, Started};
use observer_domain::accounts::Role;
use observer_domain::discord::{
    DiscordFinishRequest, DiscordLinksRequest, DiscordReauthRequest, DiscordRole, DiscordSettings,
    DiscordSettingsRequest, DiscordSignIn,
};

use crate::AppState;
use crate::api::auth;
use crate::error::Failure;
use crate::extract::{Id, JsonBody, RemoteClient};
use crate::gate;
use crate::proxy::Remote;

/// How long the cookie binding a sign-in to its browser lives: as long as the flow may.
const BINDING_SECONDS: i64 = 600;

pub(crate) async fn sign_in(State(state): State<AppState>) -> Result<Json<DiscordSignIn>, Failure> {
    Ok(Json(state.discord.sign_in().await?))
}

/// Sends the browser to Discord, from the panel at its own address only.
pub(crate) async fn start(
    State(state): State<AppState>,
    Extension(remote): Extension<Remote>,
    RemoteClient(client): RemoteClient,
    headers: HeaderMap,
) -> Result<Response, Failure> {
    let host = headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        .unwrap_or_default();
    let started = state
        .discord
        .start_login(&format!("{}://{host}", remote.scheme()), &client)
        .await?;
    Ok(redirect(&state, remote, started))
}

pub(crate) async fn reauth(
    State(state): State<AppState>,
    Extension(remote): Extension<Remote>,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<DiscordReauthRequest>,
) -> Result<Response, Failure> {
    let started = state.discord.start_reauth(&caller, &request.return_to).await?;
    Ok(redirect(&state, remote, started))
}

/// Where Discord sends the browser back. It always answers with a redirect to the panel: a
/// failure travels in the fragment, which never reaches a server's log.
pub(crate) async fn callback(
    State(state): State<AppState>,
    RemoteClient(client): RemoteClient,
    headers: HeaderMap,
    query: Result<Query<HashMap<String, String>>, QueryRejection>,
) -> Response {
    let mut query = query.map(|Query(query)| query).unwrap_or_default();
    let callback = Callback {
        code: query.remove("code"),
        state: query.remove("state"),
        iss: query.remove("iss"),
        error: query.remove("error"),
    };
    let browser = gate::cookie(&headers, &state.discord_cookie());
    let location = state.discord.callback(callback, browser, &client).await;
    match HeaderValue::from_str(&location) {
        Ok(location) => (StatusCode::SEE_OTHER, [(header::LOCATION, location)]).into_response(),
        Err(_) => StatusCode::BAD_REQUEST.into_response(),
    }
}

/// Opens the session a sign-in earned, as a password login does, and drops the binding cookie.
pub(crate) async fn finish(
    State(state): State<AppState>,
    Extension(remote): Extension<Remote>,
    RemoteClient(client): RemoteClient,
    headers: HeaderMap,
    JsonBody(request): JsonBody<DiscordFinishRequest>,
) -> Result<Response, Failure> {
    let browser = gate::cookie(&headers, &state.discord_cookie());
    let signed_in = state.discord.finish(&request.grant, browser, &client).await?;
    let mut response = auth::signed_in(&state, remote, StatusCode::OK, signed_in, request.remember);
    if let Ok(expired) = HeaderValue::from_str(&binding_cookie(&state, "", 0, remote)) {
        response.headers_mut().append(header::SET_COOKIE, expired);
    }
    Ok(response)
}

pub(crate) async fn settings(
    State(state): State<AppState>,
) -> Result<Json<Option<DiscordSettings>>, Failure> {
    Ok(Json(state.discord.settings().await?))
}

pub(crate) async fn change_settings(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<DiscordSettingsRequest>,
) -> Result<Json<DiscordSettings>, Failure> {
    Ok(Json(state.discord.save_settings(&caller, request).await?))
}

pub(crate) async fn remove_settings(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<StatusCode, Failure> {
    state.discord.remove_settings(&caller).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn guild_roles(State(state): State<AppState>) -> Result<Json<Vec<DiscordRole>>, Failure> {
    Ok(Json(state.discord.guild_roles().await?))
}

pub(crate) async fn set_links(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Id(id): Id,
    JsonBody(request): JsonBody<DiscordLinksRequest>,
) -> Result<Json<Role>, Failure> {
    let role = state
        .discord
        .set_links(&caller, id, &request.links, request.version)
        .await?;
    Ok(Json(role))
}

fn redirect(state: &AppState, remote: Remote, started: Started) -> Response {
    let cookie = binding_cookie(state, &started.browser, BINDING_SECONDS, remote);
    ([(header::SET_COOKIE, cookie)], Json(started.redirect)).into_response()
}

/// The cookie that binds a sign-in to the browser that started it. `SameSite=Lax`, unlike the
/// session's: Discord's redirect back is a navigation from another site, which a strict cookie
/// would not follow. It only reaches the sign-in's own routes.
fn binding_cookie(state: &AppState, value: &str, max_age: i64, remote: Remote) -> String {
    let name = state.discord_cookie();
    let mut cookie =
        format!("{name}={value}; Path=/api/auth/discord; HttpOnly; SameSite=Lax; Max-Age={max_age}");
    if remote.https {
        cookie.push_str("; Secure");
    }
    cookie
}
