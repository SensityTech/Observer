//! The owner's LiveKit server, which carries the player views. Observer keeps its address, API key
//! and secret, signs the tokens a watched player's game publishes with and a viewer's panel
//! subscribes with, each for one room and minutes, and closes a room, or puts a viewer out of it,
//! through LiveKit's room API. The secret never leaves Observer.

mod rooms;
#[cfg(test)]
mod tests;
mod token;

use std::sync::Arc;
use std::time::Duration;

use observer_domain::audit::AuditAction;
use observer_domain::backups::Secret;
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::livekit::{LiveKitJoin, LiveKitSettings, LiveKitSettingsRequest};
use observer_store::Database;
use observer_store::livekit::{self as store, LiveKitRow};
use reqwest::Url;
use serde_json::json;
use tokio::sync::watch;
use tokio_util::task::TaskTracker;
use tracing::warn;

pub(crate) use self::rooms::Failure;
use self::rooms::Rooms;
use self::token::{Claims, VideoGrant};
use crate::audit::Record;
use crate::{Caller, Clock, Error};

/// How long a token lets its holder join its room. LiveKit gives a connected participant fresh
/// tokens of its own, each valid as long, and revokes none unless its `token_revocation` is on: a
/// viewer put out could come back with theirs until it expires, while someone else keeps the view's
/// room open.
const TOKEN_FOR: Duration = Duration::from_mins(10);
const MAX_URL_BYTES: usize = 512;
const MAX_KEY_BYTES: usize = 128;
const MAX_SECRET_BYTES: usize = 256;

/// Who joins a view's room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// The watched player's game, which publishes its view and receives nothing.
    Publisher,
    /// A member of the staff, who receives the view, publishes nothing, and is seen by no one.
    Viewer,
}

/// The server with its secret, as the tokens and the room API need it.
#[derive(Debug)]
struct Credentials {
    url: String,
    api_key: String,
    secret: Secret,
}

/// A view's room, with the server it was opened on: the owner may save another one, or forget it,
/// while the view goes on.
#[derive(Debug, Clone)]
pub(crate) struct Room {
    pub name: String,
    server: Arc<Credentials>,
}

#[cfg(test)]
impl Room {
    /// On a server that no one reaches.
    pub(crate) fn nowhere(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            server: Arc::new(Credentials {
                url: "wss://live.example.com".to_owned(),
                api_key: "key".to_owned(),
                secret: Secret::new("secret"),
            }),
        }
    }
}

#[derive(Clone)]
pub struct LiveKit {
    inner: Arc<Inner>,
}

struct Inner {
    db: Database,
    clock: Clock,
    rooms: Rooms,
    /// What the panel's pages may connect to for the server, once there is one.
    sources: watch::Sender<Option<String>>,
    tasks: TaskTracker,
}

impl LiveKit {
    pub fn new(db: Database, clock: Clock) -> Result<Self, Error> {
        let rooms = Rooms::new().map_err(|error| Error::Client(error.to_string()))?;
        Ok(Self {
            inner: Arc::new(Inner {
                db,
                clock,
                rooms,
                sources: watch::channel(None).0,
                tasks: TaskTracker::new(),
            }),
        })
    }

    /// Reads the server saved before this start.
    pub async fn load(&self) -> Result<(), Error> {
        let row = self.inner.db.read(store::get).await?;
        self.inner
            .sources
            .send_replace(row.as_ref().and_then(|row| connect_sources(&row.url)));
        Ok(())
    }

    /// The owner's server, without its secret.
    pub async fn settings(&self) -> Result<Option<LiveKitSettings>, Error> {
        let row = self.inner.db.read(store::get).await?;
        Ok(row.map(view))
    }

    /// Whether a server is set up: the player views cannot begin without one.
    pub fn configured(&self) -> bool {
        self.inner.sources.borrow().is_some()
    }

    /// What the panel's `connect-src` adds for the server: its websocket's origin and the HTTP
    /// origin LiveKit's client checks a refused connection against.
    pub fn connect_sources(&self) -> Option<String> {
        self.inner.sources.borrow().clone()
    }

