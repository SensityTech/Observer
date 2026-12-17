//! The HTTP side of Observer: the API, the embedded panel and the headers every response carries.
//! It stays a thin adapter; the rules live in `observer-app`.

mod api;
mod csv;
mod error;
mod extract;
mod gate;
mod live;
mod node_link;
mod panel;
mod proxy;
mod security;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, PoisonError, RwLock};

use axum::extract::Request;
use axum::response::IntoResponse;
use axum::{Router, middleware};
use observer_app::discord::Discord;
use observer_app::livekit::LiveKit;
use observer_app::nodes::{Hub, Node};
use observer_app::{
    Accounts, Admission, Artifacts, AuditLog, Backups, Bans, BuildArchive, Changes, Clothing, CrashNotes,
    DebugCounts, Diagnostics, Drops, Entities, Error, Features, Files, LiveMap, Logs, Metrics, Moderation,
    Players, Recordings, Schedule, Servers, Statistics, Supervision, Tools, Updates, Views,
};
use observer_domain::about::Build;
use observer_domain::error::ErrorCode;
use observer_domain::features::Feature;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::trace::TraceLayer;
use tracing::Span;

pub use gate::SESSION_KEY_HEADER;
pub use live::Live;
pub use node_link::run as run_node_link;
pub use proxy::{InvalidProxy, TrustedProxy};

/// The largest request body the API accepts. Nothing it takes comes close; artifacts are
/// downloaded by Observer itself, never uploaded.
const MAX_BODY_BYTES: usize = 1024 * 1024;
/// The files a clothing import sends, one at a time or a zip in parts: the only bodies past the
/// limit above, and only on their own routes.
pub(crate) const MAX_UPLOAD_BYTES: usize = 64 * 1024 * 1024;
/// Under `/servers/{server}/`.
const UPLOADS: &str = "clothing/uploads/";

/// Whether a path, under `/api` or relative to it, is one of the clothing uploads' routes, of
/// whichever server.
pub(crate) fn is_upload(path: &str) -> bool {
    let path = path.strip_prefix("/api").unwrap_or(path);
    // A node's, through its hub.
    let path = path
        .strip_prefix("/nodes/")
        .and_then(|rest| rest.split_once('/'))
        .map_or(path, |(_, rest)| &path[path.len() - rest.len() - 1..]);
    path.strip_prefix("/servers/")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(_, rest)| rest.starts_with(UPLOADS))
}

#[derive(Clone)]
pub struct AppState {
    pub build: Build,
    pub accounts: Accounts,
    pub audit: AuditLog,
    pub servers: Servers,
    pub files: Files,
    pub features: Features,
    pub discord: Discord,
    pub livekit: LiveKit,
    /// Built whatever the switch says: it runs nothing, and its routes are refused while off.
    pub crash_notes: CrashNotes,
    pub live: Live,
    /// Absent when Observer started without the feature: its routes are refused before anything
    /// reaches for it, through the accessor below.
    updates: Option<Updates>,
    /// Absent unless Observer started as a hub, or as a node.
    hub: Option<Hub>,
    node: Option<Node>,
    /// Absent only in tests that start no archive.
    build_archive: Option<BuildArchive>,
    /// The servers that run, each with its services.
    running: Arc<RwLock<BTreeMap<String, Arc<Scope>>>>,
    /// Cookies ignore ports, so the name carries the instance id: two Observers on one host never
    /// read each other's sessions.
    cookie: String,
    /// The names the panel is reached by, besides addresses and `localhost`.
    hosts: Arc<[String]>,
    proxies: Arc<[TrustedProxy]>,
    bootstrap: Arc<Bootstrap>,
}

/// What the owner reads of `observer.toml` on the Settings page besides the hosts and proxies,
/// which the panel's requests are checked against.
pub struct Bootstrap {
    pub config_file: PathBuf,
    pub listen: SocketAddr,
}

/// Observer's own services, which every server shares.
pub struct Services {
    pub accounts: Accounts,
    pub audit: AuditLog,
    pub servers: Servers,
    pub files: Files,
    pub features: Features,
    /// `None` when updates do not run at Observer's start.
    pub updates: Option<Updates>,
    pub discord: Discord,
    pub livekit: LiveKit,
    pub crash_notes: CrashNotes,
    /// `None` unless the feature runs at Observer's start.
    pub hub: Option<Hub>,
    pub node: Option<Node>,
    pub build_archive: Option<BuildArchive>,
}

