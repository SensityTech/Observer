//! The crash knowledge base: read with the drops' statistics, written and shared under its own
//! permission. Which signatures an entry explains needs the drops to run.

use axum::extract::{FromRequestParts, Path, State};
use axum::http::request::Parts;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use observer_app::Caller;
use observer_domain::crash_knowledge::{
    CrashExplanations, CrashFindingRequest, CrashFindings, CrashKnowledge, CrashNote, CrashNoteEdit,
    CrashNoteFields, KnowledgeImportOutcome, KnowledgeImportPreview, KnowledgeImportRequest,
};
use observer_domain::error::ErrorCode;

use super::drops::RangeQuery;
use crate::AppState;
use crate::error::Failure;
use crate::extract::{Id, JsonBody, QueryParams};

pub(crate) async fn list(State(state): State<AppState>) -> Result<Json<CrashKnowledge>, Failure> {
    Ok(Json(state.crash_notes.list().await?))
}

pub(crate) async fn create(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(note): JsonBody<CrashNoteFields>,
) -> Result<(StatusCode, Json<CrashNote>), Failure> {
    Ok((
        StatusCode::CREATED,
        Json(state.crash_notes.create(&caller, note).await?),
    ))
}

pub(crate) async fn edit(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Id(id): Id,
    JsonBody(edit): JsonBody<CrashNoteEdit>,
) -> Result<Json<CrashNote>, Failure> {
    Ok(Json(state.crash_notes.edit(&caller, id, edit).await?))
}

pub(crate) async fn delete(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Id(id): Id,
) -> Result<StatusCode, Failure> {
    state.crash_notes.delete(&caller, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn explain(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    QueryParams(query): QueryParams<RangeQuery>,
) -> Result<Json<CrashExplanations>, Failure> {
    let drops = state.drops()?;
    Ok(Json(
        state
            .crash_notes
            .explain(drops, query.range(), caller.permissions)
            .await?,
    ))
}

pub(crate) async fn findings(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Id(id): Id,
) -> Result<Json<CrashFindings>, Failure> {
    Ok(Json(state.crash_notes.findings(id, caller.permissions).await?))
}

pub(crate) async fn add_finding(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Id(id): Id,
    JsonBody(finding): JsonBody<CrashFindingRequest>,
) -> Result<Json<CrashFindings>, Failure> {
    Ok(Json(state.crash_notes.add_finding(&caller, id, finding).await?))
}

/// The `{id}` and `{finding}` of a path.
pub(crate) struct FindingPath(i64, i64);

impl<S: Send + Sync> FromRequestParts<S> for FindingPath {
    type Rejection = Failure;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Failure> {
        Path::<(i64, i64)>::from_request_parts(parts, state)
            .await
            .map(|Path((id, finding))| Self(id, finding))
            .map_err(|_| ErrorCode::NotFound.into())
    }
}

pub(crate) async fn delete_finding(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    FindingPath(id, finding): FindingPath,
) -> Result<Json<CrashFindings>, Failure> {
    Ok(Json(
        state.crash_notes.delete_finding(&caller, id, finding).await?,
    ))
}

/// The server's own entries as a file to download.
pub(crate) async fn export(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Response, Failure> {
    let file = state.crash_notes.export(&caller).await?;
    let body = serde_json::to_string_pretty(&file).map_err(|_| ErrorCode::Internal)?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8".to_owned()),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"observer-crash-knowledge.json\"".to_owned(),
            ),
        ],
        body,
    )
        .into_response())
}

pub(crate) async fn preview(
    State(state): State<AppState>,
    JsonBody(request): JsonBody<KnowledgeImportRequest>,
) -> Result<Json<KnowledgeImportPreview>, Failure> {
    Ok(Json(state.crash_notes.preview(&request).await?))
}

pub(crate) async fn import(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<KnowledgeImportRequest>,
) -> Result<Json<KnowledgeImportOutcome>, Failure> {
    Ok(Json(state.crash_notes.import(&caller, request).await?))
}