    /// Sets up the server, after checking with it that it takes the key and the secret.
    pub async fn save_settings(
        &self,
        caller: &Caller,
        request: LiveKitSettingsRequest,
    ) -> Result<LiveKitSettings, Error> {
        let url = check_url(&request.url)?;
        let api_key = check_key(&request.api_key)?;
        let secret = request.api_secret.as_ref().map(check_secret).transpose()?;
        let secret_changed = secret.is_some();
        let secret = match secret {
            Some(secret) => secret,
            None => self
                .inner
                .db
                .read(store::secret)
                .await?
                .ok_or_else(|| invalid("apiSecret"))?,
        };
        let credentials = Credentials {
            url: url.clone(),
            api_key: api_key.clone(),
            secret: secret.clone(),
        };
        self.inner
            .rooms
            .list(&credentials, self.admin(&credentials, VideoGrant::list()))
            .await
            .map_err(unavailable)?;

        let record = Record::by(caller, AuditAction::LivekitSettingsChanged);
        let now = self.inner.clock.now();
        let version = request.version;
        let row = self
            .inner
            .db
            .write(move |tx| -> Result<_, Error> {
                let previous = store::get(tx)?;
                if let Some(previous) = &previous
                    && version != Some(previous.version)
                {
                    return Err(ErrorCode::Conflict.into());
                }
                let row = LiveKitRow {
                    url,
                    api_key,
                    version: previous.as_ref().map_or(1, |previous| previous.version + 1),
                    updated_at: now,
                };
                store::save(tx, &row, &secret)?;
                record
                    .details(json!({
                        "url": row.url,
                        "apiKey": row.api_key,
                        "apiSecretChanged": secret_changed,
                    }))
                    .write(tx, now)?;
                Ok(row)
            })
            .await?;
        self.inner.sources.send_replace(connect_sources(&row.url));
        Ok(view(row))
    }

    /// Forgets the server: no view can begin until another is set up.
    pub async fn remove_settings(&self, caller: &Caller) -> Result<(), Error> {
        let record = Record::by(caller, AuditAction::LivekitSettingsRemoved);
        let now = self.inner.clock.now();
        self.inner
            .db
            .write(move |tx| -> Result<_, Error> {
                if !store::clear(tx)? {
                    return Err(ErrorCode::LivekitNotConfigured.into());
                }
                record.write(tx, now)?;
                Ok(())
            })
            .await?;
        self.inner.sources.send_replace(None);
        Ok(())
    }

    /// The room `name` on the server in force, which opens it as the first one joins.
    pub(crate) async fn room(&self, name: String) -> Result<Room, Error> {
        let server = self.credentials().await?.ok_or(ErrorCode::LivekitNotConfigured)?;
        Ok(Room { name, server })
    }

    /// A token for `identity` to join `room` as `role`, and where.
    pub(crate) async fn join(
        &self,
        room: &Room,
        identity: &str,
        name: Option<&str>,
        role: Role,
    ) -> LiveKitJoin {
        let credentials = self.server_of(room).await;
        let grant = match role {
            Role::Publisher => VideoGrant::publisher(&room.name),
            Role::Viewer => VideoGrant::viewer(&room.name),
        };
        let claims = Claims::new(
            &credentials.api_key,
            identity,
            name,
            self.inner.clock.now(),
            TOKEN_FOR,
        );
        LiveKitJoin {
            url: credentials.url.clone(),
            token: token::sign(&claims, grant, &credentials.secret),
        }
    }

    /// Closes `room`, which puts everyone out of it, off the caller.
    pub(crate) fn close(&self, room: Room) {
        let livekit = self.clone();
        self.spawn(async move {
            let credentials = livekit.server_of(&room).await;
            let admin = livekit.admin(&credentials, VideoGrant::create());
            if let Err(failure) = livekit.inner.rooms.delete(&credentials, admin, &room.name).await {
                warn!(
                    reason = failure.reason(),
                    "LiveKit did not close a player view's room"
                );
            }
        });
    }

