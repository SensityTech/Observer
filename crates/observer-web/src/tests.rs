//! The API over HTTP: requests go through the router, its gates and the services, down to a real
//! database in a temporary directory.

mod allowlist;
mod artifacts;
mod backups;
mod bans;
mod build_archive;
mod cfg;
mod changes;
mod clothing;
mod crash_knowledge;
mod debug;
mod diagnostics;
mod discord;
mod docs;
mod drops;
mod entities;
mod features;
mod files;
mod live;
mod logs;
mod maintenance;
mod map;
mod metrics;
mod moderation;
mod nodes;
mod players;
mod proxy;
mod reauthentication;
mod recordings;
mod resources;
mod roles;
mod schedule;
mod servers;
mod settings;
mod setup;
mod tools;
mod two_factor;
mod updates;
mod views;

use std::collections::BTreeSet;
use std::net::SocketAddr;

use axum::Router;
use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use jiff::SignedDuration;
use observer_app::{
    Accounts, Artifacts, ArtifactsSetup, ArtifactsTask, AuditLog, Backups, BackupsSetup, BackupsTask, Bans,
    BansSetup, BansTask, BuildArchive, BuildArchiveSetup, BuildCatalog, Changes, ChangesSetup, ChangesTask,
    Clock, Diagnostics, DiagnosticsSetup, DiagnosticsTask, Drops, DropsSetup, DropsTask, Entities,
    EntitiesSetup, EntitiesTask, Features, FeaturesSetup, LiveMap, Logs, LogsSetup, LogsTask, MapSetup,
    MapTask, Metrics, MetricsSetup, Moderation, ModerationSetup, OwnPaths, PasswordCost, Players,
    PlayersSetup, PlayersTask, Running, Schedule, ScheduleSetup, ScheduleTask, Servers, Setup, Statistics,
    Supervision, Tools, ToolsSetup, Updates, UpdatesSetup, UpdatesTask,
};
use observer_artifacts::Http;
use observer_artifacts::catalog::{Catalog, Listing};
use observer_artifacts::releases::Releases;
use observer_domain::about::Build;
use observer_domain::audit::ActorKind;
use observer_domain::edition::ServerProgram;
use observer_store::scratch::Scratch;
use observer_store::{ChangesDatabase, Database, LogsDatabase};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::api::routes;
use crate::gate::Gate;
use crate::{AppState, Bootstrap, Live, SESSION_KEY_HEADER, ServerServices, Services, TrustedProxy, router};
use observer_app::discord::Discord;
use observer_app::discord::fake::FakeDiscord;

const HOST: &str = "observer.test:40125";
const ORIGIN: &str = "http://observer.test:40125";
const OWNER_PASSWORD: &str = "correct horse battery staple";
const BUILD: Build = Build {
    version: "0.0.0-test",
    commit: None,
    commit_date: None,
};

struct Server {
    dir: Scratch,
    app: Router,
    clock: Clock,
    accounts: Accounts,
    audit: AuditLog,
    db: Database,
    live: Live,
    supervision: Supervision,
    metrics: Metrics,
    metrics_clock: Clock,
    _supervised: Running,
    _scheduling: ScheduleTask,
    _building: ArtifactsTask,
    _diagnosing: DiagnosticsTask,
    _playing: PlayersTask,
    _dropping: DropsTask,
    _banning: BansTask,
    _admitting: observer_app::AdmissionTask,
    _debugging: observer_app::DebugTask,
    _mapping: MapTask,
    _listing: EntitiesTask,
    _logging: LogsTask,
    _following: ChangesTask,
    _backing_up: BackupsTask,
    _updating: UpdatesTask,
    cookie_name: String,
    discord: FakeDiscord,
}

/// What a browser keeps after signing in: the cookie, and the key the panel stores.
#[derive(Debug, Clone)]
struct Session {
    cookie: String,
    key: String,
}

#[derive(Debug)]
struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    text: String,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap()
    }

    fn code(&self) -> Value {
        self.json()["code"].clone()
    }

    fn session(&self) -> Session {
        let cookie = self.headers[header::SET_COOKIE].to_str().unwrap();
        Session {
            cookie: cookie.split(';').next().unwrap().to_owned(),
            key: self.json()["sessionKey"].as_str().unwrap().to_owned(),
        }
    }
}

/// A catalog that lists nothing: no test here reaches Cfx.re.
fn empty_catalog() -> Catalog {
    Catalog::fixed(Ok(Listing {
        program: ServerProgram::FxServer,
        platform: observer_artifacts::Platform::host(),
        builds: Vec::new(),
        warnings: Vec::new(),
        answered: Vec::new(),
    }))
}

impl Server {
    async fn new() -> Self {
        Self::reached_from(SocketAddr::from(([203, 0, 113, 7], 50_000)), &[]).await
    }

    /// Every connection comes from a reverse proxy at 10.0.0.2, in the block the server trusts.
    async fn behind_proxy() -> Self {
        let proxies: [TrustedProxy; 1] = ["10.0.0.0/8".parse().unwrap()];
        Self::reached_from(SocketAddr::from(([10, 0, 0, 2], 50_000)), &proxies).await
    }

    /// A server whose every connection comes from `peer`, believing the proxies listed. SFTP's
    /// address is `observer.toml`'s, though nothing listens on it here.
    async fn reached_from(peer: SocketAddr, proxies: &[TrustedProxy]) -> Self {
        let sftp = SocketAddr::from(([127, 0, 0, 1], 41976));
        Self::built(peer, proxies, Some(sftp)).await
    }

    /// A server whose `observer.toml` leaves SFTP's address to the panel.
    async fn unpinned() -> Self {
        Self::built(SocketAddr::from(([203, 0, 113, 7], 50_000)), &[], None).await
    }

