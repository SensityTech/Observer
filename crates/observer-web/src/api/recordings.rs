//! The death recordings of a server, the players marked for them, and their settings. A part's
//! bytes are the records the player's game sent, which the panel plays as it plays a live view.

use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use observer_app::Caller;
use observer_domain::recordings::{
    Recording, RecordingKept, RecordingList, RecordingMark, RecordingMarkNote, RecordingsSettings,
};

use crate::error::Failure;
use crate::extract::{JsonBody, Name, Params, Server};

pub(crate) async fn list(Server(state): Server) -> Result<Json<RecordingList>, Failure> {
    Ok(Json(state.recordings.list().await?))
}

pub(crate) async fn get(Server(state): Server, Name(id): Name) -> Result<Json<Recording>, Failure> {
    Ok(Json(state.recordings.get(&id).await?))
}

/// The records of one part, read once per request, each read in the audit log.
pub(crate) async fn part(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Params((id, role)): Params<(String, String)>,
) -> Result<Response, Failure> {
    let bytes = state.recordings.part(&caller, &id, &role).await?;
    let mut response = Body::from(bytes).into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

pub(crate) async fn set_kept(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Name(id): Name,
    JsonBody(request): JsonBody<RecordingKept>,
) -> Result<Json<Recording>, Failure> {
    Ok(Json(state.recordings.set_kept(&caller, &id, request.kept).await?))
}

pub(crate) async fn delete(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Name(id): Name,
) -> Result<StatusCode, Failure> {
    state.recordings.delete(&caller, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn marks(Server(state): Server) -> Result<Json<Vec<RecordingMark>>, Failure> {
    Ok(Json(state.recordings.marks().await?))
}

pub(crate) async fn mark(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Name(license): Name,
    JsonBody(request): JsonBody<RecordingMarkNote>,
) -> Result<Json<RecordingMark>, Failure> {
    Ok(Json(
        state.recordings.mark(&caller, &license, request.note).await?,
    ))
}

pub(crate) async fn unmark(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Name(license): Name,
) -> Result<StatusCode, Failure> {
    state.recordings.unmark(&caller, &license).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn settings(Server(state): Server) -> Json<RecordingsSettings> {
    Json(state.recordings.settings())
}

pub(crate) async fn change_settings(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(settings): JsonBody<RecordingsSettings>,
) -> Result<Json<RecordingsSettings>, Failure> {
    state.recordings.change_settings(&caller, settings).await?;
    Ok(Json(state.recordings.settings()))
}
