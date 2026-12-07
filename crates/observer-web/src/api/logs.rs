//! The log channels: a page of lines, the channels, their settings, an export of a filtered view,
//! and the searches the staff keep. New lines come over the websocket.

use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use futures_util::stream;
use observer_app::Caller;
use observer_domain::logs::{
    LogChannels, LogExportFormat, LogExportQuery, LogPage, LogQuery, LogSearch, LogSearches, LogsSettings,
    LogsSettingsView, MAX_EXPORT_LINES, MAX_PAGE, SaveLogSearch,
};
use tracing::error;

use crate::AppState;
use crate::csv;
use crate::error::Failure;
use crate::extract::{JsonBody, QueryParams};

pub(crate) async fn page(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    QueryParams(query): QueryParams<LogQuery>,
) -> Result<Json<LogPage>, Failure> {
    let logs = state.logs()?;
    let reader = logs.reader(&caller).await?;
    Ok(Json(logs.page(query, &reader).await?))
}

pub(crate) async fn channels(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Json<LogChannels>, Failure> {
    let logs = state.logs()?;
    let reader = logs.reader(&caller).await?;
    Ok(Json(logs.channels(&reader).await?))
}

pub(crate) async fn settings(State(state): State<AppState>) -> Result<Json<LogsSettingsView>, Failure> {
    Ok(Json(state.logs()?.settings_view().await?))
}

pub(crate) async fn change_settings(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(settings): JsonBody<LogsSettings>,
) -> Result<Json<LogsSettings>, Failure> {
    Ok(Json(state.logs()?.change_settings(&caller, settings).await?))
}

/// Where an export stands between two pages.
enum Export {
    Head,
    Below { before: Option<i64>, sent: usize },
    Done,
}

/// Streams the lines the filter shows that the caller reads, newest first and the newest
/// `MAX_EXPORT_LINES` at most, read a page at a time as the client takes them. The export is
/// audited before the first byte leaves.
pub(crate) async fn export(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    QueryParams(query): QueryParams<LogExportQuery>,
) -> Result<Response, Failure> {
    let logs = state.logs()?.clone();
    logs.record_export(&caller, &query).await?;
    let reader = logs.reader(&caller).await?;
    let format = query.format;
    let filter = query.filter();
    let lines = stream::unfold(Export::Head, move |export| {
        let (logs, reader, filter) = (logs.clone(), reader.clone(), filter.clone());
        async move {
            match export {
                Export::Head => {
                    let head = match format {
                        LogExportFormat::Csv => csv::LOG_HEADER.to_owned(),
                        LogExportFormat::Jsonl => String::new(),
                    };
                    Some((
                        Ok(head),
                        Export::Below {
                            before: None,
                            sent: 0,
                        },
                    ))
                }
                Export::Below { before, sent } => {
                    let room = MAX_EXPORT_LINES.saturating_sub(sent);
                    if room == 0 {
                        return None;
                    }
                    let query = LogQuery {
                        before,
                        limit: Some(MAX_PAGE),
                        ..filter
                    };
                    match logs.page(query, &reader).await {
                        Ok(page) if page.lines.is_empty() => None,
                        Ok(mut page) => {
                            let full = page.lines.len();
                            page.lines.truncate(room);
                            let cut = page.lines.len() < full;
                            let text = match format {
                                LogExportFormat::Csv => csv::log_rows(&page.lines),
                                LogExportFormat::Jsonl => csv::log_json_lines(&page.lines),
                            };
                            let next = match page.next {
                                Some(next) if !cut => Export::Below {
                                    before: Some(next),
                                    sent: sent + page.lines.len(),
                                },
                                _ => Export::Done,
                            };
                            Some((Ok(text), next))
                        }
                        Err(failure) => {
                            error!(error = %failure, "the export of the log channels stopped");
                            Some((Err(failure), Export::Done))
                        }
                    }
                }
                Export::Done => None,
            }
        }
    });
    let (kind, name) = match format {
        LogExportFormat::Csv => (
            "text/csv; charset=utf-8",
            "attachment; filename=\"observer-logs.csv\"",
        ),
        LogExportFormat::Jsonl => (
            "application/x-ndjson; charset=utf-8",
            "attachment; filename=\"observer-logs.jsonl\"",
        ),
    };
    let headers = [(header::CONTENT_TYPE, kind), (header::CONTENT_DISPOSITION, name)];
    Ok((headers, Body::from_stream(lines)).into_response())
}

pub(crate) async fn searches(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Json<LogSearches>, Failure> {
    Ok(Json(state.logs()?.searches(&caller).await?))
}

pub(crate) async fn save_search(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(saved): JsonBody<SaveLogSearch>,
) -> Result<(StatusCode, Json<LogSearch>), Failure> {
    Ok((
        StatusCode::CREATED,
        Json(state.logs()?.save_search(&caller, saved).await?),
    ))
}

pub(crate) async fn change_search(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<i64>,
    JsonBody(saved): JsonBody<SaveLogSearch>,
) -> Result<Json<LogSearch>, Failure> {
    Ok(Json(state.logs()?.change_search(&caller, id, saved).await?))
}

pub(crate) async fn delete_search(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<i64>,
) -> Result<StatusCode, Failure> {
    state.logs()?.delete_search(&caller, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