    #[expect(
        clippy::too_many_lines,
        reason = "every service the API stands on, started as Observer starts them"
    )]
    async fn built(peer: SocketAddr, proxies: &[TrustedProxy], sftp: Option<SocketAddr>) -> Self {
        let dir = Scratch::new();
        let discord = FakeDiscord::start().await;
        let db = dir.database().await;
        let clock = Clock::manual("2025-01-06T09:00:00Z".parse().unwrap());
        let accounts = Accounts::new(db.clone(), clock.clone(), PasswordCost::TEST)
            .await
            .unwrap();
        let audit = AuditLog::new(db.clone(), clock.clone());
        let servers = Servers::new(db.clone(), clock.clone());
        let (supervision, supervised) = Supervision::start(
            Setup {
                db: db.clone(),
                clock: clock.clone(),
                accounts: accounts.clone(),
                servers: servers.clone(),
                data_dir: dir.path().join("data"),
                panel: SocketAddr::from(([127, 0, 0, 1], 41975)),
                artifacts: dir.path().join("data/artifacts"),
                console_logs: dir.path().join("data/logs/console"),
                log: None,
            },
            |_| {},
        )
        .await
        .unwrap();
        let (schedule, scheduling) = Schedule::start(
            ScheduleSetup {
                db: db.clone(),
                clock: clock.clone(),
                accounts: accounts.clone(),
                supervision: supervision.clone(),
                samples: None,
            },
            |_| {},
        )
        .await
        .unwrap();
        let catalog = BuildCatalog::new(empty_catalog(), db.clone(), clock.clone());
        let (archive, _archiving) = BuildArchive::start(BuildArchiveSetup {
            db: db.clone(),
            clock: clock.clone(),
            default_root: dir.path().join("data/build-archive"),
            artifacts: dir.path().join("data/artifacts"),
            catalog: catalog.clone(),
            http: Http::new().unwrap(),
            servers: servers.clone(),
            own: vec![dir.path().join("data")],
        })
        .await
        .unwrap();
        let (artifacts, building) = Artifacts::start(
            ArtifactsSetup {
                db: db.clone(),
                clock: clock.clone(),
                root: dir.path().join("data/artifacts"),
                accounts: accounts.clone(),
                servers: servers.clone(),
                supervision: supervision.clone(),
                schedule: schedule.status(),
                catalog,
                http: Http::new().unwrap(),
                archive: Some(archive.clone()),
            },
            |_| {},
        )
        .await
        .unwrap();
        // A millisecond before a slot ends: once moved past it, the sampler wakes at once.
        let metrics_clock = Clock::manual("2025-01-06T08:59:59.999Z".parse().unwrap());
        let metrics = Metrics::open(MetricsSetup {
            path: dir.path().join("metrics.sqlite3"),
            clock: metrics_clock.clone(),
        })
        .await
        .unwrap();
        dir.closes(metrics.clone().close());
        let (diagnostics, diagnosing) = Diagnostics::start(DiagnosticsSetup {
            db: db.clone(),
            clock: clock.clone(),
            supervision: supervision.clone(),
            data_dir: dir.path().join("data"),
        })
        .await
        .unwrap();
        let changes_db = ChangesDatabase::open(dir.path().join("changes.sqlite3"))
            .await
            .unwrap();
        dir.closes(changes_db.clone().close());
        let (changes, following) = Changes::start(ChangesSetup {
            db: db.clone(),
            store: changes_db,
            clock: clock.clone(),
            supervision: supervision.clone(),
            data_dir: dir.path().join("data"),
            artifacts: dir.path().join("data/artifacts"),
        })
        .await
        .unwrap();
        let (players, playing) = Players::start(PlayersSetup {
            db: db.clone(),
            metrics: metrics.clone(),
            clock: clock.clone(),
            supervision: supervision.clone(),
            schedule: schedule.status(),
            data_dir: dir.path().join("data"),
            server_dir: dir.path().join("data"),
        })
        .await
        .unwrap();
        let (drops, dropping) = Drops::start(DropsSetup {
            db: db.clone(),
            metrics: metrics.clone(),
            clock: clock.clone(),
            schedule: schedule.status(),
            players: players.clone(),
        });
        let (map, mapping) = LiveMap::start(MapSetup {
            db: db.clone(),
            clock: clock.clone(),
            supervision: supervision.clone(),
            players: players.clone(),
            data_dir: dir.path().join("data"),
        });
        let (entities, listing) = Entities::start(EntitiesSetup {
            db: db.clone(),
            clock: clock.clone(),
            supervision: supervision.clone(),
            players: Some(players.clone()),
        });
        let (bans, banning) = Bans::start(BansSetup {
            db: db.clone(),
            clock: clock.clone(),
            supervision: supervision.clone(),
            schedule: schedule.status(),
        });
        let (admission, admitting) = observer_app::Admission::start(observer_app::AdmissionSetup {
            db: db.clone(),
            clock: clock.clone(),
            supervision: supervision.clone(),
            bans: bans.clone(),
            schedule: schedule.status(),
        })
        .await
        .unwrap();
        let moderation = Moderation::new(ModerationSetup {
            db: db.clone(),
            clock: clock.clone(),
            supervision: supervision.clone(),
            bans: bans.clone(),
        });
        let instance_id = db.instance_id().await.unwrap();
        let features = Features::load(FeaturesSetup {
            db: db.clone(),
            clock: clock.clone(),
            host_off: BTreeSet::new(),
            sftp,
            hub: None,
            data_dir: dir.path().join("data"),
        })
        .await
        .unwrap();
        let logs_db = LogsDatabase::open(dir.path().join("logs.sqlite3")).await.unwrap();
        dir.closes(logs_db.clone().close());
        let (logs, logging) = Logs::start(LogsSetup {
            db: db.clone(),
            logs: logs_db,
            clock: clock.clone(),
            supervision: supervision.clone(),
            audit: audit.clone(),
            features: features.clone(),
            sessions: accounts.session_changes(),
        })
        .await
        .unwrap();
        let (debug, debugging) = observer_app::DebugCounts::start(observer_app::DebugSetup {
            db: db.clone(),
            clock: clock.clone(),
            supervision: supervision.clone(),
            features: features.clone(),
        })
        .await
        .unwrap();
        let files = observer_app::Files::new(db.clone(), clock.clone(), accounts.clone());
        let tools = Tools::new(ToolsSetup {
            server: "default".to_owned(),
            db: db.clone(),
            clock: clock.clone(),
            data_dir: dir.path().join("data"),
            artifacts: dir.path().join("data/artifacts"),
            status: Some(supervision.status()),
            gate: files.commit_gate(),
            own_paths: OwnPaths::of(vec![dir.path().join("data")]),
        });
        let (backups, backing_up) = Backups::start(
            BackupsSetup {
                server: "default".to_owned(),
                db: db.clone(),
                clock: clock.clone(),
                data_dir: dir.path().join("data"),
                schedule: Some(schedule.status()),
                status: None,
                features: Some(features.running()),
            },
            |_| {},
        )
        .await
        .unwrap();
        // Nothing listens on this port: a check never leaves the machine.
        let (updates, updating, _takeovers) = Updates::start(UpdatesSetup {
            db: db.clone(),
            clock: clock.clone(),
            data_dir: dir.path().join("data"),
            releases: Releases::local(41977, Some(observer_artifacts::releases::fake::test_key())),
            executable: dir.path().join("observer"),
            current: semver::Version::new(0, 1, 0),
            development: false,
            supervision: supervision.clone(),
            schedule: schedule.status(),
        })
        .await;
        let statistics = Statistics::new(
            features.clone(),
            Some(metrics.clone()),
            Some(drops.clone()),
            Some(changes.clone()),
            clock.clone(),
        );
        let clothing = observer_app::Clothing::new(observer_app::ClothingSetup {
            server: "default".to_owned(),
            db: db.clone(),
            clock: clock.clone(),
            data_dir: dir.path().join("data"),
            servers: servers.clone(),
            own_paths: OwnPaths::of(vec![dir.path().join("data")]),
        })
        .unwrap();
        let recordings = observer_app::Recordings::new(observer_app::RecordingsSetup {
            db: db.clone(),
            clock: clock.clone(),
            server: "default".into(),
            data_dir: dir.path().join("data"),
            features: features.clone(),
        })
        .await
        .unwrap();
        let livekit = observer_app::livekit::LiveKit::new(db.clone(), clock.clone()).unwrap();
        let services = Services {
            accounts: accounts.clone(),
            audit: audit.clone(),
            servers,
            files: files.clone(),
            features: features.clone(),
            updates: Some(updates),
            build_archive: Some(archive),
            discord: Discord::local(
                db.clone(),
                clock.clone(),
                accounts.clone(),
                &["observer.test".to_owned()],
                discord.port,
            ),
            livekit: livekit.clone(),
            crash_notes: observer_app::CrashNotes::new(db.clone(), clock.clone()),
            hub: None,
            node: None,
        };
        let server_services = ServerServices {
            supervision: supervision.clone(),
            schedule,
            artifacts,
            tools,
            statistics,
            debug,
            views: observer_app::Views::new(observer_app::ViewsSetup {
                db: db.clone(),
                clock: clock.clone(),
                supervision: supervision.clone(),
                bans: bans.clone(),
                features: features.clone(),
                recordings: recordings.clone(),
                livekit,
            }),
            recordings,
            backups,
            bans,
            moderation,
            admission,
            diagnostics: Some(diagnostics),
            metrics: Some(metrics.clone()),
            players: Some(players.clone()),
            map: Some(map),
            entities: Some(entities),
            logs: Some(logs),
            drops: Some(drops),
            changes: Some(changes),
            clothing: Some(clothing),
        };
        let state = AppState::new(
            BUILD,
            services,
            &instance_id,
            &["observer.test".to_owned()],
            proxies,
            Bootstrap {
                config_file: dir.path().join("observer.toml"),
                listen: SocketAddr::from(([0, 0, 0, 0], 40125)),
            },
        );
        state.add_server(observer_domain::servers::DEFAULT, server_services);
        let live = state.live.clone();
        let app = router(state).layer(MockConnectInfo(peer));
        Self {
            dir,
            app,
            clock,
            accounts,
            audit,
            db,
            live,
            supervision,
            metrics,
            metrics_clock,
            _supervised: supervised,
            _scheduling: scheduling,
            _building: building,
            _diagnosing: diagnosing,
            _playing: playing,
            _dropping: dropping,
            _banning: banning,
            _admitting: admitting,
            _debugging: debugging,
            _mapping: mapping,
            _listing: listing,
            _logging: logging,
            _following: following,
            _backing_up: backing_up,
            _updating: updating,
            cookie_name: format!("observer_session_{instance_id}"),
            discord,
        }
    }

    /// A request as the panel sends it: from its own origin, in JSON, with the session if any.
    fn request(method: Method, path: &str, session: Option<&Session>, body: Option<Value>) -> Request<Body> {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, HOST)
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(session) = session {
            request = request
                .header(header::COOKIE, &session.cookie)
                .header(SESSION_KEY_HEADER, &session.key);
        }
        let body = body.map_or_else(Body::empty, |body| Body::from(body.to_string()));
        request.body(body).unwrap()
    }

    async fn send(&self, request: Request<Body>) -> Reply {
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        Reply {
            status,
            headers,
            // An image is no text; the tests read its headers only.
            text: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }

    async fn call(
        &self,
        method: Method,
        path: &str,
        session: Option<&Session>,
        body: Option<Value>,
    ) -> Reply {
        self.send(Self::request(method, path, session, body)).await
    }

    /// Creates the owner `ada` through the setup link, as the first run does.
    async fn owner(&self) -> Session {
        let token = self
            .accounts
            .create_setup_token(ActorKind::System)
            .await
            .unwrap()
            .unwrap()
            .token;
        let body = json!({ "token": token, "username": "ada", "password": OWNER_PASSWORD });
        let reply = self.call(Method::POST, "/api/setup", None, Some(body)).await;
        assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text);
        reply.session()
    }

    async fn login(&self, username: &str, password: &str) -> Reply {
        let body = json!({ "username": username, "password": password });
        self.call(Method::POST, "/api/auth/login", None, Some(body)).await
    }

    /// Creates `name` from the owner's session and signs them in with the temporary password.
    async fn user(&self, owner: &Session, name: &str, permissions: &str) -> (Session, String) {
        let body = json!({ "username": name, "permissions": permissions });
        let created = self
            .call(Method::POST, "/api/users", Some(owner), Some(body))
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
        let temporary = created.json()["temporaryPassword"].as_str().unwrap().to_owned();
        let reply = self.login(name, &temporary).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
        (reply.session(), temporary)
    }

    async fn get(&self, path: &str) -> Reply {
        self.call(Method::GET, path, None, None).await
    }
}

