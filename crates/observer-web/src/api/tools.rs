//! The server tools: the Tools page, a scan, the fix the owner confirms, an undo and the settings,
//! and the texture optimiser's plan, its staging and its undo.
//! Reading and scanning are the owner's; anything that writes into the server folder or changes
//! what runs at every start takes the password again.

use axum::{Extension, Json};
use observer_app::Caller;
use observer_domain::readiness::ReadinessReport;
use observer_domain::tools::{
    TexturePlanRequest, ToolFixRequest, ToolRun, ToolSettingsChange, ToolUndoRequest, ToolsView,
};

use crate::error::Failure;
use crate::extract::{JsonBody, Server};

pub(crate) async fn view(Server(state): Server) -> Result<Json<ToolsView>, Failure> {
    Ok(Json(state.tools.view().await?))
}

/// The latest report on FiveM for GTAV Enhanced since Observer started, null before the first.
pub(crate) async fn readiness(Server(state): Server) -> Json<Option<ReadinessReport>> {
    Json(state.tools.last_readiness())
}

/// Reads the server folder afresh for what will not pass as is on FiveM for GTAV Enhanced. Nothing
/// is written.
pub(crate) async fn read_readiness(Server(state): Server) -> Result<Json<ReadinessReport>, Failure> {
    Ok(Json(state.tools.readiness().await?))
}

/// Keeps the plan whose digest the request names for the next start of FXServer, which writes it
/// before FXServer starts if a fresh scan plans exactly that.
pub(crate) async fn stage(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<ToolFixRequest>,
) -> Result<Json<ToolsView>, Failure> {
    Ok(Json(state.tools.stage(&caller, &request.plan).await?))
}

pub(crate) async fn unstage(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
) -> Result<Json<ToolsView>, Failure> {
    Ok(Json(state.tools.unstage(&caller).await?))
}

/// Scans the server folder and records the report: nothing is written.
pub(crate) async fn scan(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
) -> Result<Json<ToolRun>, Failure> {
    Ok(Json(state.tools.scan(&caller).await?))
}

/// Applies the plan whose digest the request names, once a fresh scan plans exactly that, with
/// FXServer stopped.
pub(crate) async fn fix(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<ToolFixRequest>,
) -> Result<Json<ToolRun>, Failure> {
    Ok(Json(state.tools.fix(&caller, &request.plan).await?))
}

pub(crate) async fn undo(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<ToolUndoRequest>,
) -> Result<Json<ToolRun>, Failure> {
    Ok(Json(state.tools.undo(&caller, request).await?))
}

pub(crate) async fn change_settings(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(change): JsonBody<ToolSettingsChange>,
) -> Result<Json<ToolsView>, Failure> {
    Ok(Json(state.tools.change_settings(&caller, change).await?))
}

/// Plans the heavy files the request names for a longest side, and records the report: nothing is
/// written.
pub(crate) async fn plan_textures(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<TexturePlanRequest>,
) -> Result<Json<ToolRun>, Failure> {
    Ok(Json(state.tools.plan_textures(&caller, request).await?))
}

/// Keeps the texture plan whose digest the request names for the next start of FXServer, which
/// writes it before FXServer starts if the same files still plan exactly that.
pub(crate) async fn stage_textures(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<ToolFixRequest>,
) -> Result<Json<ToolsView>, Failure> {
    Ok(Json(state.tools.stage_textures(&caller, &request.plan).await?))
}

pub(crate) async fn unstage_textures(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
) -> Result<Json<ToolsView>, Failure> {
    Ok(Json(state.tools.unstage_textures(&caller).await?))
}

/// Puts back the original dictionaries the request names, with FXServer stopped.
pub(crate) async fn undo_textures(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<ToolUndoRequest>,
) -> Result<Json<ToolRun>, Failure> {
    Ok(Json(state.tools.undo_textures(&caller, request).await?))
}
