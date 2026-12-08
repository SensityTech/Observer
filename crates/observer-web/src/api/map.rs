//! The live map: its settings, image and tiles for the panel, the owner's image from a host path, and
//! the settings' changes. The positions come over the websocket.

use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use observer_app::Caller;
use observer_domain::error::ErrorCode;
use observer_domain::map::{MapImage, MapImageRequest, MapSettings, MapTileQuery, MapView};
use tokio_util::io::ReaderStream;

use crate::error::Failure;
use crate::extract::{JsonBody, Params, QueryParams, Server};

pub(crate) async fn view(Server(state): Server) -> Result<Json<MapView>, Failure> {
    Ok(Json(state.map()?.view().await?))
}

/// The image, which the panel asks for under its version: kept by the browser, for this account
/// alone, until a new one comes.
pub(crate) async fn image(Server(state): Server) -> Result<Response, Failure> {
    let (path, kind) = state.map()?.image_file().await?;
    let file = tokio::fs::File::open(&path)
        .await
        .map_err(|_| Failure::from(ErrorCode::NoMapImage))?;
    let mut response = Body::from_stream(ReaderStream::new(file)).into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(kind.content_type()),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=31536000, immutable"),
    );
    Ok(response)
}

/// A tile of the image of the version asked, kept by the browser as the image is.
pub(crate) async fn tile(
    Server(state): Server,
    Params((zoom, x, y)): Params<(u8, u32, u32)>,
    QueryParams(query): QueryParams<MapTileQuery>,
) -> Result<Response, Failure> {
    let (path, content_type) = state.map()?.tile_file(&query.v, zoom, x, y)?;
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| Failure::from(ErrorCode::NotFound))?;
    let mut response = Body::from(bytes).into_response();
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=31536000, immutable"),
    );
    Ok(response)
}

pub(crate) async fn set_image(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<MapImageRequest>,
) -> Result<Json<MapImage>, Failure> {
    Ok(Json(state.map()?.set_image(&caller, &request.path).await?))
}

pub(crate) async fn remove_image(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
) -> Result<StatusCode, Failure> {
    state.map()?.remove_image(&caller).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn change_settings(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(settings): JsonBody<MapSettings>,
) -> Result<Json<MapSettings>, Failure> {
    let map = state.map()?;
    map.change_settings(&caller, settings).await?;
    Ok(Json(map.settings().await?))
}