const PUBLIC: &[(Method, &str)] = &[
    (Method::GET, "/health"),
    (Method::GET, "/setup"),
    (Method::POST, "/setup"),
    (Method::POST, "/auth/login"),
    (Method::GET, "/auth/discord"),
    (Method::POST, "/auth/discord/start"),
    (Method::GET, "/auth/discord/callback"),
    (Method::POST, "/auth/discord/finish"),
];

#[test]
fn only_the_public_allow_list_is_open_without_a_session() {
    for route in routes() {
        let listed = PUBLIC.contains(&(route.method.clone(), route.path));
        assert_eq!(
            route.gate == Gate::Public,
            listed,
            "{} {} must be in the public allow-list exactly when its gate is public",
            route.method,
            route.path
        );
    }
}

#[test]
fn no_route_is_declared_twice() {
    let routes = routes();
    for (index, route) in routes.iter().enumerate() {
        assert!(
            routes[index + 1..]
                .iter()
                .all(|other| (&other.method, other.path) != (&route.method, route.path)),
            "{} {}",
            route.method,
            route.path
        );
    }
}

#[tokio::test]
async fn every_gated_route_refuses_a_request_without_a_session() {
    let server = Server::new().await;
    server.owner().await;

    for route in routes().into_iter().filter(|route| route.gate != Gate::Public) {
        let path = format!(
            "/api{}",
            route
                .path
                .replace("{server}", "default")
                .replace("{id}", "1")
                .replace("{build}", "37872")
                .replace("{name}", "console-2026-10-28.log")
        );
        let reply = server
            .call(route.method.clone(), &path, None, Some(json!({})))
            .await;

        assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{} {path}", route.method);
        assert_eq!(reply.code(), "unauthenticated", "{} {path}", route.method);
    }
}

