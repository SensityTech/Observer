//! This Observer as a hub: its nodes, the pairing strings it shows, the connections nodes open to
//! its port, and what goes through them for its users.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use observer_domain::access::{Access, node_server};
use observer_domain::audit::{AuditAction, Outcome as AuditOutcome};
use observer_domain::bans::HubBan;
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::live::Topic;
use observer_domain::nodes::{
    MAX_ID_CHARS, MAX_NAME_CHARS, NodeAdd, NodeAuditFilter, NodeAuditPage, NodeEntry, NodeList, NodePairing,
    NodeServer, NodeState, PAIRING_MINUTES, valid_id, valid_name,
};
use observer_domain::permissions::Permissions;
use observer_link::handshake::{
    self, Challenge, Exchange, LIMIT, Opening, Outcome, Proof, Purpose, Refusal, Side, pairing_subject,
};
use observer_link::keys::{Identity, PublicKey};
use observer_link::pairing::{HubUrl, Pairing};
use observer_link::socket::{Acceptor, Socket};
use observer_link::tls::HubCertificate;
use observer_link::wire::{BANS_BATCH, CHUNK_BYTES, Request, Response, ToHub, ToNode, Who};
use observer_link::{decode, decode_vec, encode, sha256};
use observer_store::servers::Taken;
use observer_store::{Database, bans, nodes};
use serde_json::{Value, json};
use tokio::sync::{Mutex as AsyncMutex, mpsc, watch};
use tokio::time::{Instant, interval, interval_at, sleep, timeout};
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

use super::{HUB_FOLDER, HUB_KEY_FILE};
use crate::audit::Record;
use crate::{Caller, Client, Clock, Error};

/// Frames waiting for one node. A node that lets this many pile up has stopped reading.
const OUTGOING_FRAMES: usize = 256;
/// Frames of the hub's bans waiting for room on a node's link.
const BAN_FRAMES: usize = 2;
const PING_EVERY: Duration = Duration::from_secs(20);
/// A node that sends nothing for this long, not even a pong, is gone.
const SILENCE_LIMIT: Duration = Duration::from_secs(60);
/// How long a request waits for the node to start its answer.
const ANSWER_LIMIT: Duration = Duration::from_secs(300);
/// How long the next piece of an answer may take once it started.
const PIECE_LIMIT: Duration = Duration::from_secs(60);
/// How long the node's next piece waits for the hub's user to take the one before.
const HANDOFF_LIMIT: Duration = Duration::from_secs(5);
/// Messages of one subscription waiting for the panel's socket.
const LIVE_BACKLOG: usize = 256;
/// How often the hub looks whether its bans changed, for its nodes.
const BANS_EVERY: Duration = Duration::from_secs(5);
/// How long a node's nonce is remembered, so that an opening is never replayed.
const NONCE_MEMORY: SignedDuration = SignedDuration::from_mins(10);
const NONCES_KEPT: usize = 4096;
const MAX_VERSION_CHARS: usize = 64;
/// More servers than one host could run: a node that says more is not believed past them.
const MAX_SERVERS: usize = 256;
const AUDIT_PAGE: u32 = 50;
const MAX_AUDIT_PAGE: u32 = 200;
/// A node whose signature fails is audited at most this often.
const REFUSAL_AUDIT_EVERY: SignedDuration = SignedDuration::from_mins(1);

pub struct HubSetup {
    pub db: Database,
    pub clock: Clock,
    pub data_dir: PathBuf,
    /// The address nodes dial, as `observer.toml` gives it.
    pub url: Option<String>,
    /// The nodes' port, for an address drawn from the panel's own name.
    pub port: u16,
    /// Whether the port serves TLS with the hub's own certificate.
    pub tls: bool,
    pub version: String,
}

#[derive(Clone)]
pub struct Hub {
    inner: Arc<Inner>,
}

struct Inner {
    db: Database,
    clock: Clock,
    identity: Identity,
    certificate: Option<HubCertificate>,
    url: Option<String>,
    port: u16,
    version: String,
    links: Mutex<HashMap<String, Arc<Link>>>,
    nonces: Mutex<VecDeque<([u8; 32], Timestamp)>>,
    refused: Mutex<HashMap<String, Timestamp>>,
    /// Bumped at every change of a node: added, removed, connected, gone, its inventory.
    changes: watch::Sender<u64>,
    next_id: AtomicU64,
    stop: CancellationToken,
    /// The bans the hub holds on every server, as last read, and what they were read at.
    bans: AsyncMutex<Option<(BansMarker, Arc<Vec<HubBan>>)>>,
}

/// What changes as a ban is made, changed or lifted.
type BansMarker = (i64, i64, i64);

/// A node through its handshake.
struct Proven {
    node: String,
    at: Timestamp,
    servers: Vec<NodeServer>,
}

/// A node connected now.
struct Link {
    node: String,
    connected_at: Timestamp,
    outgoing: mpsc::Sender<ToNode>,
    /// The hub's bans, which go out only while `outgoing` holds nothing: a long list never holds
    /// up a request, a cancel or an unsubscription.
    bans: mpsc::Sender<ToNode>,
    pending: Mutex<HashMap<u64, mpsc::Sender<Piece>>>,
    subs: Mutex<HashMap<u64, mpsc::Sender<Value>>>,
    servers: Mutex<Vec<NodeServer>>,
    closed: CancellationToken,
}

/// What comes back for one request.
enum Piece {
    Head(Response),
    Body { data: Vec<u8>, last: bool },
}

