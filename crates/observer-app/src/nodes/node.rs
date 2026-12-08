//! This Observer as a node: the hub it paired with, its own key, what it lets the hub do, and the
//! state of its link. The link itself runs in `observer-web`, which answers the hub's requests
//! through the API's own routes.

use std::path::PathBuf;
use std::sync::{Arc, PoisonError};

use jiff::Timestamp;
use observer_domain::audit::{ActorKind, AuditAction, AuditEntry, Outcome as AuditOutcome};
use observer_domain::bans::HubBan;
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::nodes::{HubLinkState, NodeHub, NodeLink, NodePair, NodeSettings};
use observer_link::handshake::{
    self, Challenge, Exchange, LIMIT, Opening, Outcome, Proof, Purpose, Refusal, Side, pairing_subject,
};
use observer_link::keys::{self, Identity, PublicKey};
use observer_link::pairing::{HubUrl, Pairing};
use observer_link::socket::{self, Receiver, Sender, Socket};
use observer_link::wire::{AuditCopy, ToHub, ToNode};
use observer_link::{decode, encode, sha256};
use observer_store::{Database, audit, nodes, settings};
use serde_json::json;
use tokio::sync::{Mutex as AsyncMutex, watch};
use tracing::warn;

use super::{NODE_FOLDER, NODE_KEY_FILE, unreachable, wrong_certificate};
use crate::audit::Record;
use crate::{Caller, Clock, Error};

const HOST_CODE: &str = "node.host_code";
const LOOPBACK_PANEL: &str = "node.loopback_panel";

pub struct NodeSetup {
    pub db: Database,
    pub clock: Clock,
    pub data_dir: PathBuf,
    /// Observer's version, which the hub must run too.
    pub version: String,
}

/// The link's state, as the panel shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LinkView {
    state: HubLinkState,
    since: Option<Timestamp>,
    error: Option<ErrorCode>,
}

#[derive(Clone)]
pub struct Node {
    inner: Arc<Inner>,
}

struct Inner {
    db: Database,
    clock: Clock,
    key_file: PathBuf,
    version: String,
    link: watch::Sender<LinkView>,
    settings: watch::Sender<NodeSettings>,
    /// Bumped as the node pairs or unpairs: the link starts over.
    paired: watch::Sender<u64>,
    /// One pairing or unpairing at a time.
    pairing: AsyncMutex<()>,
    /// The hub's version, the account there that asked this node to run it, and where the hub
    /// answered from, once the hub proved its key and turned the node away for its version.
    update: std::sync::Mutex<Option<HubUpdate>>,
}

/// The hub's request to run its version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HubUpdate {
    pub version: String,
    /// The hub's account that asked.
    pub by: String,
    pub hub: std::net::IpAddr,
}

/// A link through its handshake: numbered frames from here on.
pub struct Opened {
    pub sender: Sender<ToHub>,
    pub receiver: Receiver<ToNode>,
    pub hub: std::net::SocketAddr,
}

impl Node {
    pub async fn load(setup: NodeSetup) -> Result<Self, Error> {
        let settings = setup.db.read(read_settings).await?;
        Ok(Self {
            inner: Arc::new(Inner {
                db: setup.db,
                clock: setup.clock,
                key_file: setup.data_dir.join(NODE_FOLDER).join(NODE_KEY_FILE),
                version: setup.version,
                link: watch::Sender::new(LinkView {
                    state: HubLinkState::Offline,
                    since: None,
                    error: None,
                }),
                settings: watch::Sender::new(settings),
                paired: watch::Sender::new(0),
                pairing: AsyncMutex::new(()),
                update: std::sync::Mutex::default(),
            }),
        })
    }

    pub async fn view(&self) -> Result<NodeLink, Error> {
        let (row, pending) = self
            .inner
            .db
            .read(|conn| -> Result<_, Error> {
                let row = nodes::hub(conn)?;
                let pending = if row.is_some() {
                    nodes::pending_audit(conn)?
                } else {
                    0
                };
                Ok((row, pending))
            })
            .await?;
        let link = self.inner.link.borrow().clone();
        let hub = row.map(|row| NodeHub {
            url: row.url,
            node: row.node_id,
            hub_key: PublicKey::from_bytes(row.hub_key).fingerprint(),
            pinned_certificate: row.certificate.is_some(),
            paired_at: row.paired_at,
            link: link.state,
            since: link.since,
            error: link.error,
            audit_pending: u64::try_from(pending).unwrap_or(0),
        });
        Ok(NodeLink {
            hub,
            settings: *self.inner.settings.borrow(),
        })
    }