/// The router itself, not only the table: any method on any declared path either meets its gate,
/// is a public route, or does not exist.
#[tokio::test]
async fn no_method_on_an_api_path_skips_the_gate() {
    let server = Server::new().await;
    server.owner().await;
    let methods = [
        Method::GET,
        Method::HEAD,
        Method::POST,
        Method::PUT,
        Method::PATCH,
        Method::DELETE,
        Method::OPTIONS,
    ];

    for route in routes() {
        let path = format!(
            "/api{}",
            route
                .path
                .replace("{server}", "default")
                .replace("{id}", "1")
                .replace("{build}", "37872")
                .replace("{name}", "console-2026-10-28.log")
        );
        for method in methods.clone() {
            if PUBLIC.contains(&(method.clone(), route.path))
                || (method == Method::HEAD && PUBLIC.contains(&(Method::GET, route.path)))
            {
                continue;
            }
            let reply = server.call(method.clone(), &path, None, Some(json!({}))).await;
            assert!(
                matches!(
                    reply.status,
                    StatusCode::UNAUTHORIZED | StatusCode::METHOD_NOT_ALLOWED
                ),
                "{method} {path} answered {}",
                reply.status
            );
        }
    }
}

#[tokio::test]
async fn health_reports_the_running_version() {
    let server = Server::new().await;

    let reply = server.get("/api/health").await;

    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json(), json!({ "status": "ok", "version": "0.0.0-test" }));
}

#[tokio::test]
async fn about_reports_this_build() {
    let server = Server::new().await;
    let owner = server.owner().await;

    let reply = server.call(Method::GET, "/api/about", Some(&owner), None).await;

    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    let about = reply.json();
    assert_eq!(about["version"], "0.0.0-test");
    assert_eq!(about["commit"], Value::Null);
    assert_eq!(about["os"], std::env::consts::OS);
    assert_eq!(about["profile"], "debug");
}

