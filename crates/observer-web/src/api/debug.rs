//! What the resources of a server that counts send and receive, how long their threads run, and
//! the captures of FXServer's profiler. Reading it takes the diagnostics permission; a capture,
//! the console's; saying a host is known is the owner's.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use observer_app::Caller;
use observer_domain::debug::{
    DebugBags, DebugCosts, DebugEvents, DebugHttp, DebugProfiler, DebugQuery, DebugStatus, DebugThreads,
    KnownHost, ProfileDetail, ProfileRequest,
};
use observer_domain::features::Feature;

use crate::AppState;
use crate::error::Failure;
use crate::extract::{JsonBody, QueryParams};

pub(crate) async fn status(State(state): State<AppState>) -> Json<DebugStatus> {
    if !state.features.runs(Feature::Debug) {
        return Json(DebugStatus::off(state.features.held(Feature::Debug)));
    }
    Json(state.debug.status())
}

pub(crate) async fn events(
    State(state): State<AppState>,
    QueryParams(query): QueryParams<DebugQuery>,
) -> Json<DebugEvents> {
    Json(state.debug.events(query.window))
}

pub(crate) async fn bags(
    State(state): State<AppState>,
    QueryParams(query): QueryParams<DebugQuery>,
) -> Json<DebugBags> {
    Json(state.debug.bags(query.window))
}

pub(crate) async fn http(
    State(state): State<AppState>,
    QueryParams(query): QueryParams<DebugQuery>,
) -> Json<DebugHttp> {
    Json(state.debug.http(query.window))
}

pub(crate) async fn threads(
    State(state): State<AppState>,
    QueryParams(query): QueryParams<DebugQuery>,
) -> Json<DebugThreads> {
    Json(state.debug.threads(query.window))
}

pub(crate) async fn costs(State(state): State<AppState>) -> Json<DebugCosts> {
    Json(state.debug.costs())
}

pub(crate) async fn profiler(State(state): State<AppState>) -> Json<DebugProfiler> {
    Json(state.debug.profiler())
}

pub(crate) async fn record(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<ProfileRequest>,
) -> Result<Json<DebugProfiler>, Failure> {
    Ok(Json(state.debug.record(&caller, request.ticks).await?))
}

pub(crate) async fn profile(
    State(state): State<AppState>,
    Path(id): Path<u32>,
) -> Result<Json<ProfileDetail>, Failure> {
    Ok(Json(ProfileDetail::clone(&*state.debug.profile(id)?)))
}

pub(crate) async fn know_host(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(known): JsonBody<KnownHost>,
) -> Result<StatusCode, Failure> {
    state.debug.know_host(&caller, known.resource, known.host).await?;
    Ok(StatusCode::NO_CONTENT)
}
