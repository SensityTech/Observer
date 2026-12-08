//! Observers on several hosts in one panel. A **hub** shows the servers of its **nodes**: each node
//! pairs once with a string the hub shows, then opens the link itself at every start, proves its
//! key and runs what the hub's users ask within what its owner allows. The hub keeps the last of
//! what each node said and a copy of its audit log.

mod hub;
mod node;
#[cfg(test)]
mod tests;

pub use hub::{Hub, HubSetup, RelayBody, RelayRequest, RelayResponse, Subscription};
pub use node::{HubUpdate, Node, NodeSetup, Opened};

use observer_domain::error::{ApiError, ErrorCode};
use observer_link::LinkError;

/// The hub's own files under the data folder: its key and its certificate.
const HUB_FOLDER: &str = "hub";
const HUB_KEY_FILE: &str = "hub-key";
/// The node's key, under the data folder.
const NODE_FOLDER: &str = "node";
const NODE_KEY_FILE: &str = "node-key";

/// Why the hub could not be reached, as the panel shows it: never a key or a code.
fn unreachable(error: &LinkError) -> crate::Error {
    let reason = match error {
        LinkError::Timeout => "timeout".to_owned(),
        LinkError::Closed => "closed".to_owned(),
        LinkError::Io(error) => error.kind().to_string(),
        LinkError::Tls(_) => "tls".to_owned(),
        LinkError::WebSocket(_) => "websocket".to_owned(),
        LinkError::Protocol(_) => "protocol".to_owned(),
        LinkError::Address(_) => "address".to_owned(),
        LinkError::Random(_) | LinkError::BadKeyFile(_) | LinkError::Certificate(_) => "local".to_owned(),
    };
    ApiError::new(ErrorCode::HubUnreachable)
        .with("reason", reason)
        .into()
}

/// A pinned certificate that did not match, which TLS reports as an invalid certificate.
fn wrong_certificate(error: &LinkError) -> bool {
    match error {
        LinkError::Tls(rustls::Error::InvalidCertificate(_)) => true,
        LinkError::Io(error) => error
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<rustls::Error>())
            .is_some_and(|error| matches!(error, rustls::Error::InvalidCertificate(_))),
        _ => false,
    }
}
