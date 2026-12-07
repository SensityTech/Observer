//! The websocket under the link: opened by the node, over TLS unless it reaches a loopback
//! address, and accepted by the hub on its own port. Frames are JSON text, capped in size.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use rustls::ServerConfig;
use rustls::pki_types::ServerName;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::{TlsAcceptor, TlsConnector};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::handshake::client::generate_key;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request as UpgradeRequest, Response};
use tokio_tungstenite::tungstenite::http::{self, HeaderValue, StatusCode};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::{Message, Utf8Bytes};

use crate::pairing::HubUrl;
use crate::wire::Frame;
use crate::{CONNECT_PATH, LinkError, PROTOCOL, tls};

/// A piece of a body, its base64 and its frame fit with room to spare.
pub const MAX_FRAME_BYTES: usize = 2 * 1024 * 1024;
/// The TCP connection, TLS and the websocket's upgrade, together.
const OPEN_LIMIT: Duration = Duration::from_secs(15);

pub trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

type Stream = WebSocketStream<Box<dyn Io>>;

fn config() -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(MAX_FRAME_BYTES))
        .max_frame_size(Some(MAX_FRAME_BYTES))
}

/// One connection between a node and its hub, during its handshake.
pub struct Socket {
    stream: Stream,
    pub peer: SocketAddr,
}

impl Socket {
    pub async fn send<T: Serialize>(&mut self, message: &T) -> Result<(), LinkError> {
        let text = serde_json::to_string(message).map_err(|error| LinkError::Protocol(error.to_string()))?;
        self.stream.send(Message::Text(Utf8Bytes::from(text))).await?;
        Ok(())
    }

    /// The next frame, within `limit`.
    pub async fn receive<T: DeserializeOwned>(&mut self, limit: Duration) -> Result<T, LinkError> {
        let text = timeout(limit, next_text(&mut self.stream))
            .await
            .map_err(|_| LinkError::Timeout)??;
        serde_json::from_str(&text).map_err(|error| unreadable(&error))
    }

    /// Closes with a reason the other side can log.
    pub async fn close(mut self) {
        let _ = timeout(Duration::from_secs(2), self.stream.close(None)).await;
    }

    /// Once the handshake is through: numbered frames, written by one task while another reads,
    /// so that neither side ever waits on the other to write.
    pub fn numbered<In: DeserializeOwned, Out: Serialize>(self) -> (Sender<Out>, Receiver<In>) {
        let (sink, stream) = self.stream.split();
        (
            Sender {
                sink,
                seq: 0,
                _out: std::marker::PhantomData,
            },
            Receiver {
                stream,
                seq: 0,
                _in: std::marker::PhantomData,
            },
        )
    }
}

pub struct Sender<T> {
    sink: SplitSink<Stream, Message>,
    seq: u64,
    _out: std::marker::PhantomData<fn(T)>,
}

impl<T: Serialize> Sender<T> {
    pub async fn send(&mut self, message: T) -> Result<(), LinkError> {
        self.seq += 1;
        let frame = Frame {
            seq: self.seq,
            message,
        };
        let text = serde_json::to_string(&frame).map_err(|error| LinkError::Protocol(error.to_string()))?;
        self.sink.send(Message::Text(Utf8Bytes::from(text))).await?;
        Ok(())
    }

    pub async fn ping(&mut self) -> Result<(), LinkError> {
        self.sink.send(Message::Ping(Vec::new().into())).await?;
        Ok(())
    }

    pub async fn close(mut self) {
        let _ = timeout(Duration::from_secs(2), self.sink.close()).await;
    }
}

pub struct Receiver<T> {
    stream: SplitStream<Stream>,
    seq: u64,
    _in: std::marker::PhantomData<fn() -> T>,
}

impl<T: DeserializeOwned> Receiver<T> {
    /// The next frame, refused unless it is numbered right after the one before; `None` for a
    /// ping or a pong, which says the other side is still there.
    pub async fn next(&mut self) -> Result<Option<T>, LinkError> {
        let text = match self.stream.next().await {
            Some(Ok(Message::Text(text))) => text,
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => return Ok(None),
            Some(Ok(Message::Binary(_) | Message::Frame(_))) => {
                return Err(LinkError::Protocol("a frame that is not text".to_owned()));
            }
            Some(Ok(Message::Close(_))) | None => return Err(LinkError::Closed),
            Some(Err(error)) => return Err(error.into()),
        };
        let frame: Frame<T> = serde_json::from_str(text.as_str()).map_err(|error| unreadable(&error))?;
        if frame.seq != self.seq + 1 {
            return Err(LinkError::Protocol(format!(
                "frame {} after frame {}",
                frame.seq, self.seq
            )));
        }
        self.seq = frame.seq;
        Ok(Some(frame.message))
    }
}

/// A frame that does not read: where, never what, since a frame may carry a request's body.
fn unreadable(error: &serde_json::Error) -> LinkError {
    LinkError::Protocol(format!(
        "an unreadable frame, at line {} column {}",
        error.line(),
        error.column()
    ))
}