/// The services of one server, from its start: its FXServer, its schedule, its players and the
/// rest.
pub struct ServerServices {
    pub supervision: Supervision,
    pub schedule: Schedule,
    pub artifacts: Artifacts,
    pub tools: Tools,
    pub statistics: Statistics,
    pub debug: DebugCounts,
    /// Refused through the feature's routes while it does not run: it runs nothing until a view.
    pub views: Views,
    /// Refused through the feature's routes while it does not run.
    pub recordings: Recordings,
    pub backups: Backups,
    pub bans: Bans,
    pub moderation: Moderation,
    pub admission: Admission,
    /// `None` for each feature that does not run at the server's start.
    pub diagnostics: Option<Diagnostics>,
    pub metrics: Option<Metrics>,
    pub players: Option<Players>,
    pub map: Option<LiveMap>,
    pub entities: Option<Entities>,
    pub logs: Option<Logs>,
    pub drops: Option<Drops>,
    pub changes: Option<Changes>,
    pub clothing: Option<Clothing>,
}

/// One server's services as the handlers of its routes reach them, beside Observer's own that
/// they use too.
pub(crate) struct Scope {
    pub id: String,
    pub supervision: Supervision,
    pub schedule: Schedule,
    pub artifacts: Artifacts,
    pub tools: Tools,
    pub statistics: Statistics,
    pub debug: DebugCounts,
    /// Refused through the feature's routes while it does not run: it runs nothing until a view.
    pub views: Views,
    pub recordings: Recordings,
    pub backups: Backups,
    pub bans: Bans,
    pub moderation: Moderation,
    pub admission: Admission,
    diagnostics: Option<Diagnostics>,
    metrics: Option<Metrics>,
    players: Option<Players>,
    map: Option<LiveMap>,
    entities: Option<Entities>,
    logs: Option<Logs>,
    drops: Option<Drops>,
    changes: Option<Changes>,
    clothing: Option<Clothing>,
    pub servers: Servers,
    pub accounts: Accounts,
    pub features: Features,
    pub files: Files,
}

impl AppState {
    pub fn new(
        build: Build,
        services: Services,
        instance_id: &str,
        hosts: &[String],
        proxies: &[TrustedProxy],
        bootstrap: Bootstrap,
    ) -> Self {
        let Services {
            accounts,
            audit,
            servers,
            files,
            features,
            updates,
            discord,
            livekit,
            crash_notes,
            hub,
            node,
            build_archive,
        } = services;
        Self {
            build,
            accounts,
            audit,
            servers,
            files,
            features,
            discord,
            livekit,
            crash_notes,
            updates,
            hub,
            node,
            build_archive,
            live: Live::new(),
            running: Arc::default(),
            cookie: format!("observer_session_{instance_id}"),
            hosts: hosts.into(),
            proxies: proxies.into(),
            bootstrap: Arc::new(bootstrap),
        }
    }

    /// Serves the routes of server `id` from now on, with its services.
    pub fn add_server(&self, id: &str, services: ServerServices) {
        let ServerServices {
            supervision,
            schedule,
            artifacts,
            tools,
            statistics,
            debug,
            views,
            recordings,
            backups,
            bans,
            moderation,
            admission,
            diagnostics,
            metrics,
            players,
            map,
            entities,
            logs,
            drops,
            changes,
            clothing,
        } = services;
        let server = Scope {
            id: id.to_owned(),
            supervision,
            schedule,
            artifacts,
            tools,
            statistics,
            debug,
            views,
            recordings,
            backups,
            bans,
            moderation,
            admission,
            diagnostics,
            metrics,
            players,
            map,
            entities,
            logs,
            drops,
            changes,
            clothing,
            servers: self.servers.clone(),
            accounts: self.accounts.clone(),
            features: self.features.clone(),
            files: self.files.clone(),
        };
        self.running
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id.to_owned(), Arc::new(server));
    }

    /// Stops serving the routes of server `id`, whose services are about to close.
    pub fn remove_server(&self, id: &str) {
        self.running
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
    }

    /// The server `id` and its services, while it runs.
    /// Every server that runs.
    pub(crate) fn running_servers(&self) -> Vec<Arc<Scope>> {
        self.running
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .cloned()
            .collect()
    }

    pub(crate) fn server(&self, id: &str) -> Option<Arc<Scope>> {
        self.running
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(id)
            .cloned()
    }

    /// The cookie binding a Discord sign-in to its browser, named after the session's.
    pub(crate) fn discord_cookie(&self) -> String {
        format!("{}_discord", self.cookie)
    }

    pub(crate) fn build_archive(&self) -> Result<&BuildArchive, Error> {
        self.build_archive
            .as_ref()
            .ok_or_else(|| ErrorCode::ShuttingDown.into())
    }

    pub(crate) fn updates(&self) -> Result<&Updates, Error> {
        self.updates
            .as_ref()
            .ok_or_else(|| self.features.refusal(Feature::Updates))
    }

    pub(crate) fn hub(&self) -> Result<&Hub, Error> {
        self.hub
            .as_ref()
            .filter(|_| self.features.runs(Feature::Hub))
            .ok_or_else(|| self.features.refusal(Feature::Hub))
    }

    pub(crate) fn node(&self) -> Result<&Node, Error> {
        self.node
            .as_ref()
            .filter(|_| self.features.runs(Feature::Node))
            .ok_or_else(|| self.features.refusal(Feature::Node))
    }
}