/// A request of one of the hub's users for a route of a node's server.
pub struct RelayRequest {
    pub method: String,
    /// Under `/servers/`, relative to `/api`.
    pub path: String,
    pub query: Option<String>,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
}

pub struct RelayResponse {
    pub status: u16,
    pub content_type: Option<String>,
    pub disposition: Option<String>,
    pub body: RelayBody,
}

/// An answer's body: its first piece, then the rest as the node sends it.
pub struct RelayBody {
    first: Option<Vec<u8>>,
    rest: Option<(mpsc::Receiver<Piece>, Pending)>,
}

impl RelayBody {
    /// The body, when it came whole in its first piece.
    pub fn whole(&mut self) -> Option<Vec<u8>> {
        if self.rest.is_some() {
            return None;
        }
        Some(self.first.take().unwrap_or_default())
    }

    /// The next piece; `None` once the body is whole, an error when the node is gone halfway.
    pub async fn next(&mut self) -> Option<Result<Vec<u8>, Error>> {
        if let Some(first) = self.first.take() {
            return Some(Ok(first));
        }
        let (pieces, pending) = self.rest.as_mut()?;
        match timeout(PIECE_LIMIT, pieces.recv()).await {
            Ok(Some(Piece::Body { data, last })) => {
                if last {
                    pending.finished = true;
                    self.rest = None;
                }
                Some(Ok(data))
            }
            Ok(Some(Piece::Head(_)) | None) => {
                self.rest = None;
                Some(Err(ErrorCode::NodeOffline.into()))
            }
            Err(_) => {
                self.rest = None;
                Some(Err(ErrorCode::NodeTimeout.into()))
            }
        }
    }
}

/// A request waiting on a node: forgotten when its answer is whole or its user went away, and the
/// node told to stop in the second case.
struct Pending {
    link: Arc<Link>,
    id: u64,
    finished: bool,
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.link
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.id);
        if !self.finished {
            send_soon(&self.link.outgoing, ToNode::Cancel { id: self.id });
        }
    }
}

/// A topic of a node's server followed for one of the hub's users.
pub struct Subscription {
    link: Arc<Link>,
    id: u64,
    messages: mpsc::Receiver<Value>,
}

impl Subscription {
    /// The next message, as the node's own websocket would send it; `None` once it ends.
    pub async fn next(&mut self) -> Option<Value> {
        self.messages.recv().await
    }

    /// Whether it ended because the node went away, rather than because the panel fell behind.
    pub fn node_gone(&self) -> bool {
        self.link.closed.is_cancelled()
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.link
            .subs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.id);
        send_soon(&self.link.outgoing, ToNode::Unsubscribe { id: self.id });
    }
}

impl Hub {
    /// Reads the hub's key and certificate, or draws them the first time.
    pub fn start(setup: HubSetup) -> Result<Self, Error> {
        let folder = setup.data_dir.join(HUB_FOLDER);
        let identity = Identity::load_or_create(&folder.join(HUB_KEY_FILE)).map_err(|error| io(&error))?;
        let certificate = if setup.tls {
            Some(HubCertificate::load_or_create(&folder).map_err(|error| io(&error))?)
        } else {
            None
        };
        Ok(Self {
            inner: Arc::new(Inner {
                db: setup.db,
                clock: setup.clock,
                identity,
                certificate,
                url: setup.url,
                port: setup.port,
                version: setup.version,
                links: Mutex::default(),
                nonces: Mutex::default(),
                refused: Mutex::default(),
                changes: watch::Sender::new(0),
                next_id: AtomicU64::new(1),
                stop: CancellationToken::new(),
                bans: AsyncMutex::new(None),
            }),
        })
    }

    /// What the nodes' port accepts connections with.
    pub fn acceptor(&self) -> Result<Acceptor, Error> {
        let tls = match &self.inner.certificate {
            Some(certificate) => Some(certificate.server_config().map_err(|error| io(&error))?),
            None => None,
        };
        Ok(Acceptor::new(tls))
    }

    /// Changes at every change of a node.
    pub fn changes(&self) -> watch::Receiver<u64> {
        self.inner.changes.subscribe()
    }

    /// Closes every node's link, as Observer stops or the feature is turned off.
    pub fn close(&self) {
        self.inner.stop.cancel();
        let links: Vec<_> = self.links().drain().collect();
        for (_, link) in links {
            link.closed.cancel();
        }
    }

