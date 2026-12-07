use axum::body::{Body, Bytes, to_bytes};
use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use futures_util::stream;
use observer_app::Caller;
use observer_app::nodes::{RelayBody, RelayRequest};
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::nodes::{NodeAdd, NodeLink, NodeList, NodePair, NodePairing, NodeSettings, valid_id};
use observer_link::wire::Who;

use crate::error::Failure;
use crate::extract::{JsonBody, Name};
use crate::{AppState, MAX_BODY_BYTES, MAX_UPLOAD_BYTES, is_upload};

pub(crate) async fn list(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Json<NodeList>, Failure> {
    Ok(Json(state.hub()?.list(&caller).await?))
}

pub(crate) async fn add(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    headers: axum::http::HeaderMap,
    JsonBody(new): JsonBody<NodeAdd>,
) -> Result<(StatusCode, Json<NodePairing>), Failure> {
    let pairing = state.hub()?.add(&caller, new, reached_as(&headers)).await?;
    Ok((StatusCode::CREATED, Json(pairing)))
}

pub(crate) async fn renew(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    headers: axum::http::HeaderMap,
    Name(node): Name,
) -> Result<Json<NodePairing>, Failure> {
    Ok(Json(
        state.hub()?.renew(&caller, &node, reached_as(&headers)).await?,
    ))
}

pub(crate) async fn remove(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Name(node): Name,
) -> Result<StatusCode, Failure> {
    state.hub()?.remove(&caller, &node).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The name the panel was reached by, which the gate already checked against the known hosts.
fn reached_as(headers: &axum::http::HeaderMap) -> Option<&str> {
    headers.get(header::HOST).and_then(|host| host.to_str().ok())
}

/// The hub's user, as the hub vouches for them to its nodes: what they hold everywhere here, and
/// whether they entered their password again lately.
pub(crate) fn who(state: &AppState, caller: &Caller) -> Who {
    Who {
        id: caller.user_id,
        name: caller.username.clone(),
        owner: caller.is_owner,
        permissions: caller.access.on(None),
        reauthenticated: state.accounts.require_reauthentication(caller).is_ok(),
    }
}

/// `/api/nodes/{node}/servers/{server}/…`: the node answers as its own API would.
pub(crate) async fn relay(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    request: Request,
) -> Result<Response, Failure> {
    let hub = state.hub()?.clone();
    let (parts, body) = request.into_parts();
    let full = parts.uri.path();
    // Under the API's nest, the path comes without `/api`.
    let Some((node, path)) = full
        .strip_prefix("/api")
        .unwrap_or(full)
        .strip_prefix("/nodes/")
        .and_then(|rest| rest.split_once('/'))
        .map(|(node, rest)| (node, format!("/{rest}")))
    else {
        return Err(ErrorCode::NotFound.into());
    };
    if !valid_id(node) {
        return Err(ErrorCode::NodeNotFound.into());
    }
    let limit = if is_upload(full) {
        MAX_UPLOAD_BYTES
    } else {
        MAX_BODY_BYTES
    };
    let body = to_bytes(body, limit).await.map_err(|_| {
        Failure::from(observer_app::Error::from(
            ApiError::new(ErrorCode::NodeRelayTooLarge).with("max", limit),
        ))
    })?;
    let content_type = parts
        .headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let answer = hub
        .relay(
            node,
            who(&state, &caller),
            RelayRequest {
                method: parts.method.to_string(),
                path,
                query: parts.uri.query().map(str::to_owned),
                content_type,
                body: body.to_vec(),
            },
        )
        .await?;
    let mut body = answer.body;
    // A body that came whole goes with its length; a longer one in pieces as the node sends them.
    let body = match body.whole() {
        Some(whole) => Body::from(whole),
        None => Body::from_stream(pieces(body)),
    };
    let mut response = Response::new(body);
    *response.status_mut() = StatusCode::from_u16(answer.status).unwrap_or(StatusCode::BAD_GATEWAY);
    for (name, value) in [
        (header::CONTENT_TYPE, answer.content_type),
        (header::CONTENT_DISPOSITION, answer.disposition),
    ] {
        if let Some(value) = value.and_then(|value| HeaderValue::from_str(&value).ok()) {
            response.headers_mut().insert(name, value);
        }
    }
    Ok(response.into_response())
}

fn pieces(body: RelayBody) -> impl futures_util::Stream<Item = Result<Bytes, observer_app::Error>> {
    stream::unfold(body, |mut body| async move {
        body.next().await.map(|piece| (piece.map(Bytes::from), body))
    })
}

pub(crate) async fn link(State(state): State<AppState>) -> Result<Json<NodeLink>, Failure> {
    Ok(Json(state.node()?.view().await?))
}

pub(crate) async fn pair(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(pair): JsonBody<NodePair>,
) -> Result<Json<NodeLink>, Failure> {
    Ok(Json(state.node()?.pair(Some(&caller), pair).await?))
}

pub(crate) async fn unpair(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Json<NodeLink>, Failure> {
    Ok(Json(state.node()?.unpair(Some(&caller)).await?))
}

pub(crate) async fn change_settings(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    JsonBody(settings): JsonBody<NodeSettings>,
) -> Result<Json<NodeLink>, Failure> {
    Ok(Json(state.node()?.change_settings(&caller, settings).await?))
}
