//! The SFTP server: SSH with Observer's own algorithm lists, logins by key checked by
//! `observer-app`, and each session's requests served from a `ConfinedTree` per server folder it
//! reaches, under the rules of its access's groups on that server. The SSH stack stays in this
//! crate.

mod handler;
mod pending;

use std::borrow::Cow;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use observer_app::{Files, Grant, Login};
use observer_domain::audit::{AuditAction, Outcome};
use observer_domain::files::Executed;
use observer_fxserver::cfg::ExecutedCache;
use observer_platform::ConfinedTree;
use observer_store::files::HostKeyRow;
use russh::keys::ssh_key::private::{Ed25519Keypair, KeypairData};
use russh::keys::ssh_key::{HashAlg, LineEnding};
use russh::keys::{Algorithm, EcdsaCurve, PrivateKey};
use russh::server::{Auth, ChannelOpenHandle, Msg, PublicKeyOffer, Server as _, Session, VerifiedPublicKey};
use russh::{Channel, ChannelId, MethodKind, MethodSet, Preferred, cipher, kex, mac};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;
use tokio_util::task::task_tracker::TaskTrackerToken;

/// How fingerprints are shown, as OpenSSH prints them.
pub const FINGERPRINT: HashAlg = HashAlg::Sha256;

/// How long a stop waits for the sessions to end, their unfinished uploads removed.
const SESSIONS_END: Duration = Duration::from_secs(10);
/// How long a connection has to log in, its handshake included.
const LOGIN_GRACE: Duration = Duration::from_mins(1);
/// How long it has to send its identification and finish the key exchange.
const HANDSHAKE_GRACE: Duration = Duration::from_secs(10);