    /// What the owner lets the hub do, as it changes.
    pub fn settings(&self) -> watch::Receiver<NodeSettings> {
        self.inner.settings.subscribe()
    }

    /// Changes as the node pairs or unpairs.
    pub fn pairings(&self) -> watch::Receiver<u64> {
        self.inner.paired.subscribe()
    }

    pub async fn change_settings(&self, caller: &Caller, changed: NodeSettings) -> Result<NodeLink, Error> {
        let before = *self.inner.settings.borrow();
        let record = Record::by(caller, AuditAction::NodeSettingsChanged).details(json!({
            "before": before,
            "after": changed,
        }));
        let now = self.inner.clock.now();
        self.inner
            .db
            .write(move |tx| -> Result<_, Error> {
                settings::set(tx, HOST_CODE, if changed.host_code { "1" } else { "0" })?;
                settings::set(tx, LOOPBACK_PANEL, if changed.loopback_panel { "1" } else { "0" })?;
                record.write(tx, now)?;
                Ok(())
            })
            .await?;
        self.inner.settings.send_replace(changed);
        self.view().await
    }

    /// Pairs with the hub the string names: proves its key and the code to the hub, has the hub
    /// prove the key the string gives, then keeps a key of its own for this hub.
    /// `caller` is `None` from the command line on the host.
    pub async fn pair(&self, caller: Option<&Caller>, pair: NodePair) -> Result<NodeLink, Error> {
        let pairing = Pairing::decode(&pair.pairing).map_err(|_| Error::from(ErrorCode::InvalidPairing))?;
        let _one = self.inner.pairing.lock().await;
        if self.inner.db.read(nodes::hub).await?.is_some() {
            return Err(ErrorCode::NodeAlreadyPaired.into());
        }
        let identity = Identity::generate().map_err(|_| Error::from(ErrorCode::Internal))?;
        let node = self.exchange_pairing(caller, &pairing, &identity).await?;
        if node != pairing.node {
            return Err(ErrorCode::HubIdentityMismatch.into());
        }

        // A key left by an unpairing that failed halfway is no one's any more.
        keys::forget(&self.inner.key_file).map_err(|error| io(&error))?;
        identity.save(&self.inner.key_file).map_err(|error| io(&error))?;
        let record = by(caller, AuditAction::HubPaired)
            .target(pairing.url.to_string())
            .details(json!({
                "node": node,
                "hubKey": pairing.hub_key.fingerprint(),
                "key": identity.public().fingerprint(),
            }));
        let row = nodes::HubRow {
            url: pairing.url.to_string(),
            node_id: node,
            hub_key: pairing.hub_key.bytes(),
            certificate: pairing.certificate,
            node_key: identity.public().bytes(),
            paired_at: self.inner.clock.now(),
            audit_acked: 0,
        };
        let now = self.inner.clock.now();
        self.inner
            .db
            .write(move |tx| -> Result<_, Error> {
                // The hub copies what happens from the pairing on, this entry first.
                let latest = audit::latest_id(tx)?.unwrap_or(0);
                nodes::set_hub(
                    tx,
                    &nodes::HubRow {
                        audit_acked: latest,
                        ..row
                    },
                )?;
                record.write(tx, now)?;
                Ok(())
            })
            .await?;
        self.set_link(HubLinkState::Connecting, None);
        self.inner.paired.send_modify(|count| *count += 1);
        self.view().await
    }

