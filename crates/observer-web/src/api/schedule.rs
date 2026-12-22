//! The restart schedule. Every route answers the whole status, which the `server.schedule` topic
//! also carries.

use axum::{Extension, Json};
use observer_app::Caller;
use observer_domain::schedule::{DelayRequest, OneOffRequest, ScheduleChange, ScheduleStatus};

use crate::error::Failure;
use crate::extract::{JsonBody, Server};

/// The single restart's route as the table declares it, which a refused `SCHEDULE_MANAGE` is
/// audited as.
const ONCE_ROUTE: &str = "/servers/{server}/schedule/once";

pub(crate) async fn change(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(change): JsonBody<ScheduleChange>,
) -> Result<Json<ScheduleStatus>, Failure> {
    Ok(Json(state.schedule.change_settings(&caller, change).await?))
}

pub(crate) async fn skip(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
) -> Result<Json<ScheduleStatus>, Failure> {
    Ok(Json(state.schedule.skip(&caller).await?))
}

pub(crate) async fn restore(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
) -> Result<Json<ScheduleStatus>, Failure> {
    Ok(Json(state.schedule.restore(&caller).await?))
}

pub(crate) async fn delay(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(delay): JsonBody<DelayRequest>,
) -> Result<Json<ScheduleStatus>, Failure> {
    Ok(Json(state.schedule.delay(&caller, delay.minutes).await?))
}

pub(crate) async fn restart_once(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<OneOffRequest>,
) -> Result<Json<ScheduleStatus>, Failure> {
    let status = state
        .schedule
        .restart_once(
            &caller,
            request,
            "PUT",
            &crate::gate::audited(ONCE_ROUTE, &state.id),
        )
        .await?;
    Ok(Json(status))
}

pub(crate) async fn cancel_once(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
) -> Result<Json<ScheduleStatus>, Failure> {
    Ok(Json(state.schedule.cancel_once(&caller).await?))
}