/// The user key algorithms accepted, and the host key's.
const KEY_ALGORITHMS: [Algorithm; 3] = [
    Algorithm::Ed25519,
    Algorithm::Ecdsa {
        curve: EcdsaCurve::NistP256,
    },
    Algorithm::Ecdsa {
        curve: EcdsaCurve::NistP384,
    },
];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    App(#[from] observer_app::Error),
    #[error("the SFTP host key is unusable: {0}")]
    HostKey(String),
    #[error("the operating system gave no random bytes: {0}")]
    Random(getrandom::Error),
    #[error(transparent)]
    Ssh(#[from] russh::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// The server's Ed25519 key: the one stored, or a new one made from the OS random source at the
/// first start with SFTP on.
pub async fn host_key(files: &Files) -> Result<PrivateKey, Error> {
    let stored = if let Some(stored) = files.host_key().await? {
        stored
    } else {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).map_err(Error::Random)?;
        let key = PrivateKey::new(KeypairData::Ed25519(Ed25519Keypair::from_seed(&seed)), "observer")
            .map_err(|error| Error::HostKey(error.to_string()))?;
        let encoded = key
            .to_openssh(LineEnding::LF)
            .map_err(|error| Error::HostKey(error.to_string()))?;
        files
            .store_host_key(HostKeyRow {
                algorithm: key.algorithm().to_string(),
                private_key: encoded.as_bytes().to_vec(),
                fingerprint: key.fingerprint(HashAlg::Sha256).to_string(),
                created_at: jiff::Timestamp::now(),
            })
            .await?
    };
    let text = String::from_utf8(stored.private_key).map_err(|error| Error::HostKey(error.to_string()))?;
    PrivateKey::from_openssh(text).map_err(|error| Error::HostKey(error.to_string()))
}

/// The SSH configuration: Observer's algorithm lists, keys only, a fixed delay after a refusal.
pub fn config(host_key: PrivateKey) -> russh::server::Config {
    russh::server::Config {
        methods: MethodSet::from(&[MethodKind::PublicKey][..]),
        auth_rejection_time: Duration::from_secs(1),
        auth_rejection_time_initial: Some(Duration::from_secs(1)),
        max_auth_attempts: 10,
        inactivity_timeout: Some(Duration::from_mins(15)),
        keepalive_interval: Some(Duration::from_mins(1)),
        keepalive_max: 3,
        keys: vec![host_key],
        preferred: Preferred {
            kex: Cow::Borrowed(&[
                kex::MLKEM768X25519_SHA256,
                kex::CURVE25519,
                kex::CURVE25519_PRE_RFC_8731,
                kex::EXTENSION_SUPPORT_AS_SERVER,
                kex::EXTENSION_OPENSSH_STRICT_KEX_AS_SERVER,
            ]),
            key: Cow::Owned(KEY_ALGORITHMS.to_vec()),
            cipher: Cow::Borrowed(&[
                cipher::CHACHA20_POLY1305,
                cipher::AES_256_GCM,
                cipher::AES_128_GCM,
            ]),
            mac: Cow::Borrowed(&[mac::HMAC_SHA256_ETM, mac::HMAC_SHA512_ETM]),
            compression: Cow::Borrowed(&[russh::compression::NONE]),
            ..Preferred::default()
        },
        ..Default::default()
    }
}

/// Serves SFTP on `listener` until `stop` is cancelled. `refused` are Observer's own folders and
/// files: no session reaches them, wherever the server folder is. A connection over the caps of
/// connections not logged in yet is closed as it comes, and one that has not logged in a minute
/// after it came is ended.
pub async fn serve(
    listener: TcpListener,
    files: Files,
    host_key: PrivateKey,
    refused: Vec<PathBuf>,
    stop: CancellationToken,
) -> std::io::Result<()> {
    if let Err(error) = files.load_settings().await {
        tracing::warn!(%error, "the Files settings could not be read: their defaults apply");
    }
    let settings = files.settings_watch();
    let config = Arc::new(config(host_key));
    let sessions = TaskTracker::new();
    let pending = pending::Pending::default();
    let mut server = Server {
        files,
        refused: Arc::new(refused),
        sessions: sessions.clone(),
    };
    loop {
        let (socket, peer) = tokio::select! {
            () = stop.cancelled() => break,
            accepted = listener.accept() => match accepted {
                Ok(accepted) => accepted,
                Err(error) => {
                    // Out of file handles, or a connection reset before it was taken: the next
                    // one may pass.
                    tracing::warn!(%error, "SFTP could not take a connection");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    continue;
                }
            },
        };
        let caps = *settings.borrow();
        let Some(slot) = pending.take(Files::network(peer.ip()), &caps) else {
            drop(socket);
            continue;
        };
        if let Err(error) = socket.set_nodelay(true) {
            tracing::debug!(%error, "an SFTP connection keeps Nagle's algorithm");
        }
        let marks = Marks {
            logged_in: slot.logged_in.clone(),
            handshaken: slot.handshaken.clone(),
            evicted: slot.evicted.clone(),
        };
        let mut handler = server.new_client(Some(peer));
        handler.pending = Some(slot);
        tokio::spawn(connection(
            Arc::clone(&config),
            socket,
            handler,
            marks,
            stop.clone(),
        ));
    }
    // So that no rate wait outlives the stop, nor a write lands once the server said it stopped.
    server.files.end_sessions();
    sessions.close();
    if tokio::time::timeout(SESSIONS_END, sessions.wait()).await.is_err() {
        tracing::warn!("SFTP sessions are still ending");
    }
    Ok(())
}

/// What a connection did before it logged in, as its slot marks it.
struct Marks {
    logged_in: CancellationToken,
    handshaken: CancellationToken,
    evicted: CancellationToken,
}

/// Runs one connection until it ends, the server stops, another network needs its place, or its
/// time to finish the key exchange or to log in runs out.
async fn connection(
    config: Arc<russh::server::Config>,
    socket: tokio::net::TcpStream,
    handler: Connection,
    marks: Marks,
    stop: CancellationToken,
) {
    let started = tokio::time::Instant::now();
    let (handshake, login) = (started + HANDSHAKE_GRACE, started + LOGIN_GRACE);
    let session = tokio::select! {
        opened = tokio::time::timeout_at(handshake, russh::server::run_stream(config, socket, handler)) => {
            match opened {
                Ok(Ok(session)) => session,
                Ok(Err(error)) => {
                    tracing::debug!(%error, "an SFTP handshake failed");
                    return;
                }
                Err(_) => return,
            }
        }
        () = stop.cancelled() => return,
        () = marks.evicted.cancelled() => return,
    };
    let handle = session.handle();
    let reason = tokio::select! {
        ended = session => {
            if let Err(error) = ended {
                tracing::debug!(%error, "an SFTP connection ended with an error");
            }
            return;
        }
        () = stop.cancelled() => "the SFTP server is closing",
        () = marks.evicted.cancelled() => "too many connections are not logged in yet",
        () = deadline(handshake, &marks.handshaken) => "no key exchange in time",
        () = deadline(login, &marks.logged_in) => "no login in time",
    };
    let _ = handle
        .disconnect(
            russh::Disconnect::ByApplication,
            reason.to_owned(),
            "en".to_owned(),
        )
        .await;
}

/// Ends at `at` unless `done` was marked by then; never after it was.
async fn deadline(at: tokio::time::Instant, done: &CancellationToken) {
    tokio::time::sleep_until(at).await;
    if done.is_cancelled() {
        std::future::pending::<()>().await;
    }
}

#[derive(Clone)]
struct Server {
    files: Files,
    refused: Arc<Vec<PathBuf>>,
    sessions: TaskTracker,
}

impl russh::server::Server for Server {
    type Handler = Connection;

    fn new_client(&mut self, peer: Option<SocketAddr>) -> Connection {
        Connection {
            files: self.files.clone(),
            refused: Arc::clone(&self.refused),
            ip: peer.map_or(IpAddr::from([0, 0, 0, 0]), |peer| peer.ip()),
            grant: None,
            channel: None,
            session: self.sessions.token(),
            pending: None,
        }
    }
}

struct Connection {
    files: Files,
    refused: Arc<Vec<PathBuf>>,
    ip: IpAddr,
    grant: Option<Grant>,
    channel: Option<Channel<Msg>>,
    session: TaskTrackerToken,
    /// Counts the connection among those not logged in yet, until it logs in.
    pending: Option<pending::Slot>,
}

// The trait's methods are async; the refusals answer at once.
#[allow(clippy::unused_async_trait_impl)]
impl russh::server::Handler for Connection {
    type Error = Error;

    async fn authentication_banner(&mut self) -> Result<Option<String>, Error> {
        // The key exchange is done once the client asks to log in.
        if let Some(slot) = &self.pending {
            slot.handshaken.cancel();
        }
        Ok(None)
    }

    async fn auth_publickey_offered(&mut self, user: &str, offer: PublicKeyOffer<'_>) -> Result<Auth, Error> {
        if !KEY_ALGORITHMS.contains(offer.algorithm) {
            return Ok(Auth::reject());
        }
        let fingerprint = offer.public_key.fingerprint(HashAlg::Sha256).to_string();
        let known = self.files.key_registered(user.to_owned(), fingerprint).await?;
        Ok(if known { Auth::Accept } else { Auth::reject() })
    }

    async fn auth_publickey(&mut self, user: &str, key: VerifiedPublicKey<'_>) -> Result<Auth, Error> {
        let fingerprint = key.public_key.fingerprint(HashAlg::Sha256).to_string();
        match self.files.login(user.to_owned(), fingerprint, self.ip).await? {
            Login::Granted(grant) => {
                self.grant = Some(grant);
                if let Some(slot) = self.pending.take() {
                    slot.logged_in();
                }
                Ok(Auth::Accept)
            }
            Login::Refused | Login::Failed | Login::Locked | Login::NoServer => Ok(Auth::reject()),
        }
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _session: &mut Session,
    ) -> Result<(), Error> {
        // One SFTP channel per connection; a second open is refused when `reply` drops.
        if self.channel.is_none() && self.grant.is_some() {
            self.channel = Some(channel);
            reply.accept().await;
        }
        Ok(())
    }

    async fn subsystem_request(
        &mut self,
        id: ChannelId,
        name: &str,
        session: &mut Session,
    ) -> Result<(), Error> {
        let (Some(grant), "sftp") = (self.grant.clone(), name) else {
            refuse(session, id);
            return Ok(());
        };
        let Some(channel) = self.channel.take() else {
            refuse(session, id);
            return Ok(());
        };
        let sites = grant.sites.clone();
        let refused = Arc::clone(&self.refused);
        let opened = tokio::task::spawn_blocking(move || {
            sites
                .into_iter()
                .map(|site| {
                    let root = Path::new(&site.root);
                    let tree = ConfinedTree::open(root)?;
                    let refused: Vec<PathBuf> = refused
                        .iter()
                        .cloned()
                        .chain(site.others.iter().map(|other| PathBuf::from(&other.root)))
                        .collect();
                    let refused = observer_app::paths_inside(root, &refused);
                    let chains = std::iter::once((root.to_path_buf(), site.cfg_file.clone()))
                        .chain(
                            site.others
                                .iter()
                                .map(|other| (PathBuf::from(&other.root), other.cfg_file.clone())),
                        )
                        .map(|(data, cfg_file)| Mutex::new(ExecutedCache::new(data, cfg_file)))
                        .collect();
                    Ok(handler::Reached {
                        tree: Arc::new(tree),
                        refused,
                        chains: Arc::new(chains),
                        executed: Executed::unknown(),
                        site,
                    })
                })
                .collect::<std::io::Result<Vec<_>>>()
        })
        .await
        .map_err(std::io::Error::other)?;
        let reached = match opened {
            Ok(reached) => reached,
            Err(error) => {
                tracing::warn!(%error, "a server folder cannot be opened for SFTP");
                refuse(session, id);
                return Ok(());
            }
        };
        session
            .channel_success(id)
            .map_err(|error| Error::Io(std::io::Error::other(error.to_string())))?;
        let live = self.files.open_session(&grant, self.ip);
        let servers: Vec<&str> = grant.sites.iter().map(|site| site.server.as_str()).collect();
        let only = (servers.len() == 1).then(|| servers[0]);
        if let Err(error) = self
            .files
            .record_session(
                &grant,
                only,
                self.ip.to_string(),
                AuditAction::FileSessionOpened,
                Outcome::Success,
                grant.login.clone(),
                serde_json::json!({ "servers": servers }),
            )
            .await
        {
            tracing::error!(%error, "an SFTP audit entry could not be written");
        }
        let watch = CancellationToken::new();
        tokio::spawn(revoke_on_change(
            self.files.clone(),
            grant.clone(),
            self.ip,
            session.handle(),
            watch.clone(),
            live.end.clone(),
        ));
        let handler = handler::Sftp::new(
            self.files.clone(),
            grant,
            self.ip.to_string(),
            reached,
            watch.drop_guard(),
            self.session.clone(),
            live,
        );
        russh_sftp::server::run(channel.into_stream(), handler).await;
        Ok(())
    }

    async fn exec_request(
        &mut self,
        id: ChannelId,
        _data: &[u8],
        session: &mut Session,
    ) -> Result<(), Error> {
        refuse(session, id);
        Ok(())
    }

    async fn shell_request(&mut self, id: ChannelId, session: &mut Session) -> Result<(), Error> {
        refuse(session, id);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    async fn pty_request(
        &mut self,
        id: ChannelId,
        _term: &str,
        _columns: u32,
        _rows: u32,
        _width: u32,
        _height: u32,
        _modes: &[(russh::Pty, u32)],
        session: &mut Session,
    ) -> Result<(), Error> {
        refuse(session, id);
        Ok(())
    }

    async fn env_request(
        &mut self,
        id: ChannelId,
        _name: &str,
        _value: &str,
        session: &mut Session,
    ) -> Result<(), Error> {
        refuse(session, id);
        Ok(())
    }
}

/// How often a session checks its access again, for changes made from the command line, which
/// no in-process signal reports.
const RECHECK: Duration = Duration::from_secs(15);

/// Ends the session once its access changes: a group or a rule, a key removed, the access
/// disabled or expired, a server removed or its folder moved; or once a manager of file access
/// closes it (`closed`).
async fn revoke_on_change(
    files: Files,
    grant: Grant,
    ip: IpAddr,
    handle: russh::server::Handle,
    session: CancellationToken,
    closed: CancellationToken,
) {
    let mut changes = files.changes();
    let mut accounts = files.account_changes();
    let mut servers = files.server_changes();
    let mut recheck = tokio::time::interval(RECHECK);
    recheck.tick().await;
    loop {
        tokio::select! {
            () = session.cancelled() => return,
            () = closed.cancelled() => {
                tracing::info!(login = %grant.login, "an SFTP session was closed");
                let _ = handle
                    .disconnect(
                        russh::Disconnect::ByApplication,
                        "closed by a manager of file access".to_owned(),
                        "en".to_owned(),
                    )
                    .await;
                return;
            }
            signal = changes.changed() => {
                if signal.is_err() {
                    return;
                }
            }
            signal = accounts.changed() => {
                if signal.is_err() {
                    return;
                }
            }
            () = server_changed(servers.as_mut()) => {}
            _ = recheck.tick() => {}
        }
        match files.still_granted(&grant, ip).await {
            Ok(true) => {}
            Ok(false) => {
                tracing::info!(login = %grant.login, "an SFTP session ended: its access changed");
                // So that its rate waits end with it.
                closed.cancel();
                let _ = handle
                    .disconnect(
                        russh::Disconnect::ByApplication,
                        "access changed, reconnect".to_owned(),
                        "en".to_owned(),
                    )
                    .await;
                return;
            }
            Err(error) => tracing::warn!(%error, "an SFTP session's access could not be checked again"),
        }
    }
}

/// Ends once a server is added, renamed, moved or removed, or launch settings are saved; never
/// without the servers to follow.
async fn server_changed(
    servers: Option<&mut (tokio::sync::watch::Receiver<()>, tokio::sync::watch::Receiver<()>)>,
) {
    let Some((registry, launch)) = servers else {
        return std::future::pending().await;
    };
    let changed = tokio::select! {
        changed = registry.changed() => changed,
        changed = launch.changed() => changed,
    };
    if changed.is_err() {
        std::future::pending::<()>().await;
    }
}

/// Removes the temporary upload files a crash left, each under the root it was made in, and
/// forgets them. Only an exact upload name is removed, never through a link.
pub async fn sweep_uploads(files: &Files) -> Result<(), Error> {
    for upload in files.uploads().await? {
        let name = upload.name.clone();
        let folder = upload.folder.clone();
        let root = upload.root.clone();
        let removed = tokio::task::spawn_blocking(move || {
            if !name.starts_with(observer_domain::files::UPLOAD_PREFIX) {
                return Ok(());
            }
            let tree = ConfinedTree::open(Path::new(&root)).map_err(observer_platform::TreeError::Io)?;
            let folder =
                observer_platform::RelativePath::new(folder.split('/').filter(|part| !part.is_empty()))
                    .map_err(|_| observer_platform::TreeError::Escaped)?;
            match tree.remove_file(&tree.open_folder(&folder)?, &name) {
                Ok(()) | Err(observer_platform::TreeError::NotFound) => Ok(()),
                Err(error) => Err(error),
            }
        })
        .await
        .map_err(std::io::Error::other)?;
        if let Err(error) = removed {
            tracing::warn!(%error, root = %upload.root, "a temporary upload file could not be removed");
        }
        files.forget_upload(upload.id).await?;
    }
    Ok(())
}

/// Answers a channel request with a failure, so that a client never waits for a reply.
fn refuse(session: &mut Session, id: ChannelId) {
    let _ = session.channel_failure(id);
}