    fn links(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<Link>>> {
        self.inner.links.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn changed(&self) {
        self.inner.changes.send_modify(|count| *count += 1);
    }

    /// The nodes, each server with what the caller holds on it. The owner and whoever manages the
    /// accounts see every node and server; anyone else those where they hold something.
    pub async fn list(&self, caller: &Caller) -> Result<NodeList, Error> {
        let rows = self.inner.db.read(nodes::list).await?;
        let now = self.inner.clock.now();
        let sees_all = caller.is_owner || caller.access.on(None).contains(Permissions::USERS_MANAGE);
        let nodes = rows
            .into_iter()
            .map(|row| self.entry(row, now, &caller.access))
            .filter_map(|mut entry| {
                if sees_all {
                    return Some(entry);
                }
                entry.servers.retain(|server| !server.permissions.is_empty());
                (!entry.servers.is_empty()).then_some(entry)
            })
            .collect();
        Ok(NodeList { nodes })
    }

    fn entry(&self, row: nodes::NodeRow, now: Timestamp, access: &Access) -> NodeEntry {
        let link = self.links().get(&row.id).cloned();
        let (state, since) = match (&row.public_key, &link) {
            (None, _) => match row.pairing_expires_at {
                Some(expires) if expires > now => (NodeState::Pairing, Some(row.created_at)),
                _ => (NodeState::Expired, Some(row.created_at)),
            },
            (Some(_), Some(link)) => (NodeState::Online, Some(link.connected_at)),
            (Some(_), None)
                if row
                    .version
                    .as_ref()
                    .is_some_and(|version| *version != self.inner.version) =>
            {
                (NodeState::Outdated, row.last_seen_at)
            }
            (Some(_), None) => (NodeState::Offline, row.last_seen_at),
        };
        let mut servers: Vec<NodeServer> = match &link {
            Some(link) => link
                .servers
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
            None => serde_json::from_str(&row.servers).unwrap_or_default(),
        };
        for server in &mut servers {
            server.permissions = access.on(Some(&node_server(&row.id, &server.id)));
        }
        let permissions = servers
            .iter()
            .fold(Permissions::NONE, |held, server| held | server.permissions);
        let update_to = (row.public_key.is_some() && behind(row.version.as_deref(), &self.inner.version))
            .then(|| self.inner.version.clone());
        NodeEntry {
            key: row.public_key.map(|key| PublicKey::from_bytes(key).fingerprint()),
            pairing_expires_at: row.pairing_expires_at.filter(|_| row.public_key.is_none()),
            id: row.id,
            name: row.name,
            state,
            since,
            version: row.version,
            servers,
            created_at: row.created_at,
            permissions,
            update_requested_at: row.update_requested_at,
            update_to,
        }
    }

    /// Adds a node and shows its pairing string, once. `reached_as` is the name the panel was
    /// reached by, for the address when `observer.toml` gives none.
    pub async fn add(
        &self,
        caller: &Caller,
        new: NodeAdd,
        reached_as: Option<&str>,
    ) -> Result<NodePairing, Error> {
        if !valid_id(&new.id) {
            return Err(ApiError::new(ErrorCode::InvalidNodeId)
                .with("max", MAX_ID_CHARS)
                .into());
        }
        if !valid_name(&new.name) {
            return Err(ApiError::new(ErrorCode::InvalidNodeName)
                .with("max", MAX_NAME_CHARS)
                .into());
        }
        let url = self.url(reached_as)?;
        let code = random()?;
        let now = self.inner.clock.now();
        let expires_at = now + SignedDuration::from_mins(PAIRING_MINUTES);
        let record = Record::by(caller, AuditAction::NodeAdded)
            .target(&new.id)
            .details(json!({ "name": new.name }));
        let (id, name) = (new.id.clone(), new.name);
        let hash = sha256(&code);
        let row = self
            .inner
            .db
            .write(move |tx| -> Result<_, Error> {
                nodes::insert(tx, &id, &name, hash, expires_at, now)?.map_err(taken)?;
                record.write(tx, now)?;
                nodes::get(tx, &id)?.ok_or_else(|| Error::from(ErrorCode::NodeNotFound))
            })
            .await?;
        self.changed();
        Ok(NodePairing {
            pairing: self.pairing(url, &new.id, code),
            node: self.entry(row, now, &caller.access),
            expires_at,
        })
    }

    /// A new pairing string for a node, whose string expired or which lost its key: the one before
    /// no longer works, and the key the next pairing brings replaces the node's.
    pub async fn renew(
        &self,
        caller: &Caller,
        id: &str,
        reached_as: Option<&str>,
    ) -> Result<NodePairing, Error> {
        let url = self.url(reached_as)?;
        let code = random()?;
        let now = self.inner.clock.now();
        let expires_at = now + SignedDuration::from_mins(PAIRING_MINUTES);
        let record = Record::by(caller, AuditAction::NodePairingIssued).target(id);
        let node = id.to_owned();
        let hash = sha256(&code);
        let row = self
            .inner
            .db
            .write(move |tx| -> Result<_, Error> {
                if !nodes::renew_pairing(tx, &node, hash, expires_at)? {
                    return Err(ErrorCode::NodeNotFound.into());
                }
                record.write(tx, now)?;
                nodes::get(tx, &node)?.ok_or_else(|| Error::from(ErrorCode::NodeNotFound))
            })
            .await?;
        self.changed();
        Ok(NodePairing {
            pairing: self.pairing(url, id, code),
            node: self.entry(row, now, &caller.access),
            expires_at,
        })
    }

    /// Forgets a node and its key, and closes its link: it can no longer connect.
    pub async fn remove(&self, caller: &Caller, id: &str) -> Result<(), Error> {
        let record = Record::by(caller, AuditAction::NodeRemoved).target(id);
        let node = id.to_owned();
        let now = self.inner.clock.now();
        self.inner
            .db
            .write(move |tx| -> Result<_, Error> {
                if !nodes::remove(tx, &node)? {
                    return Err(ErrorCode::NodeNotFound.into());
                }
                record.write(tx, now)?;
                Ok(())
            })
            .await?;
        if let Some(link) = self.links().remove(id) {
            link.closed.cancel();
        }
        self.changed();
        Ok(())
    }

    /// Asks an outdated node to run the hub's version: the node hears it at its next attempt to
    /// connect, and updates itself if its owner lets the hub run code on its host.
    pub async fn request_update(&self, caller: &Caller, id: &str) -> Result<NodeEntry, Error> {
        let node = id.to_owned();
        let row = self
            .inner
            .db
            .read(move |conn| nodes::get(conn, &node))
            .await?
            .filter(|row| row.public_key.is_some())
            .ok_or_else(|| Error::from(ErrorCode::NodeNotFound))?;
        if !behind(row.version.as_deref(), &self.inner.version) {
            return Err(ApiError::new(ErrorCode::NodeUpToDate)
                .with("version", row.version.unwrap_or_default())
                .into());
        }
        let now = self.inner.clock.now();
        let record = Record::by(caller, AuditAction::NodeUpdateRequested)
            .target(id)
            .details(json!({ "version": self.inner.version, "from": row.version }));
        let (node, by) = (id.to_owned(), caller.username.clone());
        let row = self
            .inner
            .db
            .write(move |tx| -> Result<_, Error> {
                nodes::request_update(tx, &node, Some((now, &by)))?;
                record.write(tx, now)?;
                nodes::get(tx, &node)?.ok_or_else(|| Error::from(ErrorCode::NodeNotFound))
            })
            .await?;
        self.changed();
        Ok(self.entry(row, now, &caller.access))
    }

    fn url(&self, reached_as: Option<&str>) -> Result<HubUrl, Error> {
        let text = if let Some(url) = &self.inner.url {
            url.clone()
        } else {
            let scheme = if self.inner.certificate.is_some() {
                "wss"
            } else {
                "ws"
            };
            let host = reached_as.map_or("localhost", host_of);
            let host = if host.contains(':') && !host.starts_with('[') {
                format!("[{host}]")
            } else {
                host.to_owned()
            };
            format!("{scheme}://{host}:{}", self.inner.port)
        };
        HubUrl::parse(&text).ok_or_else(|| Error::from(ErrorCode::InvalidPairing))
    }

    fn pairing(&self, url: HubUrl, node: &str, code: [u8; 32]) -> String {
        Pairing {
            certificate: if url.secure {
                self.inner.certificate.as_ref().map(HubCertificate::fingerprint)
            } else {
                None
            },
            url,
            node: node.to_owned(),
            code,
            hub_key: self.inner.identity.public(),
        }
        .encode()
    }

    /// Runs one connection a node opened to the hub's port, from its handshake to its end.
    /// `place` holds one among the connections still proving themselves, given back once the
    /// handshake ends either way.
    pub async fn serve<P: Send>(&self, mut socket: Socket, place: P) {
        let peer = socket.peer;
        let opening = match socket.receive::<Opening>(LIMIT).await {
            Ok(opening) => opening,
            Err(error) => {
                debug!(%error, %peer, "a connection to the nodes' port opened nothing");
                return;
            }
        };
        let outcome = match opening {
            Opening::Pair {
                code,
                node_key,
                nonce,
                ..
            } => self.pair(&mut socket, &code, &node_key, &nonce).await,
            Opening::Hello { node, nonce, version } => {
                match self.hello(&mut socket, &node, &nonce, &version).await {
                    Ok(Some(link)) => {
                        drop(place);
                        self.run(socket, link).await;
                        return;
                    }
                    Ok(None) => Ok(()),
                    Err(error) => Err(error),
                }
            }
        };
        if let Err(error) = outcome {
            debug!(%error, %peer, "a node's connection ended in its handshake");
        }
        socket.close().await;
    }

    async fn pair(&self, socket: &mut Socket, code: &str, node_key: &str, nonce: &str) -> Result<(), Error> {
        let (Some(code), Some(node_key), Some(node_nonce)) =
            (decode::<32>(code), decode::<32>(node_key), decode::<32>(nonce))
        else {
            return refuse(socket, Refusal::Pairing).await;
        };
        let hash = sha256(&code);
        let now = self.inner.clock.now();
        let waiting = self
            .inner
            .db
            .read(move |conn| nodes::by_pairing(conn, hash))
            .await?;
        let Some(node) = waiting.filter(|node| node.pairing_expires_at.is_some_and(|at| at > now)) else {
            return refuse(socket, Refusal::Pairing).await;
        };
        let node_key = PublicKey::from_bytes(node_key);
        let exchange = Exchange {
            purpose: Purpose::Pair,
            connection: handshake::connection_id().map_err(|error| io(&error))?,
            node_nonce,
            hub_nonce: handshake::nonce().map_err(|error| io(&error))?,
        };
        let subject = pairing_subject(&hash, &node_key);
        let challenge = Challenge::Challenge {
            connection: encode(&exchange.connection),
            nonce: encode(&exchange.hub_nonce),
            signature: exchange.sign(&self.inner.identity, Side::Hub, &subject),
            version: self.inner.version.clone(),
        };
        socket.send(&challenge).await.map_err(|error| io(&error))?;
        let proof: Proof = socket.receive(LIMIT).await.map_err(|error| io(&error))?;
        let client = Client::new(socket.peer.ip(), None);
        if !exchange.verifies(&node_key, Side::Node, &subject, &proof.signature) {
            self.refused(&node.id, &client, "pairing").await;
            return refuse(socket, Refusal::Signature).await;
        }
        let record = Record::anonymous(&client, AuditAction::NodePaired)
            .target(&node.id)
            .details(json!({ "key": node_key.fingerprint() }));
        let id = node.id.clone();
        let paired = self
            .inner
            .db
            .write(move |tx| -> Result<_, Error> {
                // Spent or replaced since it was read: refused as any other code.
                let still = nodes::by_pairing(tx, hash)?
                    .is_some_and(|node| node.id == id && node.pairing_expires_at.is_some_and(|at| at > now));
                if !still || !nodes::pair(tx, &id, node_key.bytes(), now)? {
                    return Ok(false);
                }
                record.write(tx, now)?;
                Ok(true)
            })
            .await?;
        if !paired {
            return refuse(socket, Refusal::Pairing).await;
        }
        // A key that changed closes what the old one opened.
        if let Some(link) = self.links().remove(&node.id) {
            link.closed.cancel();
        }
        info!(node = %node.id, "a node paired");
        self.changed();
        socket
            .send(&Outcome::Welcome { node: node.id })
            .await
            .map_err(|error| io(&error))
    }

    async fn hello(
        &self,
        socket: &mut Socket,
        node: &str,
        nonce: &str,
        version: &str,
    ) -> Result<Option<Proven>, Error> {
        let Some(node_nonce) = decode::<32>(nonce) else {
            refuse(socket, Refusal::Unknown).await?;
            return Ok(None);
        };
        let id = node.to_owned();
        let row = self.inner.db.read(move |conn| nodes::get(conn, &id)).await?;
        let Some((row, key)) =
            row.and_then(|row| row.public_key.map(|key| (row, PublicKey::from_bytes(key))))
        else {
            refuse(socket, Refusal::Unknown).await?;
            return Ok(None);
        };
        let client = Client::new(socket.peer.ip(), None);
        if !self.fresh(node_nonce) {
            self.refused(&row.id, &client, "replay").await;
            refuse(socket, Refusal::Signature).await?;
            return Ok(None);
        }
        let exchange = Exchange {
            purpose: Purpose::Connect,
            connection: handshake::connection_id().map_err(|error| io(&error))?,
            node_nonce,
            hub_nonce: handshake::nonce().map_err(|error| io(&error))?,
        };
        let challenge = Challenge::Challenge {
            connection: encode(&exchange.connection),
            nonce: encode(&exchange.hub_nonce),
            signature: exchange.sign(&self.inner.identity, Side::Hub, row.id.as_bytes()),
            version: self.inner.version.clone(),
        };
        socket.send(&challenge).await.map_err(|error| io(&error))?;
        let proof: Proof = socket.receive(LIMIT).await.map_err(|error| io(&error))?;
        if !exchange.verifies(&key, Side::Node, row.id.as_bytes(), &proof.signature) {
            self.refused(&row.id, &client, "signature").await;
            refuse(socket, Refusal::Signature).await?;
            return Ok(None);
        }
        // Proven: what it says of itself is now worth keeping.
        let now = self.inner.clock.now();
        let (said, _) = inventory(version, Vec::new());
        let id = row.id.clone();
        let kept = said.clone();
        let current = said == self.inner.version;
        self.inner
            .db
            .write(move |tx| -> Result<_, Error> {
                nodes::seen(tx, &id, now, Some(&kept), None)?;
                // The version the hub asked for is here: the request is met.
                if current {
                    nodes::request_update(tx, &id, None)?;
                }
                Ok(())
            })
            .await?;
        if !current {
            self.changed();
            refuse(
                socket,
                Refusal::Version {
                    expected: self.inner.version.clone(),
                    update: row
                        .update_requested_by
                        .filter(|_| row.update_requested_at.is_some()),
                },
            )
            .await?;
            return Ok(None);
        }
        if self.inner.stop.is_cancelled() {
            refuse(socket, Refusal::Unavailable).await?;
            return Ok(None);
        }
        socket
            .send(&Outcome::Welcome { node: row.id.clone() })
            .await
            .map_err(|error| io(&error))?;
        Ok(Some(Proven {
            node: row.id,
            at: now,
            servers: serde_json::from_str(&row.servers).unwrap_or_default(),
        }))
    }

    /// Whether a node's nonce was never seen in the last ten minutes, and remembers it.
    fn fresh(&self, nonce: [u8; 32]) -> bool {
        let now = self.inner.clock.now();
        let mut nonces = self.inner.nonces.lock().unwrap_or_else(PoisonError::into_inner);
        while nonces
            .front()
            .is_some_and(|(_, at)| *at + NONCE_MEMORY < now || nonces.len() >= NONCES_KEPT)
        {
            nonces.pop_front();
        }
        if nonces.iter().any(|(seen, _)| observer_link::same(seen, &nonce)) {
            return false;
        }
        nonces.push_back((nonce, now));
        true
    }

    /// Audits a connection that did not prove the node it named, once a minute at most per node.
    async fn refused(&self, node: &str, client: &Client, why: &str) {
        let now = self.inner.clock.now();
        {
            let mut refused = self.inner.refused.lock().unwrap_or_else(PoisonError::into_inner);
            if refused
                .get(node)
                .is_some_and(|at| *at + REFUSAL_AUDIT_EVERY > now)
            {
                return;
            }
            refused.insert(node.to_owned(), now);
        }
        warn!(%node, ip = %client.ip, why, "a connection did not prove the node it named");
        let record = Record::anonymous(client, AuditAction::NodeSignatureRefused)
            .target(node)
            .outcome(AuditOutcome::Denied)
            .details(json!({ "why": why }));
        if let Err(error) = self
            .inner
            .db
            .write(move |tx| -> Result<_, Error> { Ok(record.write(tx, now)?) })
            .await
        {
            warn!(%error, "cannot audit a refused node");
        }
    }

    /// Runs a node's link once its handshake went through: one task writes, this one reads.
    async fn run(&self, socket: Socket, proven: Proven) {
        let (mut sender, mut receiver) = socket.numbered::<ToHub, ToNode>();
        let (outgoing, mut queue) = mpsc::channel(OUTGOING_FRAMES);
        let (bans, mut ban_queue) = mpsc::channel(BAN_FRAMES);
        let link = Arc::new(Link {
            node: proven.node,
            connected_at: proven.at,
            outgoing,
            bans,
            pending: Mutex::default(),
            subs: Mutex::default(),
            servers: Mutex::new(proven.servers),
            closed: CancellationToken::new(),
        });
        // The newest connection wins: the one before is likely half dead.
        if let Some(old) = self.links().insert(link.node.clone(), Arc::clone(&link)) {
            old.closed.cancel();
        }
        info!(node = %link.node, "a node connected");
        self.changed();
        tokio::spawn(self.clone().send_bans(Arc::clone(&link)));

        let closed = link.closed.clone();
        let writer = tokio::spawn(async move {
            let mut ping = interval_at(Instant::now() + PING_EVERY, PING_EVERY);
            loop {
                let sent = tokio::select! {
                    biased;
                    () = closed.cancelled() => break,
                    message = queue.recv() => match message {
                        Some(message) => sender.send(message).await,
                        None => break,
                    },
                    _ = ping.tick() => sender.ping().await,
                    Some(message) = ban_queue.recv() => sender.send(message).await,
                };
                if sent.is_err() {
                    closed.cancel();
                    break;
                }
            }
            sender.close().await;
        });

        loop {
            let frame = tokio::select! {
                () = link.closed.cancelled() => break,
                () = self.inner.stop.cancelled() => break,
                frame = timeout(SILENCE_LIMIT, receiver.next()) => frame,
            };
            match frame {
                Ok(Ok(Some(message))) => {
                    if let Err(error) = self.receive(&link, message).await {
                        warn!(node = %link.node, %error, "a node's frame could not be taken");
                        break;
                    }
                }
                Ok(Ok(None)) => {}
                Ok(Err(error)) => {
                    debug!(node = %link.node, %error, "a node's link ended");
                    break;
                }
                Err(_) => {
                    debug!(node = %link.node, "a node went silent");
                    break;
                }
            }
        }
        link.closed.cancel();
        let _ = writer.await;
        link.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        link.subs.lock().unwrap_or_else(PoisonError::into_inner).clear();
        {
            let mut links = self.links();
            if links
                .get(&link.node)
                .is_some_and(|current| Arc::ptr_eq(current, &link))
            {
                links.remove(&link.node);
            }
        }
        let (id, now) = (link.node.clone(), self.inner.clock.now());
        if let Err(error) = self
            .inner
            .db
            .write(move |tx| nodes::seen(tx, &id, now, None, None))
            .await
        {
            warn!(%error, "cannot keep when a node was last seen");
        }
        info!(node = %link.node, "a node disconnected");
        self.changed();
    }

    async fn receive(&self, link: &Arc<Link>, message: ToHub) -> Result<(), Error> {
        match message {
            ToHub::Response(response) => {
                let target = pending(link, response.id);
                if let Some(target) = target
                    && timeout(HANDOFF_LIMIT, target.send(Piece::Head(response)))
                        .await
                        .is_err()
                {
                    debug!("a user of the hub stopped taking an answer");
                }
            }
            ToHub::Body { id, data, last } => {
                let data = decode_vec(&data).ok_or_else(|| Error::from(ErrorCode::InvalidRequest))?;
                if let Some(target) = pending(link, id)
                    && timeout(HANDOFF_LIMIT, target.send(Piece::Body { data, last }))
                        .await
                        .is_err()
                {
                    link.pending
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .remove(&id);
                    send_soon(&link.outgoing, ToNode::Cancel { id });
                }
            }
            ToHub::Live { sub, message } => {
                let target = link
                    .subs
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .get(&sub)
                    .cloned();
                // A panel that reads slower than the node sends loses the topic, which it starts over;
                // a topic no one here follows any more is ended at the node.
                let delivered = target.is_some_and(|target| target.try_send(message).is_ok());
                if !delivered {
                    link.subs
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .remove(&sub);
                    send_soon(&link.outgoing, ToNode::Unsubscribe { id: sub });
                }
            }
            ToHub::Inventory { version, servers } => {
                let (version, servers) = inventory(&version, servers);
                let json = serde_json::to_string(&servers).unwrap_or_else(|_| "[]".to_owned());
                *link.servers.lock().unwrap_or_else(PoisonError::into_inner) = servers;
                let (id, now) = (link.node.clone(), self.inner.clock.now());
                self.inner
                    .db
                    .write(move |tx| nodes::seen(tx, &id, now, Some(&version), Some(&json)))
                    .await?;
                self.changed();
            }
            ToHub::Audit { entries } => {
                let copies: Vec<nodes::CopiedEntry> = entries
                    .into_iter()
                    .map(|entry| nodes::CopiedEntry {
                        seq: entry.seq,
                        at: entry.at,
                        actor_kind: entry.actor_kind,
                        actor_id: entry.actor_id,
                        actor_name: entry.actor_name,
                        ip: entry.ip,
                        user_agent: entry.user_agent,
                        action: entry.action,
                        target: entry.target,
                        outcome: entry.outcome,
                        details: entry.details,
                        server: entry.server,
                    })
                    .collect();
                let (id, now) = (link.node.clone(), self.inner.clock.now());
                let seq = self
                    .inner
                    .db
                    .write(move |tx| nodes::copy_audit(tx, &id, &copies, now))
                    .await?;
                let _ = link.outgoing.send(ToNode::AuditAck { seq }).await;
            }
        }
        Ok(())
    }

    /// Sends a node the bans the hub holds on every server as it connects, and again at each
    /// change, until its link closes: a node that was away takes them all as it comes back.
    async fn send_bans(self, link: Arc<Link>) {
        let mut sent: Option<BansMarker> = None;
        let mut every = interval(BANS_EVERY);
        loop {
            tokio::select! {
                () = link.closed.cancelled() => return,
                _ = every.tick() => {}
            }
            let (marker, bans) = match self.bans_for_nodes().await {
                Ok(read) => read,
                Err(error) => {
                    warn!(%error, "the bans for the nodes could not be read");
                    continue;
                }
            };
            if sent == Some(marker) {
                continue;
            }
            let batches: Vec<&[HubBan]> = if bans.is_empty() {
                vec![&[]]
            } else {
                bans.chunks(BANS_BATCH).collect()
            };
            let count = batches.len();
            for (index, batch) in batches.into_iter().enumerate() {
                let frame = ToNode::Bans {
                    bans: batch.to_vec(),
                    last: index + 1 == count,
                };
                if link.bans.send(frame).await.is_err() {
                    return;
                }
            }
            sent = Some(marker);
        }
    }

    /// The bans the hub holds on every server, read again only once one was made, changed or
    /// lifted.
    pub(super) async fn bans_for_nodes(&self) -> Result<(BansMarker, Arc<Vec<HubBan>>), Error> {
        let mut cached = self.inner.bans.lock().await;
        let marker = self.inner.db.read(bans::hub_marker).await?;
        if let Some((read_at, bans)) = cached.as_ref()
            && *read_at == marker
        {
            return Ok((marker, Arc::clone(bans)));
        }
        let now = self.inner.clock.now();
        let bans = Arc::new(self.inner.db.read(move |conn| bans::for_nodes(conn, now)).await?);
        *cached = Some((marker, Arc::clone(&bans)));
        Ok((marker, bans))
    }

    /// The link of a node that can take requests now, or why not.
    async fn online(&self, node: &str) -> Result<Arc<Link>, Error> {
        if let Some(link) = self.links().get(node).filter(|link| !link.closed.is_cancelled()) {
            return Ok(Arc::clone(link));
        }
        let id = node.to_owned();
        let row = self
            .inner
            .db
            .read(move |conn| nodes::get(conn, &id))
            .await?
            .ok_or_else(|| Error::from(ErrorCode::NodeNotFound))?;
        if let Some(version) = row.version.filter(|version| *version != self.inner.version) {
            return Err(ApiError::new(ErrorCode::NodeOutdated)
                .with("version", version)
                .with("expected", self.inner.version.clone())
                .into());
        }
        let mut refusal = ApiError::new(ErrorCode::NodeOffline);
        if let Some(since) = row.last_seen_at {
            refusal = refusal.with("since", since.to_string());
        }
        Err(refusal.into())
    }

    /// Has a node answer one of the hub's users, as its own API would answer its panel.
    pub async fn relay(&self, node: &str, who: Who, request: RelayRequest) -> Result<RelayResponse, Error> {
        let link = self.online(node).await?;
        let id = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        let (pieces, mut answers) = mpsc::channel(8);
        link.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id, pieces);
        let mut waiting = Pending {
            link: Arc::clone(&link),
            id,
            finished: false,
        };
        let mut chunks = request.body.chunks(CHUNK_BYTES);
        let first = chunks.next().map(encode);
        let rest: Vec<&[u8]> = chunks.collect();
        let opening = ToNode::Request(Request {
            id,
            method: request.method,
            path: request.path,
            query: request.query,
            content_type: request.content_type,
            body: first,
            more: !rest.is_empty(),
            deadline_ms: u64::try_from(ANSWER_LIMIT.as_millis()).unwrap_or(u64::MAX),
            who,
        });
        let offline = || Error::from(ErrorCode::NodeOffline);
        link.outgoing.send(opening).await.map_err(|_| offline())?;
        let count = rest.len();
        for (index, piece) in rest.into_iter().enumerate() {
            let body = ToNode::Body {
                id,
                data: encode(piece),
                last: index + 1 == count,
            };
            link.outgoing.send(body).await.map_err(|_| offline())?;
        }
        let head = match timeout(ANSWER_LIMIT, answers.recv()).await {
            Ok(Some(Piece::Head(head))) => head,
            Ok(Some(Piece::Body { .. }) | None) => return Err(offline()),
            Err(_) => return Err(ErrorCode::NodeTimeout.into()),
        };
        let first = match &head.body {
            Some(body) => decode_vec(body).ok_or_else(|| Error::from(ErrorCode::InvalidRequest))?,
            None => Vec::new(),
        };
        let rest = if head.more {
            Some((answers, waiting))
        } else {
            waiting.finished = true;
            None
        };
        Ok(RelayResponse {
            status: head.status,
            content_type: head.content_type,
            disposition: head.disposition,
            body: RelayBody {
                first: Some(first),
                rest,
            },
        })
    }

    /// Follows a topic of a node's server for one of the hub's users.
    pub async fn subscribe(
        &self,
        node: &str,
        who: Who,
        topic: Topic,
        server: String,
        since: Option<u64>,
    ) -> Result<Subscription, Error> {
        let link = self.online(node).await?;
        let id = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        let (messages, receiver) = mpsc::channel(LIVE_BACKLOG);
        link.subs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id, messages);
        let subscription = Subscription {
            link: Arc::clone(&link),
            id,
            messages: receiver,
        };
        link.outgoing
            .send(ToNode::Subscribe {
                id,
                topic,
                server,
                since,
                who,
            })
            .await
            .map_err(|_| Error::from(ErrorCode::NodeOffline))?;
        Ok(subscription)
    }