/// The list names every crate and version Observer runs: only a signed-in user reads it, through
/// the API. The panel's file lookup turns `\` into `/`, and on disk resolves `.` and `..`, so every
/// spelling is tried. This only bites once `cargo xtask web` wrote a list: without one (CI's Rust
/// job) every spelling is a 404 whatever the panel serves, and xtask's
/// `the_list_is_written_beside_the_panel_never_in_it` keeps the list out of the panel's files.
#[tokio::test]
async fn the_licence_list_is_never_a_public_panel_file() {
    let server = Server::new().await;
    let owner = server.owner().await;

    for path in [
        "/about/licences.json",
        r"/about\licences.json",
        r"/about\licences.json.gz",
        "/./about/licences.json",
        "/ABOUT/licences.json",
        "/licences.json",
        "/licences.json.br",
        "/../private/licences.json",
        r"/..\private\licences.json",
    ] {
        for session in [None, Some(&owner)] {
            let reply = server.call(Method::GET, path, session, None).await;
            assert_eq!(
                reply.status,
                StatusCode::NOT_FOUND,
                "{path} served {} bytes",
                reply.text.len()
            );
        }
    }
    let listed = server
        .call(Method::GET, "/api/about/licences", Some(&owner), None)
        .await;
    if listed.status == StatusCode::OK {
        assert!(listed.json()["packages"].is_array());
    } else {
        assert_eq!(listed.code(), "not_found");
    }
    assert_eq!(
        server.get("/api/about/licences").await.status,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn unknown_api_paths_are_not_found_rather_than_the_panel() {
    let server = Server::new().await;

    let reply = server.get("/api/nothing-here").await;

    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    assert_eq!(reply.code(), "not_found");
}

#[tokio::test]
async fn a_missing_file_with_an_extension_is_not_found() {
    let server = Server::new().await;

    assert_eq!(
        server.get("/assets/missing-0000.js").await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn every_response_carries_the_security_headers() {
    let server = Server::new().await;

    let reply = server.get("/api/nothing-here").await;

    let csp = reply.headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
    assert!(csp.contains("script-src 'self'"));
    assert!(csp.contains("frame-ancestors 'none'"));
    // Images alone come from elsewhere, and from one host: the live map's tiles.
    assert!(csp.contains("img-src 'self' data: blob: https://s.rsg.sc;"));
    assert_eq!(csp.matches("https://").count(), 1);
    assert_eq!(reply.headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(reply.headers[header::REFERRER_POLICY], "no-referrer");
    assert_eq!(reply.headers[header::CACHE_CONTROL], "no-store");
    assert!(!reply.headers.contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));
}

#[tokio::test]
async fn setup_signs_the_owner_in_with_a_strict_http_only_cookie() {
    let server = Server::new().await;
    assert_eq!(server.get("/api/setup").await.json(), json!({ "required": true }));
    let token = server
        .accounts
        .create_setup_token(ActorKind::System)
        .await
        .unwrap()
        .unwrap()
        .token;

    let body = json!({ "token": token, "username": "ada", "password": OWNER_PASSWORD });
    let reply = server
        .call(Method::POST, "/api/setup", None, Some(body.clone()))
        .await;

    assert_eq!(reply.status, StatusCode::CREATED);
    let cookie = reply.headers[header::SET_COOKIE].to_str().unwrap();
    assert!(cookie.starts_with(&format!("{}=", server.cookie_name)));
    assert!(cookie.contains("; HttpOnly"));
    assert!(cookie.contains("; SameSite=Strict"));
    assert!(cookie.contains("; Path=/"));
    assert!(
        !cookie.contains("Max-Age"),
        "unasked, the cookie ends with the browser"
    );
    let session = reply.json();
    assert_eq!(session["sessionKey"].as_str().unwrap().len(), 64);
    assert_eq!(session["me"]["username"], "ada");
    assert_eq!(session["me"]["isOwner"], true);
    assert_eq!(session["me"]["permissions"], "1fffffffffff");

    let again = server.call(Method::POST, "/api/setup", None, Some(body)).await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.code(), "already_set_up");
    assert_eq!(
        server.get("/api/setup").await.json(),
        json!({ "required": false })
    );
}

#[tokio::test]
async fn a_request_needs_both_the_session_cookie_and_the_session_key() {
    let server = Server::new().await;
    let session = server.owner().await;

    let cookie_only = Request::get("/api/auth/me")
        .header(header::COOKIE, &session.cookie)
        .body(Body::empty())
        .unwrap();
    let key_only = Request::get("/api/auth/me")
        .header(SESSION_KEY_HEADER, &session.key)
        .body(Body::empty())
        .unwrap();
    let cookie_only = server.send(cookie_only).await;
    let key_only = server.send(key_only).await;
    let both = server
        .call(Method::GET, "/api/auth/me", Some(&session), None)
        .await;

    assert_eq!(cookie_only.status, StatusCode::UNAUTHORIZED);
    assert_eq!(cookie_only.code(), "unauthenticated");
    assert_eq!(key_only.status, StatusCode::UNAUTHORIZED);
    assert_eq!(both.status, StatusCode::OK);
    assert_eq!(both.json()["username"], "ada");
}

#[tokio::test]
async fn a_change_from_another_origin_or_not_in_json_is_refused() {
    let server = Server::new().await;
    let session = server.owner().await;
    let logout = |origin: Option<&str>, fetch_site: Option<&str>, content_type: &str| {
        let mut request = Request::post("/api/auth/logout")
            .header(header::HOST, HOST)
            .header(header::CONTENT_TYPE, content_type)
            .header(header::COOKIE, &session.cookie)
            .header(SESSION_KEY_HEADER, &session.key);
        if let Some(origin) = origin {
            request = request.header(header::ORIGIN, origin);
        }
        if let Some(site) = fetch_site {
            request = request.header("sec-fetch-site", site);
        }
        request.body(Body::empty()).unwrap()
    };

    // FXServer's own port on the same host is another origin.
    for refused in [
        logout(Some("http://observer.test:30120"), None, "application/json"),
        logout(Some("https://observer.test:40125"), None, "application/json"),
        logout(Some("null"), Some("same-origin"), "application/json"),
        logout(None, None, "application/json"),
        logout(None, Some("same-site"), "application/json"),
    ] {
        let reply = server.send(refused).await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN);
        assert_eq!(reply.code(), "origin_mismatch");
    }
    let form = server
        .send(logout(Some(ORIGIN), None, "application/x-www-form-urlencoded"))
        .await;
    assert_eq!(form.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(form.code(), "json_required");

    let same_site_login = Request::post("/api/auth/login")
        .header(header::HOST, HOST)
        .header(header::ORIGIN, "http://observer.test:30120")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "username": "ada", "password": OWNER_PASSWORD }).to_string(),
        ))
        .unwrap();
    assert_eq!(server.send(same_site_login).await.code(), "origin_mismatch");

    let fetched = server
        .send(logout(
            None,
            Some("same-origin"),
            "application/json; charset=utf-8",
        ))
        .await;
    assert_eq!(fetched.status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn logout_ends_the_session_and_expires_the_cookie() {
    let server = Server::new().await;
    let session = server.owner().await;

    let reply = server
        .call(Method::POST, "/api/auth/logout", Some(&session), None)
        .await;

    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    let cookie = reply.headers[header::SET_COOKIE].to_str().unwrap();
    assert!(cookie.starts_with(&format!("{}=;", server.cookie_name)));
    assert!(cookie.contains("Max-Age=0"));
    let me = server
        .call(Method::GET, "/api/auth/me", Some(&session), None)
        .await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_user_with_a_temporary_password_can_only_change_it() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let (grace, temporary) = server.user(&owner, "grace", "100").await;

    let me = server.call(Method::GET, "/api/auth/me", Some(&grace), None).await;
    assert_eq!(me.json()["mustChangePassword"], true);
    for (method, path) in [
        (Method::GET, "/api/account/sessions"),
        (Method::GET, "/api/audit"),
        (Method::POST, "/api/auth/reauth"),
    ] {
        let reply = server
            .call(method, path, Some(&grace), Some(json!({ "password": temporary })))
            .await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN, "{path}");
        assert_eq!(reply.code(), "password_change_required", "{path}");
    }

    let change = json!({ "current": temporary, "next": "grace chose this one" });
    let changed = server
        .call(Method::POST, "/api/account/password", Some(&grace), Some(change))
        .await;
    assert_eq!(changed.status, StatusCode::NO_CONTENT, "{}", changed.text);

    let sessions = server
        .call(Method::GET, "/api/account/sessions", Some(&grace), None)
        .await;
    assert_eq!(sessions.status, StatusCode::OK);
    assert_eq!(sessions.json()[0]["current"], true);
    let audit = server.call(Method::GET, "/api/audit", Some(&grace), None).await;
    assert_eq!(audit.status, StatusCode::OK);
}

