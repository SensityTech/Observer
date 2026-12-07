//! Bans: the list and its search, a ban, its edits and its lifting, the bans of a profile, the
//! refusal message and the templates. A ban is addressed by its code, which names no player.

use axum::extract::State;
use axum::http::StatusCode;
use axum::{Extension, Json};
use observer_app::Caller;
use observer_domain::bans::{
    Ban, BanEditRequest, BanFilter, BanPage, BanRequest, BanTemplate, BansSettings, LiftRequest,
};
use serde::Deserialize;
use tracing::warn;

use crate::AppState;
use crate::error::Failure;
use crate::extract::{Id, JsonBody, Name, QueryParams, Server};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PageQuery {
    #[serde(default)]
    filter: BanFilter,
    search: Option<String>,
    after: Option<String>,
}

pub(crate) async fn page(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    QueryParams(query): QueryParams<PageQuery>,
) -> Result<Json<BanPage>, Failure> {
    let page = state
        .bans
        .page(
            query.filter,
            query.search.as_deref(),
            query.after.as_deref(),
            caller.permissions,
        )
        .await?;
    Ok(Json(page))
}

/// A ban of every server also drops the players it refuses on the others.
pub(crate) async fn create(
    State(app): State<AppState>,
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<BanRequest>,
) -> Result<(StatusCode, Json<Ban>), Failure> {
    let ban = state.bans.ban(&caller, request).await?;
    if ban.server.is_none() {
        for other in app.running_servers() {
            if other.id == state.id {
                continue;
            }
            if let Err(error) = other.bans.enforce(&ban.code).await {
                warn!(server = %other.id, %error, "a ban of every server could not drop its players there");
            }
        }
    }
    Ok((StatusCode::CREATED, Json(ban)))
}

pub(crate) async fn edit(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Name(code): Name,
    JsonBody(request): JsonBody<BanEditRequest>,
) -> Result<Json<Ban>, Failure> {
    Ok(Json(state.bans.edit(&caller, &code, request).await?))
}

pub(crate) async fn lift(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Name(code): Name,
    JsonBody(request): JsonBody<LiftRequest>,
) -> Result<StatusCode, Failure> {
    state.bans.lift(&caller, &code, request).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn templates(Server(state): Server) -> Result<Json<Vec<BanTemplate>>, Failure> {
    Ok(Json(state.bans.templates().await?))
}

pub(crate) async fn of_player(Server(state): Server, Id(id): Id) -> Result<Json<Vec<Ban>>, Failure> {
    Ok(Json(state.bans.of_player(id).await?))
}

pub(crate) async fn settings(Server(state): Server) -> Result<Json<BansSettings>, Failure> {
    Ok(Json(state.bans.settings().await?))
}

pub(crate) async fn change_settings(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(settings): JsonBody<BansSettings>,
) -> Result<Json<BansSettings>, Failure> {
    state.bans.change_settings(&caller, settings).await?;
    Ok(Json(state.bans.settings().await?))
}