    /// A page of every node's audit log as the hub keeps it, latest first. The limit defaults to
    /// 50 and is capped at 200, as for this Observer's own.
    pub async fn audit(&self, filter: NodeAuditFilter) -> Result<NodeAuditPage, Error> {
        let limit = filter.limit.unwrap_or(AUDIT_PAGE).clamp(1, MAX_AUDIT_PAGE);
        let mut entries = self
            .inner
            .db
            .read(move |conn| nodes::audit_page(conn, &filter, filter.before, limit + 1))
            .await?;
        let next = if entries.len() > limit as usize {
            entries.truncate(limit as usize);
            entries.last().map(|entry| entry.id)
        } else {
            None
        };
        Ok(NodeAuditPage { entries, next })
    }

    /// How long the hub waits before it lets a stopping link go.
    pub async fn closed(&self) {
        while !self.links().is_empty() {
            sleep(Duration::from_millis(50)).await;
        }
    }
}

/// Whether a node that last said `node` runs an older version than the hub's `hub`. A version
/// either side cannot read is never behind: an update could not tell where it goes.
fn behind(node: Option<&str>, hub: &str) -> bool {
    match (node.map(semver::Version::parse), semver::Version::parse(hub)) {
        (Some(Ok(node)), Ok(hub)) => node < hub,
        _ => false,
    }
}