#[tokio::test]
async fn user_changes_need_the_password_entered_within_ten_minutes() {
    let server = Server::new().await;
    let owner = server.owner().await;
    server.clock.advance(SignedDuration::from_mins(11));
    let body = json!({ "username": "grace", "permissions": "1" });

    let refused = server
        .call(Method::POST, "/api/users", Some(&owner), Some(body.clone()))
        .await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(refused.code(), "reauth_required");

    let wrong = server
        .call(
            Method::POST,
            "/api/auth/reauth",
            Some(&owner),
            Some(json!({ "password": "not the password" })),
        )
        .await;
    assert_eq!(wrong.code(), "wrong_password");
    server.clock.advance(SignedDuration::from_secs(2));
    let reauth = server
        .call(
            Method::POST,
            "/api/auth/reauth",
            Some(&owner),
            Some(json!({ "password": OWNER_PASSWORD })),
        )
        .await;
    assert_eq!(reauth.status, StatusCode::NO_CONTENT);

    let created = server
        .call(Method::POST, "/api/users", Some(&owner), Some(body))
        .await;
    assert_eq!(created.status, StatusCode::CREATED);
    assert_eq!(created.json()["user"]["permissions"], "1");
}

#[tokio::test]
async fn a_missing_permission_is_forbidden_and_names_it() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let (grace, temporary) = server.user(&owner, "grace", "2").await;
    let change = json!({ "current": temporary, "next": "grace chose this one" });
    server
        .call(Method::POST, "/api/account/password", Some(&grace), Some(change))
        .await;

    let reply = server.call(Method::GET, "/api/users", Some(&grace), None).await;
    let delete = server
        .call(Method::DELETE, "/api/users/1", Some(&grace), None)
        .await;

    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(
        reply.json(),
        json!({ "code": "forbidden", "params": { "permission": "usersManage" } })
    );
    assert_eq!(delete.code(), "forbidden");
}

#[tokio::test]
async fn refusals_carry_a_code_its_params_and_when_to_retry() {
    let server = Server::new().await;
    server.owner().await;

    let wrong = server.login("ada", "not the password").await;
    let hurried = server.login("ada", OWNER_PASSWORD).await;
    server.clock.advance(SignedDuration::from_secs(2));
    let malformed = server
        .send(
            Request::post("/api/auth/login")
                .header(header::HOST, HOST)
                .header(header::ORIGIN, ORIGIN)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{\"username\": \"ada\""))
                .unwrap(),
        )
        .await;

    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        wrong.json(),
        json!({ "code": "invalid_credentials", "params": {} })
    );
    assert_eq!(hurried.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(hurried.json()["params"]["retryAfter"], 1);
    assert_eq!(hurried.headers[header::RETRY_AFTER], "1");
    assert_eq!(malformed.status, StatusCode::BAD_REQUEST);
    assert_eq!(malformed.code(), "invalid_request");
}

#[tokio::test]
async fn accounts_are_managed_through_the_api_with_versions() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let created = server
        .call(
            Method::POST,
            "/api/users",
            Some(&owner),
            Some(json!({ "username": "grace", "permissions": "4" })),
        )
        .await;
    let user = created.json()["user"].clone();
    assert_eq!(user["permissions"], "6");
    let path = format!("/api/users/{}", user["id"]);

    let edit =
        |permissions: &str| json!({ "permissions": permissions, "roles": [], "version": user["version"] });
    let updated = server
        .call(Method::PATCH, &path, Some(&owner), Some(edit("100")))
        .await;
    let stale = server
        .call(Method::PATCH, &path, Some(&owner), Some(edit("800")))
        .await;
    let unknown = server
        .call(
            Method::PATCH,
            &path,
            Some(&owner),
            Some(edit("1000000000000000000000000000000")),
        )
        .await;
    let reset = server
        .call(
            Method::POST,
            &format!("{path}/reset-password"),
            Some(&owner),
            None,
        )
        .await;

    assert_eq!(updated.status, StatusCode::OK);
    assert_eq!(updated.json()["permissions"], "100");
    assert_eq!(stale.status, StatusCode::CONFLICT);
    assert_eq!(stale.code(), "conflict");
    assert_eq!(
        unknown.json()["params"]["permissions"],
        "1000000000000000000000000000000"
    );
    assert_eq!(reset.json()["temporaryPassword"].as_str().unwrap().len(), 20);

    let catalog = server
        .call(Method::GET, "/api/permissions", Some(&owner), None)
        .await;
    assert_eq!(
        catalog.json()[2],
        json!({
            "bit": 2,
            "key": "consoleWrite",
            "area": "console",
            "danger": "critical",
            "implies": "2",
        })
    );
    let listed = server.call(Method::GET, "/api/users", Some(&owner), None).await;
    assert_eq!(listed.json().as_array().unwrap().len(), 2);
    let deleted = server.call(Method::DELETE, &path, Some(&owner), None).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    let owner_id = listed.json()[0]["id"].clone();
    let own = server
        .call(
            Method::DELETE,
            &format!("/api/users/{owner_id}"),
            Some(&owner),
            None,
        )
        .await;
    assert_eq!(own.code(), "self_edit");
    let missing = server
        .call(Method::DELETE, "/api/users/x", Some(&owner), None)
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_audit_log_pages_by_filter_and_exports_as_csv() {
    let server = Server::new().await;
    let owner = server.owner().await;

    let page = server
        .call(
            Method::GET,
            "/api/audit?action=setup_completed&limit=10",
            Some(&owner),
            None,
        )
        .await;
    let invalid = server
        .call(Method::GET, "/api/audit?outcome=maybe", Some(&owner), None)
        .await;
    let export = server
        .call(Method::GET, "/api/audit/export.csv?actor=ada", Some(&owner), None)
        .await;

    let entries = page.json()["entries"].clone();
    assert_eq!(entries.as_array().unwrap().len(), 1);
    assert_eq!(entries[0]["actorName"], "ada");
    assert_eq!(page.json()["next"], Value::Null);
    assert_eq!(invalid.code(), "invalid_request");
    assert_eq!(export.status, StatusCode::OK);
    assert_eq!(export.headers[header::CONTENT_TYPE], "text/csv; charset=utf-8");
    let lines: Vec<&str> = export.text.split("\r\n").collect();
    assert!(lines[0].starts_with("id,at,actor_kind,"));
    assert!(lines[1].contains(",audit_exported,"));
    assert!(lines[2].contains(",setup_completed,"));
    assert_eq!(lines.len(), 4, "two entries, the header and the final line break");
}

