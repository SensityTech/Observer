use axum::extract::State;
use axum::http::StatusCode;
use axum::{Extension, Json};
use observer_app::{Caller, file_group};
use observer_domain::error::ErrorCode;
use observer_domain::features::Feature;
use observer_domain::files::{
    AccessKey, AddKeyRequest, CreateServiceRequest, CreatedServiceAccess, FileAccesses, FileGroup,
    FileGroupRequest, FileSession, FileSettings, FileSettingsChange, MyFileAccess, RotateKeyRequest,
    ServiceAccess, ServiceChange, UserGroupsRequest,
};

use crate::AppState;
use crate::error::Failure;
use crate::extract::{Id, JsonBody, Server};

pub(crate) async fn groups(Server(state): Server) -> Result<Json<Vec<FileGroup>>, Failure> {
    let groups = state.files.groups(&state.id).await?;
    Ok(Json(groups.into_iter().map(file_group).collect()))
}

pub(crate) async fn create_group(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<FileGroupRequest>,
) -> Result<(StatusCode, Json<FileGroup>), Failure> {
    let group = state
        .files
        .create_group(
            &caller,
            &state.id,
            request.name,
            request.description,
            request.rules,
        )
        .await?;
    Ok((StatusCode::CREATED, Json(file_group(group))))
}

pub(crate) async fn update_group(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Id(id): Id,
    JsonBody(request): JsonBody<FileGroupRequest>,
) -> Result<Json<FileGroup>, Failure> {
    let group = state.files.update_group(&caller, &state.id, id, request).await?;
    Ok(Json(file_group(group)))
}

pub(crate) async fn delete_group(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Id(id): Id,
) -> Result<StatusCode, Failure> {
    state.files.delete_group(&caller, &state.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn set_user_groups(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Id(user_id): Id,
    JsonBody(request): JsonBody<UserGroupsRequest>,
) -> Result<StatusCode, Failure> {
    state
        .files
        .set_user_groups(&caller, user_id, request.groups, request.previous)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn my_access(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Json<Option<MyFileAccess>>, Failure> {
    let mut access = state.files.my_access(&caller).await?;
    // While SFTP is off an account sees its keys only to remove them.
    access.running = state.features.runs(Feature::Sftp);
    if !access.running && access.keys.is_empty() {
        return Ok(Json(None));
    }
    Ok(Json(Some(access)))
}

pub(crate) async fn add_key(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<AddKeyRequest>,
) -> Result<(StatusCode, Json<AccessKey>), Failure> {
    let key = state.files.add_own_key(&caller, &request.public_key).await?;
    Ok((StatusCode::CREATED, Json(key)))
}

pub(crate) async fn remove_key(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Id(id): Id,
) -> Result<StatusCode, Failure> {
    state.files.remove_own_key(&caller, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn accesses(State(state): State<AppState>) -> Result<Json<FileAccesses>, Failure> {
    Ok(Json(state.files.accesses().await?))
}

pub(crate) async fn create_service(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<CreateServiceRequest>,
) -> Result<(StatusCode, Json<CreatedServiceAccess>), Failure> {
    let created = state.files.create_service(&caller, request).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub(crate) async fn delete_service(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Id(id): Id,
) -> Result<StatusCode, Failure> {
    state.files.delete_service(&caller, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn update_service(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Id(id): Id,
    JsonBody(change): JsonBody<ServiceChange>,
) -> Result<Json<ServiceAccess>, Failure> {
    Ok(Json(state.files.update_service(&caller, id, change).await?))
}

pub(crate) async fn rotate_service_key(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Id(id): Id,
    JsonBody(request): JsonBody<RotateKeyRequest>,
) -> Result<Json<CreatedServiceAccess>, Failure> {
    Ok(Json(state.files.rotate_service_key(&caller, id, request).await?))
}

pub(crate) async fn revoke_service_key(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Id(id): Id,
) -> Result<StatusCode, Failure> {
    state.files.revoke_service_key(&caller, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn sessions(State(state): State<AppState>) -> Json<Vec<FileSession>> {
    Json(state.files.sessions())
}

pub(crate) async fn close_session(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Id(id): Id,
) -> Result<StatusCode, Failure> {
    let id = u64::try_from(id).map_err(|_| Failure::from(ErrorCode::NotFound))?;
    state.files.close_session(&caller, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn settings(State(state): State<AppState>) -> Result<Json<FileSettings>, Failure> {
    Ok(Json(state.files.load_settings().await?))
}

pub(crate) async fn change_settings(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(change): JsonBody<FileSettingsChange>,
) -> Result<Json<FileSettings>, Failure> {
    Ok(Json(state.files.change_settings(&caller, change).await?))
}