    async fn exchange_pairing(
        &self,
        caller: Option<&Caller>,
        pairing: &Pairing,
        identity: &Identity,
    ) -> Result<String, Error> {
        let mut socket = socket::connect(&pairing.url, pairing.certificate)
            .await
            .map_err(|error| refused_connection(&error))?;
        let node_nonce = handshake::nonce().map_err(|_| Error::from(ErrorCode::Internal))?;
        let node_key = identity.public();
        socket
            .send(&Opening::Pair {
                code: encode(&pairing.code),
                node_key: node_key.encoded(),
                nonce: encode(&node_nonce),
                version: self.inner.version.clone(),
            })
            .await
            .map_err(|error| unreachable(&error))?;
        let (connection, hub_nonce, signature) = match receive(&mut socket).await? {
            Challenge::Challenge {
                connection,
                nonce,
                signature,
                ..
            } => (connection, nonce, signature),
            Challenge::Refused { .. } => return Err(ErrorCode::PairingRefused.into()),
        };
        let (Some(connection), Some(hub_nonce)) = (decode::<16>(&connection), decode::<32>(&hub_nonce))
        else {
            return Err(ErrorCode::HubIdentityMismatch.into());
        };
        let exchange = Exchange {
            purpose: Purpose::Pair,
            connection,
            node_nonce,
            hub_nonce,
        };
        let subject = pairing_subject(&sha256(&pairing.code), &node_key);
        if !exchange.verifies(&pairing.hub_key, Side::Hub, &subject, &signature) {
            self.refused_hub(caller, &pairing.url).await;
            return Err(ErrorCode::HubIdentityMismatch.into());
        }
        socket
            .send(&Proof {
                signature: exchange.sign(identity, Side::Node, &subject),
            })
            .await
            .map_err(|error| unreachable(&error))?;
        let outcome = match receive::<Outcome>(&mut socket).await? {
            Outcome::Welcome { node } => Ok(node),
            Outcome::Refused { .. } => Err(ErrorCode::PairingRefused.into()),
        };
        socket.close().await;
        outcome
    }

    /// Forgets the hub and this node's key: the link closes, and only a new pairing brings it back.
    pub async fn unpair(&self, caller: Option<&Caller>) -> Result<NodeLink, Error> {
        let _one = self.inner.pairing.lock().await;
        let record = by(caller, AuditAction::HubUnpaired);
        let now = self.inner.clock.now();
        let removed = self
            .inner
            .db
            .write(move |tx| -> Result<_, Error> {
                let hub = nodes::hub(tx)?;
                if let Some(hub) = &hub {
                    nodes::clear_hub(tx)?;
                    // No hub lifts or changes them any more: they become this Observer's own.
                    let kept = observer_store::bans::keep_from_hub(tx)?;
                    record
                        .target(&hub.url)
                        .details(json!({ "bansKept": kept }))
                        .write(tx, now)?;
                }
                Ok(hub.is_some())
            })
            .await?;
        if !removed {
            return Err(ErrorCode::NodeNotPaired.into());
        }
        keys::forget(&self.inner.key_file).map_err(|error| io(&error))?;
        self.set_link(HubLinkState::Offline, None);
        self.inner.paired.send_modify(|count| *count += 1);
        self.view().await
    }

    /// Opens the link to the hub this node paired with and proves both keys. `Ok(None)` when it is
    /// not paired, or its key is not the one the hub knows.
    pub async fn open(&self) -> Result<Option<Opened>, Error> {
        let Some(hub) = self.inner.db.read(nodes::hub).await? else {
            return Ok(None);
        };
        let identity = match Identity::load(&self.inner.key_file) {
            Ok(Some(identity)) if identity.public().bytes() == hub.node_key => identity,
            Ok(_) => {
                // A database restored without its key file: the hub knows a key this node lost.
                self.set_link(HubLinkState::Revoked, Some(ErrorCode::NodeNotPaired));
                return Ok(None);
            }
            Err(error) => {
                warn!(%error, "the node's key cannot be read");
                self.set_link(HubLinkState::Revoked, Some(ErrorCode::NodeNotPaired));
                return Ok(None);
            }
        };
        let url = HubUrl::parse(&hub.url).ok_or_else(|| Error::from(ErrorCode::InvalidPairing))?;
        let hub_key = PublicKey::from_bytes(hub.hub_key);
        // Read apart: the borrow must end before the write that follows takes the lock.
        let error = self.inner.link.borrow().error;
        self.set_link(HubLinkState::Connecting, error);
        let mut socket = socket::connect(&url, hub.certificate)
            .await
            .map_err(|error| refused_connection(&error))?;
        let node_nonce = handshake::nonce().map_err(|_| Error::from(ErrorCode::Internal))?;
        socket
            .send(&Opening::Hello {
                node: hub.node_id.clone(),
                nonce: encode(&node_nonce),
                version: self.inner.version.clone(),
            })
            .await
            .map_err(|error| unreachable(&error))?;
        let (connection, hub_nonce, signature) = match receive(&mut socket).await? {
            Challenge::Challenge {
                connection,
                nonce,
                signature,
                ..
            } => (connection, nonce, signature),
            Challenge::Refused { reason } => return Err(self.refusal(&reason)),
        };
        let (Some(connection), Some(hub_nonce)) = (decode::<16>(&connection), decode::<32>(&hub_nonce))
        else {
            return Err(ErrorCode::HubIdentityMismatch.into());
        };
        let exchange = Exchange {
            purpose: Purpose::Connect,
            connection,
            node_nonce,
            hub_nonce,
        };
        if !exchange.verifies(&hub_key, Side::Hub, hub.node_id.as_bytes(), &signature) {
            self.refused_hub(None, &url).await;
            return Err(ErrorCode::HubIdentityMismatch.into());
        }
        socket
            .send(&Proof {
                signature: exchange.sign(&identity, Side::Node, hub.node_id.as_bytes()),
            })
            .await
            .map_err(|error| unreachable(&error))?;
        match receive::<Outcome>(&mut socket).await? {
            Outcome::Welcome { .. } => {}
            Outcome::Refused { reason } => {
                // Past the hub's signature: what it asks now comes from the hub this node paired with.
                if let Refusal::Version {
                    expected,
                    update: Some(by),
                } = &reason
                {
                    *self.inner.update.lock().unwrap_or_else(PoisonError::into_inner) = Some(HubUpdate {
                        version: expected.clone(),
                        by: by.clone(),
                        hub: socket.peer.ip(),
                    });
                }
                return Err(self.refusal(&reason));
            }
        }
        let peer = socket.peer;
        let (sender, receiver) = socket.numbered();
        self.set_link(HubLinkState::Online, None);
        Ok(Some(Opened {
            sender,
            receiver,
            hub: peer,
        }))
    }

