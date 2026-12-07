//! The pairing string a hub shows once, which the node's owner pastes into the node: where the
//! hub is, the node's id there, a code good for one use, and what the hub will prove itself with.

use serde::{Deserialize, Serialize};

use crate::keys::PublicKey;
use crate::{decode, decode_vec, encode};

pub const PREFIX: &str = "observer-pair:1:";
/// Far more than an address, an id, a code and two hashes take.
const MAX_CHARS: usize = 2048;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Fields {
    url: String,
    node: String,
    code: String,
    hub_key: String,
    certificate: Option<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Pairing {
    pub url: HubUrl,
    pub node: String,
    pub code: [u8; 32],
    pub hub_key: PublicKey,
    /// The SHA-256 of the certificate the hub serves on its own port; `None` when it is checked
    /// against public authorities instead, or for plain `ws://` on loopback.
    pub certificate: Option<[u8; 32]>,
}

/// The code is the string's secret: it never shows in a log.
impl std::fmt::Debug for Pairing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pairing")
            .field("url", &self.url)
            .field("node", &self.node)
            .field("hub_key", &self.hub_key)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a pairing string")]
pub struct InvalidPairing;

impl Pairing {
    pub fn encode(&self) -> String {
        let fields = Fields {
            url: self.url.to_string(),
            node: self.node.clone(),
            code: encode(&self.code),
            hub_key: self.hub_key.encoded(),
            certificate: self.certificate.map(|hash| encode(&hash)),
        };
        let json = serde_json::to_vec(&fields).expect("the fields are strings");
        format!("{PREFIX}{}", encode(&json))
    }

    /// Reads a pasted string, with the spaces and line breaks a copy may have added around it.
    pub fn decode(text: &str) -> Result<Self, InvalidPairing> {
        let text = text.trim();
        if text.len() > MAX_CHARS {
            return Err(InvalidPairing);
        }
        let json = text
            .strip_prefix(PREFIX)
            .and_then(decode_vec)
            .ok_or(InvalidPairing)?;
        let fields: Fields = serde_json::from_slice(&json).map_err(|_| InvalidPairing)?;
        let url = HubUrl::parse(&fields.url).ok_or(InvalidPairing)?;
        let certificate = match &fields.certificate {
            Some(hash) => Some(decode::<32>(hash).ok_or(InvalidPairing)?),
            None => None,
        };
        if !url.secure && certificate.is_some() {
            return Err(InvalidPairing);
        }
        Ok(Self {
            url,
            node: fields.node,
            code: decode::<32>(&fields.code).ok_or(InvalidPairing)?,
            hub_key: PublicKey::from_bytes(decode::<32>(&fields.hub_key).ok_or(InvalidPairing)?),
            certificate,
        })
    }
}

/// Where a hub's port is: `wss://`, or `ws://` to a loopback address alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HubUrl {
    pub secure: bool,
    pub host: String,
    pub port: u16,
    /// What goes before the connect path, behind a proxy that serves the hub under one.
    pub prefix: String,
}

impl HubUrl {
    pub fn parse(text: &str) -> Option<Self> {
        let (secure, rest) = match text.strip_prefix("wss://") {
            Some(rest) => (true, rest),
            None => (false, text.strip_prefix("ws://")?),
        };
        let (authority, prefix) = match rest.find('/') {
            Some(slash) => (&rest[..slash], rest[slash..].trim_end_matches('/')),
            None => (rest, ""),
        };
        if prefix.contains(['?', '#', '%', '\\']) || prefix.split('/').any(|part| part == "..") {
            return None;
        }
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) if !host.ends_with(':') => (host, port.parse::<u16>().ok()?),
            _ => (authority, if secure { 443 } else { 80 }),
        };
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        if bare.is_empty()
            || port == 0
            || !bare
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
        {
            return None;
        }
        let url = Self {
            secure,
            host: bare.to_owned(),
            port,
            prefix: prefix.to_owned(),
        };
        (secure || url.loopback()).then_some(url)
    }

    pub fn loopback(&self) -> bool {
        self.host.eq_ignore_ascii_case("localhost")
            || self
                .host
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    }

    /// The address to open a websocket to.
    pub fn connect(&self) -> String {
        format!("{}{}", self.without_path(), crate::CONNECT_PATH)
    }

    fn without_path(&self) -> String {
        let scheme = if self.secure { "wss" } else { "ws" };
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        format!("{scheme}://{host}:{}{}", self.port, self.prefix)
    }
}

impl std::fmt::Display for HubUrl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.without_path())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::Identity;

    fn pairing(url: &str, certificate: Option<[u8; 32]>) -> Pairing {
        Pairing {
            url: HubUrl::parse(url).unwrap(),
            node: "paris-1".to_owned(),
            code: [9; 32],
            hub_key: Identity::generate().unwrap().public(),
            certificate,
        }
    }

    #[test]
    fn a_string_reads_back_as_it_was_written_around_the_spaces_a_copy_adds() {
        let written = pairing("wss://hub.example.com:40131", Some([4; 32]));

        let read = Pairing::decode(&format!("  {}\n", written.encode())).unwrap();

        assert_eq!(read, written);
    }

    #[test]
    fn plain_websockets_are_refused_but_to_loopback() {
        assert!(HubUrl::parse("ws://127.0.0.1:41941").is_some());
        assert!(HubUrl::parse("ws://localhost:41941").is_some());
        assert!(HubUrl::parse("ws://[::1]:41941").is_some());
        assert!(HubUrl::parse("ws://192.0.2.4:41941").is_none());
        assert!(HubUrl::parse("ws://hub.example.com:41941").is_none());
        assert!(HubUrl::parse("https://hub.example.com").is_none());
    }

    #[test]
    fn the_connect_address_keeps_a_proxy_s_prefix() {
        let url = HubUrl::parse("wss://proxy.example.com/observer/").unwrap();
        assert_eq!(
            url.connect(),
            "wss://proxy.example.com:443/observer/api/nodes/connect"
        );
        let url = HubUrl::parse("wss://[2001:db8::1]:40131").unwrap();
        assert_eq!(url.connect(), "wss://[2001:db8::1]:40131/api/nodes/connect");
        assert!(HubUrl::parse("wss://hub.example.com/../x").is_none());
    }

    #[test]
    fn a_string_cut_short_or_from_elsewhere_is_refused() {
        let written = pairing("wss://hub.example.com:40131", None).encode();

        assert_eq!(
            Pairing::decode(&written[..written.len() - 4]),
            Err(InvalidPairing)
        );
        assert_eq!(Pairing::decode("observer-pair:2:e30"), Err(InvalidPairing));
        assert_eq!(Pairing::decode(&"x".repeat(4096)), Err(InvalidPairing));
    }

    #[test]
    fn the_code_never_shows_in_a_debug_print() {
        let written = pairing("wss://hub.example.com:40131", None);
        let shown = format!("{written:?}");
        assert!(!shown.contains(&encode(&written.code)));
        assert!(!shown.contains("[9, 9"));
    }
}
