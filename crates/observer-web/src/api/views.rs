//! The player views: those under way, and a view's socket. The socket sends where the view stands
//! as JSON text and the records the player's game uploaded as binary frames, as the game wrote
//! them; the panel sends nothing but pongs.

use std::ops::ControlFlow;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::State;
use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::extract::ws::{CloseFrame, Message, Utf8Bytes, WebSocket, WebSocketUpgrade};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use observer_app::{Caller, ViewPacket, Viewer};
use observer_domain::error::ErrorCode;
use observer_domain::features::Feature;
use observer_domain::live::CLOSE_SESSION_ENDED;
use observer_domain::permissions::Permissions;
use observer_domain::views::{PROTOCOL, PlayerViewEnd, PlayerViewMessage, PlayerViews, PlayerViewsStatus};
use tokio::sync::broadcast::error::RecvError;
use tokio::time::{Instant, interval_at, timeout};
use tracing::error;

use crate::error::Failure;
use crate::extract::{Id, Server};
use crate::live::Place;
use crate::{AppState, Scope};

const PING_EVERY: Duration = Duration::from_secs(20);
/// A write that takes longer means the viewer stopped reading.
const WRITE_LIMIT: Duration = Duration::from_secs(10);
/// The panel sends nothing of its own: a pong at most.
const MAX_MESSAGE_BYTES: usize = 1024;
const CLOSE_NORMAL: u16 = 1000;
const CLOSE_GOING_AWAY: u16 = 1001;
const CLOSE_INTERNAL_ERROR: u16 = 1011;

pub(crate) async fn list(Server(state): Server) -> Json<PlayerViews> {
    Json(state.views.list())
}

/// `GET /api/servers/default/views/status`, which answers while the views are off.
pub(crate) async fn status(Server(state): Server) -> Json<PlayerViewsStatus> {
    Json(PlayerViewsStatus {
        running: state.features.runs(Feature::Views),
    })
}

/// `GET /api/servers/default/views/{id}`, once its gate has spent the ticket and checked the
/// permission: the view of the player under that server id.
pub(crate) async fn watch(
    State(state): State<AppState>,
    Server(server): Server,
    Extension(caller): Extension<Caller>,
    Id(net_id): Id,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    let Ok(upgrade) = upgrade else {
        return Failure::from(ErrorCode::InvalidRequest).into_response();
    };
    let Ok(net_id) = u32::try_from(net_id) else {
        return Failure::from(ErrorCode::NotFound).into_response();
    };
    if !upgrade
        .requested_protocols()
        .any(|protocol| protocol.as_bytes() == PROTOCOL.as_bytes())
    {
        return Failure::from(ErrorCode::InvalidRequest).into_response();
    }
    let Some(place) = state.live.place(caller.session_id) else {
        return Failure::from(ErrorCode::TooManySockets).into_response();
    };
    let live = state.live.clone();
    upgrade
        .protocols([PROTOCOL])
        .max_message_size(MAX_MESSAGE_BYTES)
        .max_frame_size(MAX_MESSAGE_BYTES)
        .on_upgrade(move |socket| live.track(serve(socket, state, server, caller, net_id, place)))
}

async fn serve(
    mut socket: WebSocket,
    state: AppState,
    server: Arc<Scope>,
    caller: Caller,
    net_id: u32,
    _place: Place,
) {
    let code = match server.views.watch(&caller, net_id).await {
        Ok(mut viewer) => run(&mut socket, &state, caller, &mut viewer).await,
        Err(error) => {
            let refused = PlayerViewMessage::Refused {
                error: Failure::from(error).told(),
            };
            send(&mut socket, ViewPacket::Message(refused))
                .await
                .map(|()| CLOSE_NORMAL)
        }
    };
    if let Some(code) = code {
        let close = Message::Close(Some(CloseFrame {
            code,
            reason: Utf8Bytes::default(),
        }));
        let _ = timeout(WRITE_LIMIT, socket.send(close)).await;
    }
}

