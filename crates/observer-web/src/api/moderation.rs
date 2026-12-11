//! What the staff does to the players connected now: a kick, a kick of everyone, an announcement,
//! a message to one player, and the kick message. A player is addressed by their server id.

use axum::http::StatusCode;
use axum::{Extension, Json};
use observer_app::Caller;
use observer_domain::drops::DropsRange;
use observer_domain::moderation::{
    AnnouncementRequest, DirectMessageRequest, KickAllRequest, KickRequest, KickSettings, KickedAll,
    ModerationCounts,
};
use serde::Deserialize;

use crate::error::Failure;
use crate::extract::{JsonBody, QueryParams, Server};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CountsQuery {
    #[serde(default = "day")]
    range: DropsRange,
}

fn day() -> DropsRange {
    DropsRange::Day
}

/// `?range=24h`: the players the staff kicked and the bans it made, as counts only.
pub(crate) async fn counts(
    Server(state): Server,
    QueryParams(query): QueryParams<CountsQuery>,
) -> Result<Json<ModerationCounts>, Failure> {
    Ok(Json(state.moderation.counts(query.range).await?))
}

pub(crate) async fn kick(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<KickRequest>,
) -> Result<StatusCode, Failure> {
    state.moderation.kick(&caller, request).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn kick_all(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<KickAllRequest>,
) -> Result<Json<KickedAll>, Failure> {
    Ok(Json(state.moderation.kick_all(&caller, request).await?))
}

pub(crate) async fn announce(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<AnnouncementRequest>,
) -> Result<StatusCode, Failure> {
    state.moderation.announce(&caller, request).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn message(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<DirectMessageRequest>,
) -> Result<StatusCode, Failure> {
    state.moderation.message(&caller, request).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn settings(Server(state): Server) -> Result<Json<KickSettings>, Failure> {
    Ok(Json(state.moderation.settings().await?))
}

pub(crate) async fn change_settings(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(settings): JsonBody<KickSettings>,
) -> Result<Json<KickSettings>, Failure> {
    state.moderation.change_settings(&caller, settings).await?;
    Ok(Json(state.moderation.settings().await?))
}