#[tokio::test]
async fn a_stale_edit_never_reaches_an_account_created_after_a_deletion() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let create = |name: &str, permissions: &str| json!({ "username": name, "permissions": permissions });
    let alice = server
        .call(
            Method::POST,
            "/api/users",
            Some(&owner),
            Some(create("alice", "100")),
        )
        .await
        .json()["user"]
        .clone();
    let alice_path = format!("/api/users/{}", alice["id"]);
    server.call(Method::DELETE, &alice_path, Some(&owner), None).await;
    let bob = server
        .call(Method::POST, "/api/users", Some(&owner), Some(create("bob", "0")))
        .await
        .json()["user"]
        .clone();

    let edit = json!({ "permissions": "180", "roles": [], "version": alice["version"] });
    let stale = server
        .call(Method::PATCH, &alice_path, Some(&owner), Some(edit))
        .await;

    assert_ne!(bob["id"], alice["id"]);
    assert_eq!(stale.status, StatusCode::NOT_FOUND);
    let listed = server.call(Method::GET, "/api/users", Some(&owner), None).await;
    assert_eq!(listed.json()[1]["username"], "bob");
    assert_eq!(listed.json()[1]["permissions"], "0");
}

#[tokio::test]
async fn a_denied_request_is_audited_by_its_route_rather_than_its_path() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let (grace, temporary) = server.user(&owner, "grace", "1").await;
    let change = json!({ "current": temporary, "next": "grace chose this one" });
    server
        .call(Method::POST, "/api/account/password", Some(&grace), Some(change))
        .await;

    let long = format!("/api/users/{}", "A".repeat(4000));
    let denied = server.call(Method::DELETE, &long, Some(&grace), None).await;

    assert_eq!(denied.code(), "forbidden");
    let audit = server
        .call(
            Method::GET,
            "/api/audit?action=permission_denied",
            Some(&owner),
            None,
        )
        .await;
    assert_eq!(audit.json()["entries"][0]["target"], "DELETE /api/users/{id}");
}

#[tokio::test]
async fn an_audit_filter_naming_no_possible_user_is_refused_before_it_is_recorded() {
    let server = Server::new().await;
    let owner = server.owner().await;

    let path = format!("/api/audit/export.csv?actor={}", "Z".repeat(33));
    let export = server.call(Method::GET, &path, Some(&owner), None).await;

    assert_eq!(export.status, StatusCode::BAD_REQUEST);
    assert_eq!(export.code(), "invalid_request");
    let audit = server
        .call(
            Method::GET,
            "/api/audit?action=audit_exported",
            Some(&owner),
            None,
        )
        .await;
    assert_eq!(audit.json()["entries"], json!([]));
}

#[tokio::test]
async fn the_session_cookie_outlives_the_browser_only_when_asked() {
    let server = Server::new().await;
    server.owner().await;
    let login = |remember: Option<bool>| {
        let mut body = json!({ "username": "ada", "password": OWNER_PASSWORD });
        if let Some(remember) = remember {
            body["remember"] = json!(remember);
        }
        Server::request(Method::POST, "/api/auth/login", None, Some(body))
    };

    let mut cookies = Vec::new();
    for remember in [None, Some(false), Some(true)] {
        server.clock.advance(SignedDuration::from_secs(2));
        let reply = server.send(login(remember)).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
        cookies.push(reply.headers[header::SET_COOKIE].to_str().unwrap().to_owned());
    }

    for browser_only in &cookies[..2] {
        assert!(!browser_only.contains("Max-Age"), "{browser_only}");
        assert!(!browser_only.contains("Expires"), "{browser_only}");
        assert!(browser_only.contains("; HttpOnly; SameSite=Strict"));
    }
    assert!(cookies[2].ends_with(&format!("; Max-Age={}", 7 * 24 * 3600)));
}

#[tokio::test]
async fn a_request_for_a_name_observer_was_not_given_is_refused() {
    let server = Server::new().await;
    server.owner().await;
    let login = |host: &str| {
        Request::post("/api/auth/login")
            .header(header::HOST, host)
            .header(header::ORIGIN, format!("http://{host}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                json!({ "username": "ada", "password": "not the password" }).to_string(),
            ))
            .unwrap()
    };

    // A stranger's page whose name now resolves to this host would pass as its own origin.
    let rebound = server.send(login("rebind.attacker.example:40125")).await;
    let read = server
        .send(
            Request::get("/api/setup")
                .header(header::HOST, "rebind.attacker.example:40125")
                .body(Body::empty())
                .unwrap(),
        )
        .await;

    assert_eq!(rebound.status, StatusCode::MISDIRECTED_REQUEST);
    assert_eq!(rebound.code(), "unknown_host");
    assert_eq!(read.code(), "unknown_host");
    for known in [
        "OBSERVER.test:40125",
        "localhost:40125",
        "127.0.0.1:40125",
        "192.168.1.20:40125",
        "[::1]:40125",
    ] {
        server.clock.advance(SignedDuration::from_secs(2));
        let reply = server.send(login(known)).await;
        assert_eq!(reply.code(), "invalid_credentials", "{known}");
    }
}

/// A folder of the test's host, as its platform writes paths.
fn folder(name: &str) -> String {
    if cfg!(windows) {
        format!(r"C:\FXServer\{name}")
    } else {
        format!("/srv/fxserver/{name}")
    }
}

