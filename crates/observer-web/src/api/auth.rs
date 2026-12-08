use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use observer_app::{Caller, SignedIn};
use observer_domain::accounts::{LoginRequest, LoginResponse, Me, ReauthRequest};
use observer_domain::live::WsTicket;

use crate::AppState;
use crate::error::Failure;
use crate::extract::{JsonBody, RemoteClient};
use crate::gate;
use crate::proxy::Remote;

pub(crate) async fn login(
    State(state): State<AppState>,
    Extension(remote): Extension<Remote>,
    RemoteClient(client): RemoteClient,
    JsonBody(request): JsonBody<LoginRequest>,
) -> Result<Response, Failure> {
    let signed_in = state
        .accounts
        .login(
            &request.username,
            request.password,
            request.code.as_deref(),
            &client,
        )
        .await?;
    Ok(self::signed_in(
        &state,
        remote,
        StatusCode::OK,
        signed_in,
        request.remember,
    ))
}

/// The cookie takes the session's token; the body hands the panel its key, once. A remembered
/// cookie lasts as long as the session can.
pub(crate) fn signed_in(
    state: &AppState,
    remote: Remote,
    status: StatusCode,
    signed_in: SignedIn,
    remember: bool,
) -> Response {
    let max_age = remember.then(|| signed_in.lifetime.as_secs());
    let cookie = gate::session_cookie(&state.cookie, &signed_in.token, max_age, remote);
    let body = LoginResponse {
        session_key: signed_in.key,
        me: signed_in.me,
    };
    (status, [(header::SET_COOKIE, cookie)], Json(body)).into_response()
}

pub(crate) async fn logout(
    State(state): State<AppState>,
    Extension(remote): Extension<Remote>,
    Extension(caller): Extension<Caller>,
) -> Result<Response, Failure> {
    state.accounts.logout(&caller).await?;
    let cookie = gate::expired_cookie(&state.cookie, remote);
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

pub(crate) async fn me(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Json<Me>, Failure> {
    Ok(Json(state.accounts.me(&caller).await?))
}

pub(crate) async fn reauth(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<ReauthRequest>,
) -> Result<StatusCode, Failure> {
    state
        .accounts
        .reauthenticate(&caller, request.password, request.code.as_deref())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn ws_ticket(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Json<WsTicket>, Failure> {
    let ticket = state.accounts.issue_ticket(&caller)?;
    Ok(Json(WsTicket { ticket }))
}
