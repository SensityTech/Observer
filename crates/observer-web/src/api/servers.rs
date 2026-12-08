use axum::body::Body;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use observer_app::Caller;
use observer_domain::convars::{CATALOG_JSON, CfgConvars};
use observer_domain::error::ErrorCode;
use observer_domain::features::Feature;
use observer_domain::findings::ConsoleFindings;
use observer_domain::launch::{LaunchChange, StoredLaunch};
use observer_domain::server::ServerState;
use observer_domain::server::{CommandAck, ConsoleCommand, ConsoleWords, LogFile, StartWarnings};
use observer_domain::server_data::{
    CfgCheck, CfgReport, CfgText, CfgTextQuery, Discovery, FileListing, FilesQuery, FolderCheck,
    FolderListing, FolderQuery, FolderReport, LicenceKeyChange, NewServer, NewServerCheck, NewServerReport,
    Prerequisites,
};
use observer_domain::servers::{ServerAdd, ServerEntry, ServerList, ServerOrder, ServerRename};
use tokio_util::io::ReaderStream;

use crate::AppState;
use crate::error::Failure;
use crate::extract::{JsonBody, Name, Server};

/// The console route as the table declares it, which a refused `SERVER_CONTROL` is audited as.
const CONSOLE_ROUTE: &str = "/servers/{server}/console";