/// The next text frame; pings and pongs are answered and skipped, anything else ends the link.
async fn next_text<S>(stream: &mut S) -> Result<String, LinkError>
where
    S: futures_util::Stream<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    loop {
        match stream.next().await {
            Some(Ok(Message::Text(text))) => return Ok(text.as_str().to_owned()),
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
            Some(Ok(Message::Binary(_) | Message::Frame(_))) => {
                return Err(LinkError::Protocol("a frame that is not text".to_owned()));
            }
            Some(Ok(Message::Close(_))) | None => return Err(LinkError::Closed),
            Some(Err(error)) => return Err(error.into()),
        }
    }
}

/// Opens the link to the hub at `url`. Over `wss://`, the hub's certificate must hash to `pinned`
/// when the pairing string gave one; otherwise the system's authorities check it.
pub async fn connect(url: &HubUrl, pinned: Option<[u8; 32]>) -> Result<Socket, LinkError> {
    timeout(OPEN_LIMIT, open(url, pinned))
        .await
        .map_err(|_| LinkError::Timeout)?
}

async fn open(url: &HubUrl, pinned: Option<[u8; 32]>) -> Result<Socket, LinkError> {
    let tcp = TcpStream::connect((url.host.as_str(), url.port)).await?;
    let peer = tcp.peer_addr()?;
    tcp.set_nodelay(true)?;
    let io: Box<dyn Io> = if url.secure {
        let name = ServerName::try_from(url.host.clone())
            .map_err(|_| LinkError::Address(format!("`{}` is not a host name", url.host)))?;
        let connector = TlsConnector::from(tls::client_config(pinned)?);
        Box::new(connector.connect(name, tcp).await?)
    } else if url.loopback() {
        Box::new(tcp)
    } else {
        return Err(LinkError::Address(
            "plain websockets reach loopback only".to_owned(),
        ));
    };
    let request = http::Request::builder()
        .uri(url.connect())
        .header("Host", authority(url))
        .header("Connection", "Upgrade")
        .header("Upgrade", "websocket")
        .header("Sec-WebSocket-Version", "13")
        .header("Sec-WebSocket-Key", generate_key())
        .header("Sec-WebSocket-Protocol", PROTOCOL)
        .body(())
        .map_err(|error| LinkError::Address(error.to_string()))?;
    let (stream, response) = tokio_tungstenite::client_async_with_config(request, io, Some(config())).await?;
    if response
        .headers()
        .get("Sec-WebSocket-Protocol")
        .is_none_or(|protocol| protocol.as_bytes() != PROTOCOL.as_bytes())
    {
        return Err(LinkError::Protocol(
            "the hub does not speak this link's protocol".to_owned(),
        ));
    }
    Ok(Socket { stream, peer })
}

fn authority(url: &HubUrl) -> String {
    if url.host.contains(':') {
        format!("[{}]:{}", url.host, url.port)
    } else {
        format!("{}:{}", url.host, url.port)
    }
}

/// Takes the nodes' connections on the hub's port: TLS with the hub's certificate, or plain on a
/// loopback address alone.
#[derive(Clone)]
pub struct Acceptor {
    tls: Option<TlsAcceptor>,
}

impl Acceptor {
    pub fn new(tls: Option<Arc<ServerConfig>>) -> Self {
        Self {
            tls: tls.map(TlsAcceptor::from),
        }
    }

    pub async fn accept(&self, tcp: TcpStream) -> Result<Socket, LinkError> {
        timeout(OPEN_LIMIT, self.upgrade(tcp))
            .await
            .map_err(|_| LinkError::Timeout)?
    }

    async fn upgrade(&self, tcp: TcpStream) -> Result<Socket, LinkError> {
        let peer = tcp.peer_addr()?;
        tcp.set_nodelay(true)?;
        let io: Box<dyn Io> = match &self.tls {
            Some(acceptor) => Box::new(acceptor.accept(tcp).await?),
            None if peer.ip().is_loopback() => Box::new(tcp),
            None => {
                return Err(LinkError::Address(
                    "plain websockets from loopback only".to_owned(),
                ));
            }
        };
        let stream =
            tokio_tungstenite::accept_hdr_async_with_config(io, check_upgrade, Some(config())).await?;
        Ok(Socket { stream, peer })
    }
}

/// Only the connect path, and only with this link's protocol.
#[expect(clippy::result_large_err, reason = "the callback's type is tungstenite's")]
fn check_upgrade(request: &UpgradeRequest, mut response: Response) -> Result<Response, ErrorResponse> {
    let speaks = request
        .headers()
        .get_all("Sec-WebSocket-Protocol")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|protocol| protocol.trim() == PROTOCOL);
    if request.uri().path() != CONNECT_PATH || !speaks {
        let mut refusal = ErrorResponse::new(None);
        *refusal.status_mut() = StatusCode::NOT_FOUND;
        return Err(refusal);
    }
    response
        .headers_mut()
        .insert("Sec-WebSocket-Protocol", HeaderValue::from_static(PROTOCOL));
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_that_does_not_read_is_never_quoted() {
        let error =
            serde_json::from_str::<Frame<u64>>(r#"{"seq":1,"message":"the body of a request"}"#).unwrap_err();

        let said = unreadable(&error).to_string();

        assert!(!said.contains("body of a request"), "{said}");
        assert!(said.contains("column"), "{said}");
    }
}