fn launch_settings() -> Value {
    json!({
        "dataPath": folder("server-data"),
        "cfgFile": "server.cfg",
        "edition": "fivemLegacy",
        "onesync": "on",
        "autoStart": true,
        "txadminEvents": false,
        "extraArguments": [{ "name": "sv_enforceGameBuild", "value": "3258" }],
        "hangDetection": true,
        "hangTimeoutSeconds": 360,
        "stopHoldSeconds": 60,
    })
}

const LAUNCH: &str = "/api/servers/default/launch";

/// A change made from `version`, the one last read.
fn change(settings: Value, version: Option<i64>) -> Value {
    let mut change = json!({ "version": version });
    change["settings"] = settings;
    change
}

#[tokio::test]
async fn the_owner_reads_and_saves_the_launch_settings_with_their_password_again() {
    let server = Server::new().await;
    let owner = server.owner().await;

    let unset = server.call(Method::GET, LAUNCH, Some(&owner), None).await;
    let saved = server
        .call(
            Method::PUT,
            LAUNCH,
            Some(&owner),
            Some(change(launch_settings(), None)),
        )
        .await;
    let read = server.call(Method::GET, LAUNCH, Some(&owner), None).await;
    let mut edited = launch_settings();
    edited["onesync"] = json!("legacy");
    let outdated = server
        .call(
            Method::PUT,
            LAUNCH,
            Some(&owner),
            Some(change(edited.clone(), None)),
        )
        .await;
    server.clock.advance(SignedDuration::from_mins(11));
    let stale = server
        .call(Method::PUT, LAUNCH, Some(&owner), Some(change(edited, Some(1))))
        .await;

    assert_eq!(unset.status, StatusCode::OK);
    assert_eq!(unset.json(), Value::Null);
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text);
    assert_eq!(
        saved.json(),
        json!({ "settings": launch_settings(), "version": 1, "legacyBuildPath": null })
    );
    assert_eq!(read.json(), saved.json());
    assert_eq!(outdated.status, StatusCode::CONFLICT);
    assert_eq!(outdated.code(), "conflict");
    assert_eq!(stale.code(), "reauth_required");
}

#[tokio::test]
async fn launch_settings_with_issues_are_refused_with_each_issue() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let mut settings = launch_settings();
    settings["cfgFile"] = json!("../server.cfg");
    settings["extraArguments"] = json!([{ "name": "exec", "value": "other.cfg; quit" }]);
    settings["hangTimeoutSeconds"] = json!(30);
    settings["stopHoldSeconds"] = json!(3);
    let mut unknown = launch_settings();
    unknown["onesync"] = json!("sometimes");

    let refused = server
        .call(Method::PUT, LAUNCH, Some(&owner), Some(change(settings, None)))
        .await;
    let malformed = server
        .call(Method::PUT, LAUNCH, Some(&owner), Some(change(unknown, None)))
        .await;
    let bare = server
        .call(Method::PUT, LAUNCH, Some(&owner), Some(launch_settings()))
        .await;

    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        refused.json(),
        json!({
            "code": "invalid_launch_settings",
            "params": { "issues": [
                { "field": "cfgFile", "index": null, "problem": "invalidCfgFile" },
                { "field": "argumentName", "index": 0, "problem": "reserved" },
                { "field": "argumentValue", "index": 0, "problem": "forbiddenCharacter" },
                { "field": "hangTimeoutSeconds", "index": null, "problem": "outOfRange" },
                { "field": "stopHoldSeconds", "index": null, "problem": "outOfRange" },
            ] },
        })
    );
    assert_eq!(malformed.code(), "invalid_request");
    assert_eq!(bare.code(), "invalid_request", "the version is required");
    let stored = server.call(Method::GET, LAUNCH, Some(&owner), None).await;
    assert_eq!(stored.json(), Value::Null);
}

#[tokio::test]
async fn a_user_holding_every_permission_still_cannot_touch_the_launch_settings() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let (grace, temporary) = server.user(&owner, "grace", "fff").await;
    let password = json!({ "current": temporary, "next": "grace chose this one" });
    server
        .call(
            Method::POST,
            "/api/account/password",
            Some(&grace),
            Some(password),
        )
        .await;

    let read = server.call(Method::GET, LAUNCH, Some(&grace), None).await;
    let write = server
        .call(
            Method::PUT,
            LAUNCH,
            Some(&grace),
            Some(change(launch_settings(), None)),
        )
        .await;

    assert_eq!(read.status, StatusCode::FORBIDDEN);
    assert_eq!(read.code(), "owner_only");
    assert_eq!(write.code(), "owner_only");
    let denied = server
        .call(
            Method::GET,
            "/api/audit?action=permission_denied",
            Some(&owner),
            None,
        )
        .await;
    let entries = denied.json()["entries"].clone();
    assert_eq!(entries.as_array().unwrap().len(), 1);
    assert_eq!(entries[0]["target"], "PUT /api/servers/default/launch");
    assert_eq!(entries[0]["actorName"], "grace");
    assert_eq!(entries[0]["server"], "default");
}

#[tokio::test]
async fn what_is_done_through_a_server_s_route_is_audited_against_that_server() {
    let server = Server::new().await;
    let owner = server.owner().await;
    server.member(&owner, "grace", "1").await;
    server
        .call(
            Method::PUT,
            LAUNCH,
            Some(&owner),
            Some(change(launch_settings(), None)),
        )
        .await;

    let entries = |query: &'static str| {
        let server = &server;
        let owner = &owner;
        async move {
            let page = server.call(Method::GET, query, Some(owner), None).await;
            page.json()["entries"].as_array().unwrap().clone()
        }
    };
    let all = entries("/api/audit?limit=100").await;
    let about = |action: &str| {
        all.iter()
            .find(|entry| entry["action"] == action)
            .map(|entry| entry["server"].clone())
    };
    let default = entries("/api/audit?server=default&limit=100").await;

    assert_eq!(about("launch_settings_changed"), Some(json!("default")));
    assert_eq!(about("user_created"), Some(Value::Null));
    assert!(default.iter().all(|entry| entry["server"] == "default"));
    assert!(
        default
            .iter()
            .any(|entry| entry["action"] == "launch_settings_changed")
    );
}
