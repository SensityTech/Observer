//! The log channels: a page of lines, the channels, and their settings. New lines come over the
//! websocket.

use axum::extract::State;
use axum::{Extension, Json};
use observer_app::Caller;
use observer_domain::logs::{LogChannels, LogPage, LogQuery, LogsSettings};

use crate::AppState;
use crate::error::Failure;
use crate::extract::{JsonBody, QueryParams};

pub(crate) async fn page(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    QueryParams(query): QueryParams<LogQuery>,
) -> Result<Json<LogPage>, Failure> {
    Ok(Json(state.logs()?.page(query, caller.permissions).await?))
}

pub(crate) async fn channels(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Json<LogChannels>, Failure> {
    Ok(Json(state.logs()?.channels(caller.permissions).await?))
}

pub(crate) async fn settings(State(state): State<AppState>) -> Result<Json<LogsSettings>, Failure> {
    Ok(Json(state.logs()?.settings()))
}

pub(crate) async fn change_settings(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(settings): JsonBody<LogsSettings>,
) -> Result<Json<LogsSettings>, Failure> {
    Ok(Json(state.logs()?.change_settings(&caller, settings).await?))
}