/// What a node says it runs, as the hub's panel may use it: a server whose id could not go in a
/// path, or whose name could not show, is left out, and a version is a short word.
fn inventory(version: &str, servers: Vec<NodeServer>) -> (String, Vec<NodeServer>) {
    let version = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
        .take(MAX_VERSION_CHARS)
        .collect();
    let servers = servers
        .into_iter()
        .filter(|server| observer_domain::servers::valid_id(&server.id) && valid_name(&server.name))
        .take(MAX_SERVERS)
        .map(|server| NodeServer {
            permissions: Permissions::NONE,
            ..server
        })
        .collect();
    (version, servers)
}

/// Queues a frame for a node at once, or, while its queue is full, as soon as there is room: a
/// cancel or an unsubscription that never reached the node would leave it working for no one.
fn send_soon(outgoing: &mpsc::Sender<ToNode>, frame: ToNode) {
    if let Err(mpsc::error::TrySendError::Full(frame)) = outgoing.try_send(frame)
        && let Ok(runtime) = tokio::runtime::Handle::try_current()
    {
        let outgoing = outgoing.clone();
        runtime.spawn(async move { outgoing.send(frame).await });
    }
}

fn pending(link: &Link, id: u64) -> Option<mpsc::Sender<Piece>> {
    link.pending
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&id)
        .cloned()
}