    /// What a refusal of the hub means for the link.
    fn refusal(&self, reason: &Refusal) -> Error {
        match reason {
            Refusal::Version { expected, .. } => {
                self.set_link(HubLinkState::Outdated, Some(ErrorCode::NodeOutdated));
                ApiError::new(ErrorCode::NodeOutdated)
                    .with("version", self.inner.version.clone())
                    .with("expected", expected.clone())
                    .into()
            }
            Refusal::Unknown | Refusal::Signature => {
                self.set_link(HubLinkState::Revoked, Some(ErrorCode::NodeNotPaired));
                ErrorCode::NodeNotPaired.into()
            }
            Refusal::Pairing => ErrorCode::PairingRefused.into(),
            Refusal::Connected | Refusal::Unavailable => ApiError::new(ErrorCode::HubUnreachable)
                .with("reason", "busy")
                .into(),
        }
    }

    async fn refused_hub(&self, caller: Option<&Caller>, url: &HubUrl) {
        let record = by(caller, AuditAction::HubSignatureRefused)
            .target(url.to_string())
            .outcome(AuditOutcome::Denied);
        let now = self.inner.clock.now();
        if let Err(error) = self
            .inner
            .db
            .write(move |tx| -> Result<_, Error> { Ok(record.write(tx, now)?) })
            .await
        {
            warn!(%error, "cannot audit a hub that did not prove its key");
        }
    }

    /// The link's state, as the connection that runs it learns it.
    pub fn set_link(&self, state: HubLinkState, error: Option<ErrorCode>) {
        let now = self.inner.clock.now();
        self.inner.link.send_if_modified(|link| {
            let changed = link.state != state || link.error != error;
            if link.state != state {
                link.since = Some(now);
            }
            link.state = state;
            link.error = error;
            changed
        });
    }

    /// The audit entries the hub has not acknowledged, from `after` on, oldest first.
    pub async fn audit_after(&self, after: i64, limit: u32) -> Result<Vec<AuditCopy>, Error> {
        let entries = self
            .inner
            .db
            .read(move |conn| audit::after(conn, after, limit))
            .await?;
        Ok(entries.into_iter().map(copy).collect())
    }

    /// The key the hub knows for this node, while it is paired: a pairing or an unpairing from
    /// the command line, another process, changes it under a running link.
    pub async fn paired_key(&self) -> Result<Option<[u8; 32]>, Error> {
        Ok(self.inner.db.read(nodes::hub).await?.map(|hub| hub.node_key))
    }

    /// The last entry the hub acknowledged.
    pub async fn acknowledged(&self) -> Result<i64, Error> {
        Ok(self
            .inner
            .db
            .read(nodes::hub)
            .await?
            .map_or(0, |hub| hub.audit_acked))
    }