/// Sends the view until it ends, the viewer leaves, or their session may no longer watch. Answers
/// the close code, or `None` when the viewer is gone or too slow for one.
async fn run(
    socket: &mut WebSocket,
    state: &AppState,
    mut caller: Caller,
    viewer: &mut Viewer,
) -> Option<u16> {
    let mut first = vec![ViewPacket::Message(viewer.hello.clone())];
    first.append(&mut viewer.backlog);
    for packet in first {
        send(socket, packet).await?;
    }
    let stop = state.live.stopping();
    let mut sessions = state.accounts.session_changes();
    let mut ping = interval_at(Instant::now() + PING_EVERY, PING_EVERY);
    // A viewer who fell behind lost frames that the next ones need: it waits for a key frame.
    let mut skipping = false;
    loop {
        tokio::select! {
            () = stop.cancelled() => return Some(CLOSE_GOING_AWAY),
            packet = viewer.feed.recv() => match packet {
                Ok(packet) => {
                    if skipping && packet.is_frame() {
                        continue;
                    }
                    if packet.is_key_frame() {
                        skipping = false;
                    }
                    let ended = matches!(packet, ViewPacket::Message(PlayerViewMessage::Ended { .. }));
                    send(socket, packet).await?;
                    if ended {
                        return Some(CLOSE_NORMAL);
                    }
                }
                Err(RecvError::Lagged(_)) => skipping = true,
                Err(RecvError::Closed) => return Some(CLOSE_NORMAL),
            },
            frame = socket.recv() => match frame {
                Some(Ok(Message::Close(_)) | Err(_)) | None => return None,
                Some(Ok(_)) => {}
            },
            Ok(()) = sessions.changed() => {
                if let ControlFlow::Break(code) = recheck(socket, state, &mut caller, viewer).await {
                    return code;
                }
            }
            _ = ping.tick() => {
                timeout(WRITE_LIMIT, socket.send(Message::Ping(Bytes::new()))).await.ok()?.ok()?;
                // `observer user` ends sessions from a process of its own, which no change announces.
                if let ControlFlow::Break(code) = recheck(socket, state, &mut caller, viewer).await {
                    return code;
                }
            }
        }
    }
}

/// Goes on while the viewer's session may still watch, and keeps `caller` as it now stands. Breaks
/// with the close code once it may not, or `None` when the viewer is gone or too slow for one.
async fn recheck(
    socket: &mut WebSocket,
    state: &AppState,
    caller: &mut Caller,
    viewer: &Viewer,
) -> ControlFlow<Option<u16>> {
    match state.accounts.recheck(caller).await {
        Ok(Some(current)) if current.permissions.contains(Permissions::PLAYERS_WATCH) => {
            *caller = current;
            ControlFlow::Continue(())
        }
        Ok(Some(_)) => {
            viewer.forbid();
            let ended = PlayerViewMessage::Ended {
                reason: PlayerViewEnd::Forbidden,
            };
            ControlFlow::Break(
                send(socket, ViewPacket::Message(ended))
                    .await
                    .map(|()| CLOSE_NORMAL),
            )
        }
        Ok(None) => {
            viewer.forbid();
            ControlFlow::Break(Some(CLOSE_SESSION_ENDED))
        }
        Err(failure) => {
            error!(error = %failure, "a player view's socket could not recheck its session");
            ControlFlow::Break(Some(CLOSE_INTERNAL_ERROR))
        }
    }
}

async fn send(socket: &mut WebSocket, packet: ViewPacket) -> Option<()> {
    let message = match packet {
        ViewPacket::Record(bytes) => Message::Binary(bytes),
        ViewPacket::Message(message) => Message::Text(
            serde_json::to_string(&message)
                .expect("view messages have string keys only")
                .into(),
        ),
    };
    timeout(WRITE_LIMIT, socket.send(message)).await.ok()?.ok()
}