async fn refuse(socket: &mut Socket, reason: Refusal) -> Result<(), Error> {
    socket
        .send(&Outcome::Refused { reason })
        .await
        .map_err(|error| io(&error))
}

fn taken(taken: Taken) -> Error {
    match taken {
        Taken::Id => ErrorCode::NodeIdTaken.into(),
        Taken::Name => ErrorCode::NodeNameTaken.into(),
    }
}

/// The host a `Host` header names, without its port.
fn host_of(authority: &str) -> &str {
    if let Some(rest) = authority.strip_prefix('[') {
        return rest.split(']').next().unwrap_or(rest);
    }
    match authority.rsplit_once(':') {
        Some((host, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => host,
        _ => authority,
    }
}

fn random() -> Result<[u8; 32], Error> {
    crate::secrets::random::<32>()
}

fn io(error: &observer_link::LinkError) -> Error {
    Error::Io(std::io::Error::other(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(id: &str, name: &str) -> NodeServer {
        NodeServer {
            id: id.to_owned(),
            name: name.to_owned(),
            state: None,
            permissions: Permissions::NONE,
        }
    }

    #[test]
    fn a_node_s_inventory_keeps_only_what_can_go_in_a_path_and_show() {
        let said = vec![
            server("default", "Main"),
            server("../../users", "Escape"),
            server("test", "two\nlines"),
            server("Upper", "Upper"),
        ];

        let (version, kept) = inventory("1.0.0<script>", said);

        assert_eq!(version, "1.0.0script");
        assert_eq!(kept, [server("default", "Main")]);
    }

    #[tokio::test]
    async fn a_cancel_on_a_full_queue_still_reaches_the_node_once_there_is_room() {
        let (outgoing, mut queue) = mpsc::channel(1);
        outgoing.send(ToNode::AuditAck { seq: 1 }).await.unwrap();

        send_soon(&outgoing, ToNode::Cancel { id: 7 });

        assert_eq!(queue.recv().await, Some(ToNode::AuditAck { seq: 1 }));
        let next = timeout(Duration::from_secs(5), queue.recv()).await.unwrap();
        assert_eq!(next, Some(ToNode::Cancel { id: 7 }));
    }

    #[test]
    fn only_a_node_on_an_older_version_can_be_asked_to_update() {
        assert!(behind(Some("0.4.0"), "0.5.0"));
        assert!(behind(Some("0.5.0-rc.6"), "0.5.0-rc.7"));
        assert!(!behind(Some("0.5.0"), "0.5.0"));
        assert!(!behind(Some("0.6.0"), "0.5.0"));
        assert!(!behind(Some("dev"), "0.5.0"));
        assert!(!behind(None, "0.5.0"));
    }

    #[test]
    fn the_host_a_panel_was_reached_by_drops_its_port() {
        assert_eq!(host_of("hub.example.com:40125"), "hub.example.com");
        assert_eq!(host_of("hub.example.com"), "hub.example.com");
        assert_eq!(host_of("[2001:db8::1]:40125"), "2001:db8::1");
        assert_eq!(host_of("192.0.2.4:40125"), "192.0.2.4");
    }
}