    /// Puts `identity` out of `room`, off the caller.
    pub(crate) fn put_out(&self, room: Room, identity: String) {
        let livekit = self.clone();
        self.spawn(async move {
            let credentials = livekit.server_of(&room).await;
            let admin = livekit.admin(&credentials, VideoGrant::admin(&room.name));
            if let Err(failure) = livekit
                .inner
                .rooms
                .remove(&credentials, admin, &room.name, &identity)
                .await
            {
                warn!(
                    reason = failure.reason(),
                    "LiveKit did not put a viewer out of a player view's room"
                );
            }
        });
    }

    /// Waits for the calls still under way, as Observer stops.
    pub async fn close_all(&self) {
        self.inner.tasks.close();
        self.inner.tasks.wait().await;
    }

    fn spawn(&self, call: impl Future<Output = ()> + Send + 'static) {
        if tokio::runtime::Handle::try_current().is_ok() {
            self.inner.tasks.spawn(call);
        }
    }

    async fn credentials(&self) -> Result<Option<Arc<Credentials>>, Error> {
        self.inner
            .db
            .read(|conn| {
                let Some(row) = store::get(conn)? else {
                    return Ok(None);
                };
                Ok(store::secret(conn)?.map(|secret| {
                    Arc::new(Credentials {
                        url: row.url,
                        api_key: row.api_key,
                        secret,
                    })
                }))
            })
            .await
    }

    /// What `room`'s server takes: the key saved last for that server, or the one the room was
    /// opened with once the owner has another server, or none.
    async fn server_of(&self, room: &Room) -> Arc<Credentials> {
        match self.credentials().await {
            Ok(Some(saved)) if saved.url == room.server.url => saved,
            _ => Arc::clone(&room.server),
        }
    }

    fn admin(&self, credentials: &Credentials, grant: VideoGrant<'_>) -> String {
        let claims = Claims::new(
            &credentials.api_key,
            "observer",
            None,
            self.inner.clock.now(),
            TOKEN_FOR,
        );
        token::sign(&claims, grant, &credentials.secret)
    }
}

fn view(row: LiveKitRow) -> LiveKitSettings {
    LiveKitSettings {
        url: row.url,
        api_key: row.api_key,
        version: row.version,
        updated_at: row.updated_at,
    }
}

/// `wss://` for a server reached from elsewhere, `ws://` for one on loopback or a test network:
/// a host, perhaps a port and a path, nothing else.
fn check_url(url: &str) -> Result<String, Error> {
    let url = url.trim().trim_end_matches('/');
    let parsed = Url::parse(url).map_err(|_| invalid("url"))?;
    let valid = url.len() <= MAX_URL_BYTES
        && matches!(parsed.scheme(), "ws" | "wss")
        && parsed.host_str().is_some_and(|host| !host.is_empty())
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.query().is_none()
        && parsed.fragment().is_none();
    if valid {
        Ok(url.to_owned())
    } else {
        Err(invalid("url"))
    }
}

fn check_key(key: &str) -> Result<String, Error> {
    let key = key.trim();
    let valid =
        !key.is_empty() && key.len() <= MAX_KEY_BYTES && key.bytes().all(|byte| byte.is_ascii_graphic());
    if valid {
        Ok(key.to_owned())
    } else {
        Err(invalid("apiKey"))
    }
}

fn check_secret(secret: &Secret) -> Result<Secret, Error> {
    let text = secret.expose().trim();
    let valid = !text.is_empty()
        && text.len() <= MAX_SECRET_BYTES
        && text.bytes().all(|byte| byte.is_ascii_graphic());
    if valid {
        Ok(Secret::new(text))
    } else {
        Err(invalid("apiSecret"))
    }
}

/// The websocket's origin and its HTTP twin, as `connect-src` sources.
fn connect_sources(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    let host = parsed.host_str()?;
    let port = parsed.port().map(|port| format!(":{port}")).unwrap_or_default();
    let http = if parsed.scheme() == "wss" { "https" } else { "http" };
    Some(format!(
        "{}://{host}{port} {http}://{host}{port}",
        parsed.scheme()
    ))
}

fn invalid(field: &str) -> Error {
    ApiError::new(ErrorCode::InvalidLivekitSettings)
        .with("field", field)
        .into()
}

fn unavailable(failure: Failure) -> Error {
    ApiError::new(ErrorCode::LivekitUnavailable)
        .with("reason", failure.reason())
        .into()
}