    pub async fn acknowledge(&self, seq: i64) -> Result<(), Error> {
        Ok(self.inner.db.write(move |tx| nodes::acknowledge(tx, seq)).await?)
    }

    pub fn version(&self) -> &str {
        &self.inner.version
    }

    /// Takes every ban the hub holds on every server, as one: what it no longer holds is lifted.
    /// Returns the codes added or brought back, which each server enforces on who plays now.
    pub async fn take_bans(&self, bans: Vec<HubBan>) -> Result<Vec<String>, Error> {
        let bans: Vec<HubBan> = bans.into_iter().filter_map(HubBan::checked).collect();
        let now = self.inner.clock.now();
        let taken = self
            .inner
            .db
            .write(move |tx| -> Result<_, Error> {
                let taken = observer_store::bans::take_from_hub(tx, &bans, now)?;
                if !taken.added.is_empty() || !taken.changed.is_empty() || taken.lifted > 0 {
                    Record::operator(ActorKind::Hub, AuditAction::HubBansReceived)
                        .details(json!({
                            "added": taken.added.len(),
                            "changed": taken.changed.len(),
                            "lifted": taken.lifted,
                            "clashing": taken.clashing,
                        }))
                        .write(tx, now)?;
                }
                Ok(taken)
            })
            .await?;
        if taken.clashing > 0 {
            warn!(
                count = taken.clashing,
                "some of the hub's bans have the code of a ban made here"
            );
        }
        Ok(taken.added.into_iter().chain(taken.changed).collect())
    }

    /// The hub's request to run its version, once: the link hands it to the updates.
    pub fn take_update(&self) -> Option<HubUpdate> {
        self.inner
            .update
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// The hub's user that asked for an update, as the updates audit them.
    pub fn hub_caller(update: &HubUpdate) -> Caller {
        Caller::relayed(
            0,
            &update.by,
            true,
            observer_domain::permissions::Permissions::all(),
            None,
            None,
            crate::Client::new(update.hub, Some("observer-hub")),
        )
    }

    /// Audits that this node did not run the version its hub asked for; `details` say why.
    pub async fn refuse_update(&self, update: &HubUpdate, details: serde_json::Value) {
        let record = Record::by(&Self::hub_caller(update), AuditAction::NodeUpdateRefused)
            .target(update.version.clone())
            .outcome(AuditOutcome::Denied)
            .details(details);
        let now = self.inner.clock.now();
        if let Err(error) = self
            .inner
            .db
            .write(move |tx| -> Result<_, Error> { Ok(record.write(tx, now)?) })
            .await
        {
            warn!(%error, "cannot audit an update the hub asked for");
        }
    }
}

/// By the panel's user, or by the command line on the host.
fn by(caller: Option<&Caller>, action: AuditAction) -> Record {
    match caller {
        Some(caller) => Record::by(caller, action),
        None => Record::operator(ActorKind::Cli, action),
    }
}

fn read_settings(conn: &observer_store::Connection) -> Result<NodeSettings, Error> {
    let defaults = NodeSettings::default();
    let flag = |key: &str, default: bool| -> Result<bool, Error> {
        Ok(settings::get(conn, key)?.map_or(default, |value| value == "1"))
    };
    Ok(NodeSettings {
        host_code: flag(HOST_CODE, defaults.host_code)?,
        loopback_panel: flag(LOOPBACK_PANEL, defaults.loopback_panel)?,
    })
}

async fn receive<T: serde::de::DeserializeOwned>(socket: &mut Socket) -> Result<T, Error> {
    socket.receive(LIMIT).await.map_err(|error| unreachable(&error))
}

fn refused_connection(error: &observer_link::LinkError) -> Error {
    if wrong_certificate(error) {
        ErrorCode::HubIdentityMismatch.into()
    } else {
        unreachable(error)
    }
}

fn io(error: &observer_link::LinkError) -> Error {
    Error::Io(std::io::Error::other(error.to_string()))
}

fn copy(entry: AuditEntry) -> AuditCopy {
    AuditCopy {
        seq: entry.id,
        at: entry.at,
        actor_kind: entry.actor_kind.as_str().to_owned(),
        actor_id: entry.actor_id,
        actor_name: entry.actor_name,
        ip: entry.ip,
        user_agent: entry.user_agent,
        action: entry.action.as_str().to_owned(),
        target: entry.target,
        outcome: entry.outcome.as_str().to_owned(),
        details: entry.details,
        server: entry.server,
    }
}
