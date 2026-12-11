use axum::extract::State;
use axum::http::StatusCode;
use axum::{Extension, Json};
use observer_app::Caller;
use observer_domain::accounts::{
    AccountSession, LanguageRequest, PasswordChangeRequest, ReauthSettings, RecoveryCodes,
    TwoFactorChangeRequest, TwoFactorConfirmRequest, TwoFactorPasswordRequest, TwoFactorSettings,
    TwoFactorSetup, TwoFactorStatus,
};

use crate::AppState;
use crate::error::Failure;
use crate::extract::{Id, JsonBody};

pub(crate) async fn change_password(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<PasswordChangeRequest>,
) -> Result<StatusCode, Failure> {
    state
        .accounts
        .change_password(&caller, request.current, request.next)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn set_language(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<LanguageRequest>,
) -> Result<StatusCode, Failure> {
    state.accounts.set_language(&caller, request.language).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn sessions(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Json<Vec<AccountSession>>, Failure> {
    Ok(Json(state.accounts.sessions(&caller).await?))
}

pub(crate) async fn revoke_session(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Id(id): Id,
) -> Result<StatusCode, Failure> {
    state.accounts.revoke_session(&caller, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn two_factor(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Json<TwoFactorStatus>, Failure> {
    Ok(Json(state.accounts.two_factor_status(&caller).await?))
}

pub(crate) async fn start_two_factor(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<TwoFactorPasswordRequest>,
) -> Result<Json<TwoFactorSetup>, Failure> {
    Ok(Json(
        state.accounts.start_two_factor(&caller, request.password).await?,
    ))
}

pub(crate) async fn confirm_two_factor(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<TwoFactorConfirmRequest>,
) -> Result<Json<RecoveryCodes>, Failure> {
    Ok(Json(
        state.accounts.confirm_two_factor(&caller, &request.code).await?,
    ))
}

pub(crate) async fn recovery_codes(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<TwoFactorChangeRequest>,
) -> Result<Json<RecoveryCodes>, Failure> {
    Ok(Json(
        state
            .accounts
            .regenerate_recovery_codes(&caller, request.password, &request.code)
            .await?,
    ))
}

pub(crate) async fn disable_two_factor(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<TwoFactorChangeRequest>,
) -> Result<StatusCode, Failure> {
    state
        .accounts
        .disable_two_factor(&caller, request.password, &request.code)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn two_factor_settings(
    State(state): State<AppState>,
) -> Result<Json<TwoFactorSettings>, Failure> {
    Ok(Json(state.accounts.two_factor_settings().await?))
}

pub(crate) async fn change_two_factor_settings(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(settings): JsonBody<TwoFactorSettings>,
) -> Result<StatusCode, Failure> {
    state.accounts.set_two_factor_settings(&caller, settings).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn reauth_settings(State(state): State<AppState>) -> Json<ReauthSettings> {
    Json(state.accounts.reauth_settings())
}

pub(crate) async fn change_reauth_settings(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(settings): JsonBody<ReauthSettings>,
) -> Result<StatusCode, Failure> {
    state.accounts.set_reauth_settings(&caller, settings).await?;
    Ok(StatusCode::NO_CONTENT)
}
