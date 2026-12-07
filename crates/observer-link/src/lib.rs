//! The link between a hub and its nodes: each side's key, the pairing string, the hub's own
//! certificate, the handshake that proves both keys at every connection, and the frames that
//! follow. What the frames ask for and who may is `observer-app`'s and `observer-web`'s.

pub mod handshake;
pub mod keys;
pub mod pairing;
pub mod socket;
pub mod tls;
pub mod wire;

/// The websocket subprotocol both sides speak; another version is another name.
pub const PROTOCOL: &str = "observer.node.v1";
/// Where a node connects on the hub's port, to pair or to work.
pub const CONNECT_PATH: &str = "/api/nodes/connect";

#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("no randomness from the system: {0}")]
    Random(getrandom::Error),
    #[error("{0} holds no key")]
    BadKeyFile(String),
    #[error("certificate: {0}")]
    Certificate(String),
    #[error("TLS: {0}")]
    Tls(#[from] rustls::Error),
    #[error("websocket: {0}")]
    WebSocket(Box<tokio_tungstenite::tungstenite::Error>),
    #[error("{0}")]
    Address(String),
    #[error("the other side broke the protocol: {0}")]
    Protocol(String),
    #[error("the other side did not answer in time")]
    Timeout,
    #[error("the connection closed")]
    Closed,
}

impl From<tokio_tungstenite::tungstenite::Error> for LinkError {
    fn from(error: tokio_tungstenite::tungstenite::Error) -> Self {
        Self::WebSocket(Box::new(error))
    }
}

pub(crate) fn random<const N: usize>() -> Result<[u8; N], LinkError> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(LinkError::Random)?;
    Ok(bytes)
}

/// Unpadded base64url, the encoding of every key, nonce and signature on the wire.
pub fn encode(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

pub fn decode<const N: usize>(text: &str) -> Option<[u8; N]> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(text)
        .ok()?;
    bytes.try_into().ok()
}

pub fn decode_vec(text: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(text).ok()
}

/// Compares in time that does not depend on where the two differ.
pub fn same(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .fold(0, |difference, (a, b)| difference | (a ^ b))
            == 0
}

pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).into()
}

/// A short fingerprint to read aloud or compare by eye: the first 8 bytes of the SHA-256, in four
/// groups of four hex digits.
pub fn fingerprint(bytes: &[u8]) -> String {
    sha256(bytes)[..8]
        .chunks(2)
        .map(|pair| format!("{:02x}{:02x}", pair[0], pair[1]))
        .collect::<Vec<_>>()
        .join(" ")
}
