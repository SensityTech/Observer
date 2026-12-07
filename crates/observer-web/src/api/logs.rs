//! The log channels: a page of lines, the channels, and their settings. New lines come over the
//! websocket.

use axum::{Extension, Json};
use observer_app::Caller;
use observer_domain::logs::{LogChannels, LogPage, LogQuery, LogsSettings};

use crate::error::Failure;
use crate::extract::{JsonBody, QueryParams, Server};

pub(crate) async fn page(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    QueryParams(query): QueryParams<LogQuery>,
) -> Result<Json<LogPage>, Failure> {
    Ok(Json(state.logs()?.page(query, caller.permissions).await?))
}

pub(crate) async fn channels(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
) -> Result<Json<LogChannels>, Failure> {
    Ok(Json(state.logs()?.channels(caller.permissions).await?))
}

pub(crate) async fn settings(Server(state): Server) -> Result<Json<LogsSettings>, Failure> {
    Ok(Json(state.logs()?.settings()))
}

pub(crate) async fn change_settings(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(settings): JsonBody<LogsSettings>,
) -> Result<Json<LogsSettings>, Failure> {
    Ok(Json(state.logs()?.change_settings(&caller, settings).await?))
}
