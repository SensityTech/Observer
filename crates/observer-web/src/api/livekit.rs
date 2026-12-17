//! The owner's LiveKit server, which carries the player views.

use axum::extract::State;
use axum::http::StatusCode;
use axum::{Extension, Json};
use observer_app::Caller;
use observer_domain::livekit::{LiveKitSettings, LiveKitSettingsRequest};

use crate::AppState;
use crate::error::Failure;
use crate::extract::JsonBody;

pub(crate) async fn settings(
    State(state): State<AppState>,
) -> Result<Json<Option<LiveKitSettings>>, Failure> {
    Ok(Json(state.livekit.settings().await?))
}

pub(crate) async fn change_settings(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<LiveKitSettingsRequest>,
) -> Result<Json<LiveKitSettings>, Failure> {
    Ok(Json(state.livekit.save_settings(&caller, request).await?))
}

pub(crate) async fn remove_settings(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<StatusCode, Failure> {
    state.livekit.remove_settings(&caller).await?;
    Ok(StatusCode::NO_CONTENT)
}