impl Scope {
    pub(crate) fn diagnostics(&self) -> Result<&Diagnostics, Error> {
        self.diagnostics
            .as_ref()
            .ok_or_else(|| self.features.refusal(Feature::Diagnostics))
    }

    pub(crate) fn metrics(&self) -> Result<&Metrics, Error> {
        self.metrics
            .as_ref()
            .ok_or_else(|| self.features.refusal(Feature::Metrics))
    }

    pub(crate) fn players(&self) -> Result<&Players, Error> {
        self.players
            .as_ref()
            .ok_or_else(|| self.features.refusal(Feature::Players))
    }

    /// The live map runs with the players, whose sessions it places.
    pub(crate) fn map(&self) -> Result<&LiveMap, Error> {
        self.map
            .as_ref()
            .ok_or_else(|| self.features.refusal(Feature::Players))
    }

    pub(crate) fn logs(&self) -> Result<&Logs, Error> {
        self.logs
            .as_ref()
            .ok_or_else(|| self.features.refusal(Feature::Logs))
    }

    pub(crate) fn entities(&self) -> Result<&Entities, Error> {
        self.entities
            .as_ref()
            .ok_or_else(|| self.features.refusal(Feature::Entities))
    }

    pub(crate) fn drops(&self) -> Result<&Drops, Error> {
        self.drops
            .as_ref()
            .ok_or_else(|| self.features.refusal(Feature::Drops))
    }

    pub(crate) fn changes(&self) -> Result<&Changes, Error> {
        self.changes
            .as_ref()
            .ok_or_else(|| self.features.refusal(Feature::Changes))
    }

    pub(crate) fn clothing(&self) -> Result<&Clothing, Error> {
        self.clothing
            .as_ref()
            .ok_or_else(|| self.features.refusal(Feature::Clothing))
    }
}

pub fn router(state: AppState) -> Router {
    mount_api(Router::new(), &state)
        .fallback(panel::serve)
        .layer(middleware::from_fn(limit_body))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            node_link::loopback_only,
        ))
        .layer(CatchPanicLayer::new())
        .layer(middleware::from_fn_with_state(state.clone(), security::headers))
        .layer(middleware::from_fn_with_state(state.clone(), proxy::hear))
        .layer(TraceLayer::new_for_http().make_span_with(span))
        .with_state(state)
}

/// Caps every request's body, with a larger cap for the clothing uploads' own routes. A body that
/// says it is larger is refused before it is read; one that only grows past the cap fails as its
/// handler reads it.
async fn limit_body(request: Request, next: middleware::Next) -> axum::response::Response {
    let limit = if is_upload(request.uri().path()) {
        MAX_UPLOAD_BYTES
    } else {
        MAX_BODY_BYTES
    };
    let declared = request
        .headers()
        .get(axum::http::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<usize>().ok());
    if declared.is_some_and(|length| length > limit) {
        return axum::http::StatusCode::PAYLOAD_TOO_LARGE.into_response();
    }
    next.run(request.map(|body| axum::body::Body::new(http_body_util::Limited::new(body, limit))))
        .await
}

/// A request's span names its path without the query, which can hold a websocket ticket.
fn span(request: &Request) -> Span {
    tracing::debug_span!(
        "request",
        method = %request.method(),
        path = request.uri().path(),
        version = ?request.version(),
    )
}

#[expect(
    clippy::disallowed_methods,
    reason = "the API, built from its route table alone"
)]
fn mount_api(router: Router<AppState>, state: &AppState) -> Router<AppState> {
    router.nest("/api", api::router(state))
}
