use axum::body::{Body, Bytes, to_bytes};
use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use futures_util::stream;
use observer_app::Caller;
use observer_app::nodes::{RelayBody, RelayRequest};
use observer_domain::access::node_server;
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::nodes::{
    NodeAdd, NodeAuditFilter, NodeAuditPage, NodeEntry, NodeLink, NodeList, NodePair, NodePairing,
    NodeSettings, valid_id,
};
use observer_link::wire::Who;

use crate::error::Failure;
use crate::extract::{JsonBody, Name, QueryParams};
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

pub(crate) async fn request_update(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Name(node): Name,
) -> Result<Json<NodeEntry>, Failure> {
    Ok(Json(state.hub()?.request_update(&caller, &node).await?))
}

/// The name the panel was reached by, which the gate already checked against the known hosts.
fn reached_as(headers: &axum::http::HeaderMap) -> Option<&str> {
    headers.get(header::HOST).and_then(|host| host.to_str().ok())
}

/// The hub's user, as the hub vouches for them to a node for one of its servers: what they hold
/// on that server here, and whether they entered their password again in the last ten minutes,
/// whatever this hub's owner chose for its own sessions: the node's owner chose nothing of it.
pub(crate) fn who(state: &AppState, caller: &Caller, node: &str, server: &str) -> Who {
    Who {
        id: caller.user_id,
        name: caller.username.clone(),
        owner: caller.is_owner,
        permissions: caller.access.on(Some(&node_server(node, server))),
        reauthenticated: state.accounts.require_recent_reauthentication(caller).is_ok(),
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
    // The node routes by this same path, which it refuses unless it names one server plainly.
    let Some(server) = path
        .strip_prefix("/servers/")
        .and_then(|rest| rest.split('/').next())
    else {
        return Err(ErrorCode::NotFound.into());
    };
    let who = who(&state, &caller, node, server);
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
            who,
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
        (
            header::CONTENT_TYPE,
            Some(relayed_type(answer.content_type.as_deref())),
        ),
        (header::CONTENT_DISPOSITION, attachment(answer.disposition)),
    ] {
        if let Some(value) = value.and_then(|value| HeaderValue::from_str(&value).ok()) {
            response.headers_mut().insert(name, value);
        }
    }
    Ok(response.into_response())
}

/// The types of what the API answers. A node's answer is served from the hub's own origin, so a
/// node that sent a page or a script would run it in the hub's panel: anything else is bytes.
const RELAYED_TYPES: &[&str] = &[
    "application/json",
    "application/octet-stream",
    "application/gzip",
    "application/zip",
    "text/csv",
    "text/plain",
    "image/png",
    "image/jpeg",
    "image/webp",
];

pub(crate) fn relayed_type(said: Option<&str>) -> String {
    let essence = said
        .and_then(|said| said.split(';').next())
        .map(|essence| essence.trim().to_ascii_lowercase());
    match essence {
        Some(essence) if RELAYED_TYPES.contains(&essence.as_str()) => said.unwrap_or_default().to_owned(),
        _ => "application/octet-stream".to_owned(),
    }
}

/// A download's name, never a body shown in place.
pub(crate) fn attachment(said: Option<String>) -> Option<String> {
    said.filter(|said| said.trim_start().to_ascii_lowercase().starts_with("attachment"))
}

fn pieces(body: RelayBody) -> impl futures_util::Stream<Item = Result<Bytes, observer_app::Error>> {
    stream::unfold(body, |mut body| async move {
        body.next().await.map(|piece| (piece.map(Bytes::from), body))
    })
}

pub(crate) async fn audit(
    State(state): State<AppState>,
    QueryParams(filter): QueryParams<NodeAuditFilter>,
) -> Result<Json<NodeAuditPage>, Failure> {
    Ok(Json(state.hub()?.audit(filter).await?))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_node_cannot_have_the_hub_serve_a_page_or_a_script() {
        for refused in [
            "text/html",
            "text/html; charset=utf-8",
            "application/javascript",
            "text/javascript",
            "image/svg+xml",
            "application/xhtml+xml",
            "",
        ] {
            assert_eq!(
                relayed_type(Some(refused)),
                "application/octet-stream",
                "{refused}"
            );
        }
        assert_eq!(relayed_type(None), "application/octet-stream");
        assert_eq!(relayed_type(Some("application/json")), "application/json");
        assert_eq!(
            relayed_type(Some("text/csv; charset=utf-8")),
            "text/csv; charset=utf-8"
        );
        assert_eq!(attachment(Some("inline".to_owned())), None);
        assert_eq!(
            attachment(Some("attachment; filename=\"x.csv\"".to_owned())).as_deref(),
            Some("attachment; filename=\"x.csv\"")
        );
    }
}
