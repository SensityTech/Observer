//! Observer's build archive, shared by every server. Every change answers the whole status; the
//! folder it lies in is the owner's to see.

use axum::extract::State;
use axum::{Extension, Json};
use observer_app::Caller;
use observer_domain::build_archive::{
    ArchiveImport, ArchivePin, ArchiveRemoval, ArchiveSettingsChange, ArchiveStatus,
};
use observer_domain::edition::ServerProgram;
use observer_domain::error::ErrorCode;

use crate::AppState;
use crate::error::Failure;
use crate::extract::{JsonBody, Params};

pub(crate) async fn view(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Json<ArchiveStatus>, Failure> {
    Ok(Json(state.build_archive()?.status(caller.is_owner)))
}

pub(crate) async fn look(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Json<ArchiveStatus>, Failure> {
    Ok(Json(state.build_archive()?.look(&caller).await?))
}

pub(crate) async fn change_settings(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(change): JsonBody<ArchiveSettingsChange>,
) -> Result<Json<ArchiveStatus>, Failure> {
    Ok(Json(
        state.build_archive()?.change_settings(&caller, change).await?,
    ))
}

pub(crate) async fn pin(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Params((program, build)): Params<(String, u32)>,
    JsonBody(pin): JsonBody<ArchivePin>,
) -> Result<Json<ArchiveStatus>, Failure> {
    let program = program_of(&program)?;
    Ok(Json(
        state
            .build_archive()?
            .pin(&caller, program, build, pin.pinned)
            .await?,
    ))
}

pub(crate) async fn remove(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Params((program, build)): Params<(String, u32)>,
    JsonBody(removal): JsonBody<ArchiveRemoval>,
) -> Result<Json<ArchiveStatus>, Failure> {
    let program = program_of(&program)?;
    Ok(Json(
        state
            .build_archive()?
            .remove(&caller, program, build, removal.last_copy)
            .await?,
    ))
}

pub(crate) async fn import(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(import): JsonBody<ArchiveImport>,
) -> Result<Json<ArchiveStatus>, Failure> {
    Ok(Json(state.build_archive()?.import(&caller, import).await?))
}

fn program_of(name: &str) -> Result<ServerProgram, Failure> {
    ServerProgram::from_name(name).ok_or_else(|| ErrorCode::NotFound.into())
}