/// The servers the caller holds anything on, with what they hold there.
pub(crate) async fn list(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Json<ServerList>, Failure> {
    let mut list = state.servers.list(state.features.runs(Feature::Servers)).await?;
    for entry in &mut list.servers {
        entry.permissions = caller.access.on(Some(&entry.id));
        entry.state = state
            .server(&entry.id)
            .map(|server| server.supervision.status().borrow().state);
    }
    list.servers.retain(|entry| !entry.permissions.is_empty());
    list.hub = state.hub().is_ok();
    Ok(Json(list))
}

pub(crate) async fn add(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(new): JsonBody<ServerAdd>,
) -> Result<(StatusCode, Json<ServerEntry>), Failure> {
    Ok((StatusCode::CREATED, Json(state.servers.add(&caller, new).await?)))
}

pub(crate) async fn rename(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Name(id): Name,
    JsonBody(rename): JsonBody<ServerRename>,
) -> Result<StatusCode, Failure> {
    state.servers.rename(&caller, &id, rename).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// A server whose FXServer runs keeps running: its players are not dropped by a removal.
pub(crate) async fn remove(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Name(id): Name,
) -> Result<StatusCode, Failure> {
    if let Some(server) = state.server(&id) {
        let running = server.supervision.status().borrow().state;
        if !matches!(running, ServerState::Stopped | ServerState::CrashLoop) {
            return Err(ErrorCode::ServerRunning.into());
        }
    }
    state.servers.remove(&caller, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn reorder(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(order): JsonBody<ServerOrder>,
) -> Result<StatusCode, Failure> {
    state.servers.reorder(&caller, order).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Null until the owner first saves them.
pub(crate) async fn launch_settings(Server(state): Server) -> Result<Json<Option<StoredLaunch>>, Failure> {
    Ok(Json(state.servers.launch_settings(&state.id).await?))
}

pub(crate) async fn change_launch_settings(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(change): JsonBody<LaunchChange>,
) -> Result<Json<StoredLaunch>, Failure> {
    let saved = state
        .servers
        .change_launch_settings(&caller, &state.id, change.settings, change.version)
        .await?;
    Ok(Json(saved))
}

/// What the saved launch's cfg sets; null until the launch settings are saved.
pub(crate) async fn cfg_convars(Server(state): Server) -> Result<Json<Option<CfgConvars>>, Failure> {
    Ok(Json(state.supervision.cfg_convars().await?))
}

/// The catalog this build carries, as the generator wrote it.
pub(crate) async fn convar_catalog() -> Response {
    ([(header::CONTENT_TYPE, "application/json")], CATALOG_JSON).into_response()
}

/// A refused folder is what the report says, not a failed request. A path never goes in a URL, so
/// the checks are posted; they change nothing.
pub(crate) async fn check_folder(
    Server(state): Server,
    JsonBody(check): JsonBody<FolderCheck>,
) -> Result<Json<FolderReport>, Failure> {
    Ok(Json(state.supervision.check_folder(check).await?))
}

pub(crate) async fn check_cfg(
    Server(state): Server,
    JsonBody(check): JsonBody<CfgCheck>,
) -> Result<Json<CfgReport>, Failure> {
    Ok(Json(state.supervision.check_cfg(check).await?))
}

pub(crate) async fn set_licence_key(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(change): JsonBody<LicenceKeyChange>,
) -> Result<Json<CfgReport>, Failure> {
    Ok(Json(state.supervision.set_licence_key(&caller, change).await?))
}

pub(crate) async fn list_folders(
    Server(state): Server,
    JsonBody(query): JsonBody<FolderQuery>,
) -> Result<Json<FolderListing>, Failure> {
    Ok(Json(state.supervision.list_folders(query).await?))
}

pub(crate) async fn list_files(
    Server(state): Server,
    JsonBody(query): JsonBody<FilesQuery>,
) -> Result<Json<FileListing>, Failure> {
    Ok(Json(state.supervision.list_files(query).await?))
}

pub(crate) async fn cfg_text(
    Server(state): Server,
    JsonBody(query): JsonBody<CfgTextQuery>,
) -> Result<Json<CfgText>, Failure> {
    Ok(Json(state.supervision.cfg_text(query).await?))
}

pub(crate) async fn prerequisites(Server(state): Server) -> Result<Json<Prerequisites>, Failure> {
    Ok(Json(state.supervision.prerequisites().await?))
}

/// The search takes a few seconds: the panel asks for it once and when the owner asks again.
pub(crate) async fn discover(Server(state): Server) -> Result<Json<Discovery>, Failure> {
    Ok(Json(state.supervision.discover().await?))
}

/// Whether Observer can write a new server in a folder. It changes nothing.
pub(crate) async fn check_new_server(
    Server(state): Server,
    JsonBody(check): JsonBody<NewServerCheck>,
) -> Result<Json<NewServerReport>, Failure> {
    Ok(Json(state.supervision.check_new_server(check).await?))
}

/// Writes a new server in an empty folder, and answers that folder's check.
pub(crate) async fn create_server(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(server): JsonBody<NewServer>,
) -> Result<Json<FolderReport>, Failure> {
    Ok(Json(state.supervision.create_server(&caller, server).await?))
}

/// The setup's save checks the folder and its cfg again before it stores the settings.
pub(crate) async fn save_setup(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(change): JsonBody<LaunchChange>,
) -> Result<Json<StoredLaunch>, Failure> {
    Ok(Json(state.supervision.save_setup(&caller, change).await?))
}

/// Start, stop and restart answer once the supervisor took the request on; the `server.status`
/// topic follows what FXServer does next.
pub(crate) async fn start(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
) -> Result<StatusCode, Failure> {
    state.supervision.start_server(&caller).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What FXServer warned about as it last started its resources, which the tools list.
pub(crate) async fn start_warnings(Server(state): Server) -> Json<StartWarnings> {
    Json(state.supervision.start_warnings())
}

/// Gives the start under way more time before Observer takes it for stuck.
pub(crate) async fn extend_start(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
) -> Result<StatusCode, Failure> {
    state.supervision.extend_start(&caller).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn stop(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
) -> Result<StatusCode, Failure> {
    state.supervision.stop_server(&caller).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Has the stop under way go on without the resources that still hold it.
pub(crate) async fn stop_now(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
) -> Result<StatusCode, Failure> {
    state.supervision.stop_now(&caller).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn restart(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
) -> Result<StatusCode, Failure> {
    state.supervision.restart_server(&caller).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn command(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(command): JsonBody<ConsoleCommand>,
) -> Result<Json<CommandAck>, Failure> {
    let ack = state
        .supervision
        .command(
            &caller,
            &command.line,
            "POST",
            &crate::gate::audited(CONSOLE_ROUTE, &state.id),
        )
        .await?;
    Ok(Json(ack))
}

pub(crate) async fn log_files(Server(state): Server) -> Result<Json<Vec<LogFile>>, Failure> {
    Ok(Json(state.supervision.log_files().await?))
}

/// Streams one file of the list, read as the client takes it.
pub(crate) async fn download_log(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Name(name): Name,
) -> Result<Response, Failure> {
    let (file, opened) = state.supervision.open_log(&caller, &name).await?;
    // A name Observer gave the file, `console-<date>[.<n>].log`: nothing in it to escape.
    let headers = [
        (header::CONTENT_TYPE, "text/plain; charset=utf-8".to_owned()),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{}\"", file.name),
        ),
    ];
    Ok((headers, Body::from_stream(ReaderStream::new(opened))).into_response())
}

/// What the console of the latest start showed that points at a fault.
pub(crate) async fn console_words(Server(state): Server) -> Result<Json<ConsoleWords>, Failure> {
    Ok(Json(state.supervision.console_words().await?))
}

pub(crate) async fn console_findings(Server(state): Server) -> Json<ConsoleFindings> {
    Json(state.supervision.console_findings())
}
