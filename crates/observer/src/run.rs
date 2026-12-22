use std::io;
use std::net::SocketAddr;
use std::time::{Duration, Instant, SystemTime};

use anyhow::Context;
use axum::Router;
use observer_app::nodes::{Hub, HubSetup, Node, NodeSetup};
use observer_app::{
    Accounts, Artifacts, ArtifactsSetup, ArtifactsTask, AuditLog, BuildArchive, BuildArchiveSetup,
    BuildCatalog, Clock, Features, FeaturesSetup, OwnPaths, PasswordCost, Schedule, ScheduleTimings, Servers,
    Supervision, Takeover, Updates, UpdatesSetup,
};
use observer_artifacts::Http;
use observer_artifacts::catalog::Catalog;
use observer_artifacts::releases::{ReleaseKey, Releases};
use observer_domain::audit::StopSource;
use observer_domain::features::Feature;
use observer_store::{BackupKind, Database};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tracing::{error, info, warn};

use crate::config::{Config, DataPaths, HttpConfig, HubTls};
#[cfg(any(windows, target_os = "linux"))]
use crate::fxserver_rights::FolderRights;
use crate::server_run::{Runs, ServerLine, Shared, close};
use crate::shutdown::{Signals, StopRequest};
use crate::update::{self, Arrival, Probation, RanBefore, Relaunch, Returned};
use crate::watchdog::Watchdog;
use crate::{BUILD, lock, logging, setup, sftp};

/// In a build with the `test-catalog` feature, the version this Observer takes itself for, so
/// that the test release is newer; the Observer it starts does not inherit it.
#[cfg(feature = "test-catalog")]
pub const TEST_VERSION: &str = "OBSERVER_TEST_VERSION";

const DAILY: Duration = Duration::from_hours(24);
const BACKUP_CHECK_INTERVAL: Duration = Duration::from_hours(1);
const UPKEEP_INTERVAL: Duration = Duration::from_mins(1);
const AUDIT_FOLLOW_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Debug, Default, clap::Args)]
pub struct RunArgs {
    /// Run FXServer as this local account, apart from Observer, which must then run as root: a
    /// resource can no longer read Observer's data. `observer service print-unit
    /// --fxserver-account` prints the unit that does it.
    #[cfg(target_os = "linux")]
    #[arg(long, value_name = "NAME")]
    fxserver_account: Option<String>,
    /// Show neither the status window nor the tray icon.
    #[cfg(windows)]
    #[arg(long)]
    no_window: bool,
    /// Set when the Windows service manager runs Observer, which then shows no window.
    #[cfg(windows)]
    #[arg(skip)]
    service: Option<crate::windows_service::Managed>,
}

#[cfg(windows)]
impl RunArgs {
    pub fn service(managed: crate::windows_service::Managed) -> Self {
        Self {
            no_window: true,
            service: Some(managed),
        }
    }
}

/// How `observer run` ended.
pub enum Exit {
    Stopped,
    /// A new release, or the previous one, starts in this one's place.
    Relaunch(Relaunch),
}

pub async fn run(
    config: Config,
    #[cfg_attr(
        not(windows),
        expect(unused_mut, reason = "only a Windows service takes its stops")
    )]
    mut args: RunArgs,
) -> anyhow::Result<Exit> {
    #[cfg(windows)]
    if args.service.is_none() && !args.no_window && crate::windows_service::runs(&config) {
        println!(
            "Observer runs as the Windows service; its panel is at {}",
            setup::panel_url(config.http.listen)
        );
        let listen = config.http.listen;
        tokio::task::spawn_blocking(move || crate::desktop::companion::run(listen))
            .await
            .context("the tray icon's thread failed")?
            .context("cannot show the tray icon")?;
        return Ok(Exit::Stopped);
    }
    let paths = config.paths();
    let _lock = lock::acquire(&paths.root)?;
    let log_guard = logging::init(&config.log.level, &paths.logs)?;
    #[cfg(windows)]
    let stops = args.service.as_mut().and_then(|service| service.stops.take());
    #[cfg(windows)]
    let mut signals = match stops {
        Some(stops) => Signals::service(stops),
        None => Signals::listen().context("cannot listen for stop requests")?,
    };
    #[cfg(not(windows))]
    let mut signals = Signals::listen().context("cannot listen for stop requests")?;

    info!(version = BUILD.version, commit = BUILD.commit, data_dir = %paths.root.display(), "starting Observer");
    let watchdog = match Watchdog::start(tokio::runtime::Handle::current().metrics()) {
        Ok(watchdog) => Some(watchdog),
        Err(error) => {
            warn!(%error, "cannot watch the threads of the async runtime");
            None
        }
    };

    let executable = std::env::current_exe().context("cannot tell where this executable is")?;
    let (mut probation, returned) = match update::arrive(&paths, &executable).await? {
        Arrival::Plain => (None, None),
        Arrival::Probation(probation) => (Some(probation), None),
        Arrival::Returned(returned) => (None, Some(returned)),
        Arrival::RolledBack(relaunch) => return Ok(Exit::Relaunch(relaunch)),
    };
    let started = Started { executable, returned };
    let exit = match run_until_stopped(config, args, &paths, &mut signals, &mut probation, started).await {
        Ok(exit) => exit,
        Err(error) => match probation {
            Some(probation) => {
                error!("the new release of Observer did not start: {error:#}");
                Exit::Relaunch(probation.roll_back()?)
            }
            None => return Err(error),
        },
    };

    drop(watchdog);
    info!("Observer stopped");
    drop(log_guard);
    signals.release();
    Ok(exit)
}

/// What this start of Observer knows of an update before it serves.
struct Started {
    executable: std::path::PathBuf,
    returned: Option<Returned>,
}

#[expect(
    clippy::too_many_lines,
    reason = "Observer's start, then its stop, each step in the order it must take"
)]
async fn run_until_stopped(
    config: Config,
    args: RunArgs,
    paths: &DataPaths,
    signals: &mut Signals,
    probation: &mut Option<Probation>,
    started: Started,
) -> anyhow::Result<Exit> {
    let db = Database::open(&paths.database, &paths.backups)
        .await
        .with_context(|| format!("cannot open {}", paths.database.display()))?;
    let clock = Clock::system();
    if let Some(returned) = &started.returned {
        returned.record(&db, &clock, &paths.root).await;
    }
    #[cfg(feature = "test-catalog")]
    if probation.is_some() && std::env::var_os("OBSERVER_TEST_FAIL_UPDATE").is_some() {
        anyhow::bail!("OBSERVER_TEST_FAIL_UPDATE makes the new release fail as it starts");
    }
    let observer_started = clock.now();
    // Before every optional feature: one that is off now is never built.
    let features = Features::load(FeaturesSetup {
        db: db.clone(),
        clock: clock.clone(),
        host_off: config.host_off(),
        sftp: config.sftp.as_ref().map(|sftp| sftp.listen),
        hub: config.hub.as_ref().map(|hub| hub.listen),
        data_dir: paths.root.clone(),
    })
    .await?;
    announce_features(&features);
    let accounts = Accounts::new(db.clone(), clock.clone(), PasswordCost::STANDARD).await?;
    let audit = AuditLog::new(db.clone(), clock.clone());
    let servers = Servers::new(db.clone(), clock.clone());
    let instance_id = db.instance_id().await?;
    let files = observer_app::Files::new(db.clone(), clock.clone(), accounts.clone())
        .with_features(features.clone())
        .with_servers(servers.clone());
    // Observer's own folders and files, which neither SFTP nor the tools reach.
    let own_paths = OwnPaths::new(&paths.root, &config.path);
    // Before the servers, whose builds are installed from it once Cfx.re no longer offers them,
    // and which share its catalog.
    let (catalog, http) = sources()?;
    let catalog = BuildCatalog::new(catalog, db.clone(), clock.clone());
    let (archive, archiving) = BuildArchive::start(BuildArchiveSetup {
        db: db.clone(),
        clock: clock.clone(),
        default_root: paths.root.join("build-archive"),
        artifacts: paths.artifacts.clone(),
        catalog: catalog.clone(),
        http: http.clone(),
        servers: servers.clone(),
        own: own_paths.paths().to_vec(),
    })
    .await
    .context("cannot start the build archive")?;
    // A folder the owner named outside the data folder is Observer's too.
    let own_paths = own_paths.with(archive.root().to_path_buf());
    // Before the servers' supervisions, which start FXServer as this account from its first spawn.
    #[cfg(windows)]
    let fxserver_account = args
        .service
        .as_ref()
        .and_then(|service| service.fxserver_account.clone());
    #[cfg(windows)]
    let run_as = match fxserver_account.as_deref() {
        Some(name) => Some(std::sync::Arc::new(crate::windows_service::log_on(name)?)),
        None => None,
    };
    #[cfg(target_os = "linux")]
    let run_as = match args.fxserver_account.as_deref() {
        Some(name) => Some(std::sync::Arc::new(crate::fxserver_rights::account(name)?)),
        None => None,
    };
    #[cfg(windows)]
    let rights = match &fxserver_account {
        Some(name) => Some(FolderRights {
            grantee: observer_platform::acl::Sid::of_account(name)
                .with_context(|| format!("cannot find the account {name}"))?,
            account: name.clone(),
            record: paths.fxserver_folders.clone(),
            own: own_paths.paths().to_vec(),
            servers: servers.clone(),
            features: features.clone(),
            running: None,
        }),
        None => None,
    };
    #[cfg(target_os = "linux")]
    let rights = match &run_as {
        Some(account) => {
            let rights = FolderRights {
                grantee: account.uid(),
                account: account.name.clone(),
                record: paths.fxserver_folders.clone(),
                own: own_paths.paths().to_vec(),
                servers: servers.clone(),
                features: features.clone(),
                running: None,
            };
            let (kept_out, artifacts) = (own_paths.paths().to_vec(), paths.artifacts.clone());
            let keeper = rights.clone();
            tokio::task::spawn_blocking(move || keeper.keep_out(&kept_out, &artifacts))
                .await
                .context("the pass over Observer's folders failed")??;
            Some(rights)
        }
        None => None,
    };
    #[cfg(feature = "test-catalog")]
    let schedule = test_schedule()?;
    #[cfg(not(feature = "test-catalog"))]
    let schedule = ScheduleTimings::default();
    let livekit = observer_app::livekit::LiveKit::new(db.clone(), clock.clone())?;
    livekit.load().await?;
    let shared = Shared {
        db: db.clone(),
        clock: clock.clone(),
        features: features.clone(),
        accounts: accounts.clone(),
        audit: audit.clone(),
        servers: servers.clone(),
        files: files.clone(),
        own_paths: own_paths.clone(),
        paths: paths.clone(),
        catalog,
        http,
        archive: archive.clone(),
        panel: config.http.listen,
        bridges: observer_fxserver::bridge::Bridges::default(),
        #[cfg(any(windows, target_os = "linux"))]
        run_as,
        schedule,
        livekit: livekit.clone(),
    };
    // Each server's services, before FXServer boots: the default server first, whose controls the
    // window has, and which the updates follow.
    let mut runs = Runs::default();
    let listed = servers.list(features.runs(Feature::Servers)).await?.servers;
    for server in &listed {
        runs.start(&shared, &server.id).await?;
    }
    runs.publish(&listed);
    let first = runs.first();
    let (updates, updating, mut takeovers) = if features.runs(Feature::Updates) {
        let (releases, testing) = releases()?;
        let (updates, task, takeovers) = Updates::start(UpdatesSetup {
            db: db.clone(),
            clock: clock.clone(),
            data_dir: paths.root.clone(),
            releases,
            executable: started.executable.clone(),
            current: current_version()?,
            development: BUILD.commit.is_none() && !testing,
            supervision: first.supervision.clone(),
            schedule: first.schedule.status(),
        })
        .await;
        let switched = features.switched(Feature::Updates, move || task.close());
        (Some(updates), Some(switched), Some(takeovers))
    } else {
        (None, None, None)
    };

    let listener = TcpListener::bind(config.http.listen)
        .await
        .with_context(|| format!("cannot listen on {}", config.http.listen))?;
    announce(&config.http);
    // Right after the panel's, so that a port another program holds stops Observer before FXServer
    // starts, as SFTP's does.
    let hub = match &config.hub {
        Some(hub_config) if features.runs(Feature::Hub) => {
            let hub = Hub::start(HubSetup {
                db: db.clone(),
                clock: clock.clone(),
                data_dir: paths.root.clone(),
                url: hub_config.url.clone(),
                port: hub_config.listen.port(),
                tls: hub_config.tls == HubTls::Own,
                version: current_version()?.to_string(),
            })?;
            let nodes_port = TcpListener::bind(hub_config.listen)
                .await
                .with_context(|| format!("cannot listen for nodes on {}", hub_config.listen))?;
            info!(listen = %hub_config.listen, "listening for nodes");
            Some((hub, nodes_port))
        }
        _ => None,
    };
    let node = if features.runs(Feature::Node) {
        Some(
            Node::load(NodeSetup {
                db: db.clone(),
                clock: clock.clone(),
                data_dir: paths.root.clone(),
                version: current_version()?.to_string(),
            })
            .await?,
        )
    } else {
        None
    };
    // Whether the tools are on or not, an interrupted write leaves a file half Observer's.
    runs.recover(observer_started).await;
    // Whether or not SFTP is on now, a crash may have left uploads from when it was.
    if let Err(error) = observer_sftp::sweep_uploads(&files).await {
        warn!(%error, "the temporary SFTP uploads could not all be removed");
    }
    let sftp_port = sftp::Port {
        features: features.clone(),
        files: files.clone(),
        refused: own_paths.paths().to_vec(),
    };
    // Right after the panel's port, so that a port `observer.toml` names and another program
    // holds stops Observer before FXServer starts. An address given in the panel is opened by
    // the port's keeper instead: taken, it holds SFTP back, never Observer.
    let sftp_pinned = match &config.sftp {
        Some(sftp) if features.runs(Feature::Sftp) => {
            let serving = sftp_port
                .open(sftp.listen)
                .await
                .with_context(|| format!("cannot listen for SFTP on {}", sftp.listen))?;
            Some(serving)
        }
        _ => None,
    };
    let setup_token = setup::offer_link(&accounts, config.http.listen).await?;

    let stop = CancellationToken::new();
    let discord =
        observer_app::discord::Discord::new(db.clone(), clock.clone(), accounts.clone(), &config.http.hosts)?;
    // Kept until Observer stops, which stops it.
    #[cfg(feature = "test-catalog")]
    let (discord, _fake_discord) = match test_discord().await {
        Some(fake) => (
            observer_app::discord::Discord::local(
                db.clone(),
                clock.clone(),
                accounts.clone(),
                &config.http.hosts,
                fake.port,
            ),
            Some(fake),
        ),
        None => (discord, None),
    };
    let services = observer_web::Services {
        accounts: accounts.clone(),
        audit: audit.clone(),
        servers: servers.clone(),
        files: files.clone(),
        features: features.clone(),
        updates: updates.clone(),
        discord: discord.clone(),
        livekit: livekit.clone(),
        crash_notes: observer_app::CrashNotes::new(db.clone(), clock.clone()),
        hub: hub.as_ref().map(|(hub, _)| hub.clone()),
        node: node.clone(),
        build_archive: Some(archive.clone()),
    };
    let state = observer_web::AppState::new(
        BUILD,
        services,
        &instance_id,
        &config.http.hosts,
        &config.http.trusted_proxies,
        observer_web::Bootstrap {
            // Observer may have been started from anywhere: the owner looks for the file itself.
            config_file: std::path::absolute(&config.path).unwrap_or_else(|_| config.path.clone()),
            listen: config.http.listen,
        },
    );
    let live = state.live.clone();
    // Before FXServer starts with Observer, so that the first samples show its start.
    runs.serve(&shared, &state);
    let server = tokio::spawn(serve(listener, observer_web::router(state.clone()), stop.clone()));
    let hubbing = hub.map(|(hub, nodes_port)| {
        let accepting = tokio::spawn(accept_nodes(hub.clone(), nodes_port));
        features.switched(Feature::Hub, move || async move {
            accepting.abort();
            hub.close();
            hub.closed().await;
        })
    });
    let linking = node.map(|node| {
        let link_stop = CancellationToken::new();
        let link = tokio::spawn(observer_web::run_node_link(
            state.clone(),
            node,
            link_stop.clone(),
        ));
        features.switched(Feature::Node, move || async move {
            link_stop.cancel();
            let _ = link.await;
        })
    });
    let backups = tokio::spawn(daily_backups(db.clone(), stop.clone()));
    let upkeep = tokio::spawn(upkeep(
        accounts.clone(),
        audit.clone(),
        files.clone(),
        stop.clone(),
    ));
    let sftp = tokio::spawn(sftp::keep(sftp_port, sftp_pinned, stop.clone()));
    let audit_feed = tokio::spawn(publish_audit(audit.clone(), stop.clone()));
    // Reads the Discord accounts' roles again every two minutes; nothing while Discord is not set up.
    let discord_roles = tokio::spawn(discord.run(stop.clone()));
    let first = runs.first();
    let mut host = Host::start(HostSetup {
        args,
        supervision: &first.supervision,
        servers: runs.lines(),
        schedule: first.schedule.clone(),
        accounts,
        listen: config.http.listen,
        data_dir: &paths.root,
        setup_token,
        signals,
    });
    // After an update, each FXServer comes back if it ran before, whatever the settings say.
    let ran_before = match (&probation, &started.returned) {
        (Some(probation), _) => probation.ran_before(),
        (None, Some(returned)) => returned.ran.clone(),
        (None, None) => RanBefore::default(),
    };
    // Before FXServer first starts, which writes in its server's folder as its own account.
    let following_rights = match rights {
        Some(mut rights) => {
            rights.running = Some(runs.lines());
            if let Err(error) = rights.follow().await {
                warn!("cannot give FXServer's account the server folders: {error:#}");
            }
            Some(rights.watch(stop.clone()))
        }
        None => None,
    };
    runs.boot(&ran_before).await;
    if let Some(probation) = probation.take()
        && let Some(outcome) = probation.confirm(&db, &clock).await
        && let Some(updates) = &updates
    {
        updates.settled(outcome);
    }

    // Servers added or removed while Observer runs start and stop as the registry says.
    let mut registry = servers.registry_changes();
    let mut switches = features.running();
    let (first, takeover) = loop {
        tokio::select! {
            request = signals.next() => break (request, None),
            Some(takeover) = next_takeover(&mut takeovers) => break (
                StopRequest { shortened: false, from: StopSource::Update },
                Some(takeover),
            ),
            Ok(()) = registry.changed() => runs.follow(&shared, &state).await,
            Ok(()) = switches.changed() => runs.follow(&shared, &state).await,
        }
    };
    info!(shortened = first.shortened, from = ?first.from, "stopping Observer");
    host.stopping();
    // Before anything stops: an install under way must not hand over in the middle of the stop.
    close(updating).await;
    // A node's hub sees it leave, and a hub's nodes see it go, before the servers stop.
    close(linking).await;
    close(hubbing).await;
    runs.stopping().await;
    // Before FXServer stops, so that the log names who stopped it even if the stop goes wrong.
    if let Err(error) = audit.record_stop(first.from).await {
        warn!(%error, "cannot audit the stop of Observer");
    }
    let scheduled = takeover.as_ref().and_then(|takeover| takeover.scheduled.clone());
    // Before they stop: the next Observer starts again those that ran.
    let others_ran = runs.others_running();
    runs.stop_fxservers(signals, first, scheduled).await;
    runs.close().await;
    // The rooms of the views the servers' stop ended close before the database does.
    livekit.close_all().await;
    // Its download stops with Observer; the job's end is audited.
    archiving.close().await;
    stop.cancel();
    if let Some(following) = following_rights {
        let _ = following.await;
    }
    if let Err(error) = sftp.await {
        error!(%error, "the task that keeps SFTP's port failed");
    }
    live.shutdown().await;

    join(server, [backups, upkeep, audit_feed, discord_roles]).await?;
    // Once the audit's last entries went out, Observer's own stop among them.
    runs.finish().await?;
    db.close().await.context("cannot close the database")?;
    // Before the release, so that the tray icon leaves the notification area while Windows lets
    // the process run.
    host.close().await;

    Ok(match takeover {
        // Once nothing holds the data folder's files, the database included.
        Some(takeover) => Exit::Relaunch(update::hand_over(
            &takeover,
            others_ran,
            paths,
            &started.executable,
        )),
        None => Exit::Stopped,
    })
}

/// Connections to the nodes' port between their opening and their proof.
const OPENINGS_AT_ONCE: usize = 64;

/// Takes the nodes' connections on the hub's port, each in a task of its own, until the feature
/// stops or Observer does.
async fn accept_nodes(hub: Hub, listener: TcpListener) {
    let acceptor = match hub.acceptor() {
        Ok(acceptor) => acceptor,
        Err(error) => {
            error!(%error, "the nodes' port cannot serve TLS");
            return;
        }
    };
    // Each connection before its proof costs a TLS handshake and two waits: a stranger who opens
    // many is kept to these, while the nodes already linked go on.
    let opening = std::sync::Arc::new(tokio::sync::Semaphore::new(OPENINGS_AT_ONCE));
    loop {
        let (tcp, peer) = match listener.accept().await {
            Ok(accepted) => accepted,
            Err(error) => {
                warn!(%error, "a node's connection could not be taken");
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        let Ok(permit) = std::sync::Arc::clone(&opening).try_acquire_owned() else {
            tracing::debug!(%peer, "too many connections open their handshake on the nodes' port");
            continue;
        };
        let (hub, acceptor) = (hub.clone(), acceptor.clone());
        tokio::spawn(async move {
            match acceptor.accept(tcp).await {
                Ok(socket) => hub.serve(socket, permit).await,
                Err(error) => tracing::debug!(%error, %peer, "a connection to the nodes' port failed"),
            }
        });
    }
}

/// The next executable an install hands over, or never when updates are off.
async fn next_takeover(takeovers: &mut Option<mpsc::Receiver<Takeover>>) -> Option<Takeover> {
    match takeovers {
        Some(takeovers) => takeovers.recv().await,
        None => std::future::pending().await,
    }
}

/// Where releases are checked: GitHub with the release key this build carries, or, in a build
/// with the `test-catalog` feature, the test releases server when `OBSERVER_TEST_RELEASES` names
/// its port, with the test key. Says whether it is the test server.
fn releases() -> anyhow::Result<(Releases, bool)> {
    #[cfg(feature = "test-catalog")]
    if let Some(port) = std::env::var_os("OBSERVER_TEST_RELEASES") {
        let port: u16 = port
            .to_str()
            .and_then(|port| port.parse().ok())
            .with_context(|| format!("OBSERVER_TEST_RELEASES is not a port: {}", port.display()))?;
        warn!(port, "releases come from the test server, not GitHub");
        let key = observer_artifacts::releases::fake::test_key();
        return Ok((Releases::local(port, Some(key)), true));
    }
    Ok((Releases::github(ReleaseKey::published())?, false))
}

/// The version this Observer runs, as updates compare it with releases.
fn current_version() -> anyhow::Result<semver::Version> {
    #[cfg(feature = "test-catalog")]
    if let Some(version) = std::env::var_os(TEST_VERSION) {
        let version = version.to_string_lossy();
        warn!(%version, "this Observer takes itself for another version");
        return semver::Version::parse(&version).with_context(|| format!("{TEST_VERSION} is not a version"));
    }
    semver::Version::parse(BUILD.version).context("this build's version does not parse")
}

/// What the host shows of Observer besides its console: the status window and the tray icon on
/// Windows, or the state of the service to the service control manager; the state of the service
/// to systemd on Linux.
struct Host {
    #[cfg(windows)]
    desktop: Option<crate::desktop::Desktop>,
    #[cfg(windows)]
    service: Option<crate::windows_service::ServiceHost>,
    #[cfg(target_os = "linux")]
    readiness: crate::systemd::Readiness,
}

#[cfg_attr(
    not(windows),
    expect(dead_code, reason = "the window takes what Linux leaves")
)]
struct HostSetup<'a> {
    args: RunArgs,
    supervision: &'a Supervision,
    servers: watch::Receiver<Vec<ServerLine>>,
    schedule: Schedule,
    accounts: Accounts,
    listen: SocketAddr,
    data_dir: &'a std::path::Path,
    setup_token: Option<observer_app::SetupToken>,
    signals: &'a Signals,
}

impl Host {
    /// Once the panel listens, before FXServer starts with Observer.
    #[cfg_attr(
        not(any(windows, target_os = "linux")),
        expect(clippy::needless_pass_by_value, reason = "the window takes what Linux leaves")
    )]
    fn start(setup: HostSetup<'_>) -> Self {
        #[cfg(windows)]
        {
            if let Some(managed) = setup.args.service {
                return Self {
                    desktop: None,
                    service: Some(crate::windows_service::ServiceHost::start(
                        managed.report,
                        setup.servers,
                    )),
                };
            }
            let desktop = (!setup.args.no_window).then(|| {
                crate::desktop::Desktop::start(crate::desktop::DesktopSetup {
                    runtime: tokio::runtime::Handle::current(),
                    supervision: setup.supervision.clone(),
                    servers: setup.servers,
                    schedule: setup.schedule,
                    accounts: setup.accounts,
                    listen: setup.listen,
                    data_dir: setup.data_dir.to_path_buf(),
                    setup: setup.setup_token,
                    stop: setup.signals.requests(),
                    build: BUILD,
                })
            });
            Self {
                desktop,
                service: None,
            }
        }
        #[cfg(not(windows))]
        {
            Self {
                #[cfg(target_os = "linux")]
                readiness: crate::systemd::Readiness::start(
                    setup.supervision,
                    setup.servers,
                    setup.listen.port(),
                ),
            }
        }
    }

    fn stopping(&mut self) {
        #[cfg(windows)]
        if let Some(desktop) = &self.desktop {
            desktop.stopping();
        }
        #[cfg(windows)]
        if let Some(service) = &mut self.service {
            service.stopping();
        }
        #[cfg(target_os = "linux")]
        self.readiness.stopping();
    }

    async fn close(self) {
        #[cfg(windows)]
        if let Some(desktop) = self.desktop {
            desktop.close().await;
        }
        #[cfg(windows)]
        if let Some(service) = self.service {
            service.close().await;
        }
        #[cfg(target_os = "linux")]
        self.readiness.close().await;
    }
}

/// What a server's builds stand on.
pub(crate) struct Builds<'a> {
    pub db: &'a Database,
    pub clock: &'a Clock,
    pub accounts: &'a Accounts,
    pub servers: &'a Servers,
    pub supervision: &'a Supervision,
    pub schedule: &'a Schedule,
    pub paths: &'a DataPaths,
    pub catalog: &'a BuildCatalog,
    pub http: &'a Http,
    pub archive: &'a BuildArchive,
}

/// FXServer's builds, listed and downloaded from Cfx.re. After the schedule, whose next restart a
/// build can wait for.
pub(crate) async fn builds(builds: Builds<'_>) -> anyhow::Result<(Artifacts, ArtifactsTask)> {
    let Builds {
        db,
        clock,
        accounts,
        servers,
        supervision,
        schedule,
        paths,
        catalog,
        http,
        archive,
    } = builds;
    let root = &paths.artifacts;
    #[cfg(feature = "test-catalog")]
    let probation = test_probation()?;
    #[cfg(not(feature = "test-catalog"))]
    let probation = None;
    let setup = ArtifactsSetup {
        db: db.clone(),
        clock: clock.clone(),
        root: root.clone(),
        accounts: accounts.clone(),
        servers: servers.clone(),
        supervision: supervision.clone(),
        schedule: schedule.status(),
        catalog: catalog.clone(),
        http: http.clone(),
        archive: Some(archive.clone()),
    };
    Artifacts::start(setup, |timings| {
        if let Some(stable_for) = probation {
            timings.stable_for = stable_for;
        }
    })
    .await
    .with_context(|| format!("cannot use {} for FXServer builds", root.display()))
}

/// How long a new build must stay up to pass its probation in the browser tests, so that they see
/// one pass: the seconds `OBSERVER_TEST_PROBATION` names, Observer's ten minutes without it.
#[cfg(feature = "test-catalog")]
fn test_probation() -> anyhow::Result<Option<Duration>> {
    let Some(seconds) = test_seconds("OBSERVER_TEST_PROBATION")? else {
        return Ok(None);
    };
    warn!(
        seconds,
        "a new build passes its probation after this many seconds up, not ten minutes"
    );
    Ok(Some(Duration::from_secs(seconds)))
}

/// The schedule's timings in the browser tests, so that they see the memory limit restart a run: a
/// run settles after the seconds `OBSERVER_TEST_MEMORY_SETTLED` names rather than an hour, and the
/// restart comes the seconds `OBSERVER_TEST_MEMORY_LEAD` names ahead rather than ten minutes.
#[cfg(feature = "test-catalog")]
fn test_schedule() -> anyhow::Result<ScheduleTimings> {
    let mut timings = ScheduleTimings::default();
    if let Some(seconds) = test_seconds("OBSERVER_TEST_MEMORY_SETTLED")? {
        warn!(
            seconds,
            "a run past its memory limit may restart after this many seconds up, not an hour"
        );
        timings.memory_settled = Duration::from_secs(seconds);
    }
    if let Some(seconds) = test_seconds("OBSERVER_TEST_MEMORY_LEAD")? {
        warn!(
            seconds,
            "the restart the memory limit plans comes this many seconds ahead, not ten minutes"
        );
        timings.memory_lead = Duration::from_secs(seconds);
    }
    Ok(timings)
}

/// The seconds the environment variable `name` holds, when it is set.
#[cfg(feature = "test-catalog")]
fn test_seconds(name: &str) -> anyhow::Result<Option<u64>> {
    let Some(seconds) = std::env::var_os(name) else {
        return Ok(None);
    };
    let parsed = seconds
        .to_str()
        .and_then(|seconds| seconds.parse().ok())
        .with_context(|| format!("{name} is not a number of seconds: {}", seconds.display()))?;
    Ok(Some(parsed))
}

/// Where builds are listed and downloaded from: Cfx.re, or, in a build with the `test-catalog`
/// feature, the test catalog when `OBSERVER_TEST_CATALOG` names its port.
fn sources() -> anyhow::Result<(Catalog, Http)> {
    #[cfg(feature = "test-catalog")]
    if let Some(port) = std::env::var_os("OBSERVER_TEST_CATALOG") {
        return test_catalog(&port);
    }
    Ok((Catalog::new(Http::new()?), Http::new()?))
}

/// The browser tests' catalog: build 99001 alone, recommended and supported, whose archive the
/// fake FXServer serves on 127.0.0.1:`port`. Nothing else is listed, and Cfx.re is never reached.
#[cfg(feature = "test-catalog")]
fn test_catalog(port: &std::ffi::OsStr) -> anyhow::Result<(Catalog, Http)> {
    use observer_artifacts::catalog::{Availability, CatalogBuild, Listing, PolicyDate};
    use observer_artifacts::{Branch, Platform};
    use observer_domain::edition::ServerProgram;

    const BUILD: u32 = 99001;
    const COMMIT: &str = "0cfcdb5ead57a4a26fcb6ebad98adbcd0273e607";

    let port: u16 = port
        .to_str()
        .and_then(|port| port.parse().ok())
        .with_context(|| format!("OBSERVER_TEST_CATALOG is not a port: {}", port.display()))?;
    let kind = Platform::host().archive();
    let url = format!("http://127.0.0.1:{port}/{BUILD}-{COMMIT}/{}", kind.file_name()).parse()?;
    let build = CatalogBuild {
        build: BUILD,
        commit: Some(COMMIT.parse().map_err(anyhow::Error::msg)?),
        branch: Some(Branch::master()),
        recommended: true,
        latest: false,
        availability: Availability::Downloadable {
            url,
            kind,
            size: None,
            sha256: None,
        },
        published_at: None,
        end_of_support: Some(PolicyDate::Never),
        end_of_life: Some(PolicyDate::Never),
        predates_policy: false,
        listed: true,
    };
    let listing = Listing {
        program: ServerProgram::FxServer,
        platform: Platform::host(),
        builds: vec![build],
        warnings: Vec::new(),
        answered: Vec::new(),
    };
    warn!(port, "builds come from the test catalog, not Cfx.re");
    Ok((Catalog::fixed(Ok(listing)), Http::local(port)))
}

/// The browser tests' Discord when `OBSERVER_TEST_DISCORD` is set: the fake one, on a port of this
/// host, whose server holds the roles Staff and Moderator, and whose consent page lets its member
/// `e2e-mod`, a Moderator, in at once. Discord itself is never reached.
#[cfg(feature = "test-catalog")]
async fn test_discord() -> Option<observer_app::discord::fake::FakeDiscord> {
    use observer_app::discord::fake::{FakeDiscord, FakeUser};

    const STAFF: &str = "1400000000000000004";
    const MODERATOR: &str = "1400000000000000005";

    std::env::var_os("OBSERVER_TEST_DISCORD")?;
    let fake = FakeDiscord::start().await;
    fake.set_roles(&[(STAFF, "Staff"), (MODERATOR, "Moderator")]);
    let member = FakeUser::new("1300000000000000003", "e2e-mod");
    fake.set_member(&member, Some(&[MODERATOR]));
    fake.consent_as(&member);
    warn!(
        port = fake.port,
        "Discord is a fake one on this host, not discord.com"
    );
    Some(fake)
}

/// Says which optional features this Observer starts without.
fn announce_features(features: &Features) {
    let off: Vec<&str> = Feature::ALL
        .into_iter()
        .filter(|&feature| !features.runs(feature))
        .map(Feature::as_str)
        .collect();
    if !off.is_empty() {
        info!(features = %off.join(", "), "optional features off");
    }
}

/// Waits for the tasks the stop token ends: the HTTP server, then the periodic ones.
async fn join(server: JoinHandle<io::Result<()>>, periodic: [JoinHandle<()>; 4]) -> anyhow::Result<()> {
    if let Err(error) = server.await.context("the HTTP server task failed")? {
        error!(%error, "the HTTP server stopped with an error");
    }
    for (task, name) in periodic
        .into_iter()
        .zip(["backup", "upkeep", "audit feed", "Discord roles"])
    {
        task.await.with_context(|| format!("the {name} task failed"))?;
    }
    Ok(())
}

async fn serve(listener: TcpListener, app: Router, stop: CancellationToken) -> io::Result<()> {
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(stop.cancelled_owned())
        .await
}

fn announce(http: &HttpConfig) {
    let listen = http.listen;
    if listen.ip().is_unspecified() {
        info!(
            "panel listening on port {} of every interface (http://localhost:{})",
            listen.port(),
            listen.port()
        );
    } else {
        info!("panel listening on http://{listen}");
    }
    if http.exposed_over_plain_http() {
        warn!(
            "the panel is served over plain HTTP on {listen}; put it behind an HTTPS proxy or reach it over a VPN"
        );
    }
}

/// Keeps one daily backup no older than a day. Checking every hour rather than sleeping a full day
/// means a host that was off at the usual time still gets its backup soon after it starts.
async fn daily_backups(db: Database, stop: CancellationToken) {
    loop {
        let due = match db.newest_backup(BackupKind::Daily).await {
            Ok(newest) => {
                newest.is_none_or(|at| SystemTime::now().duration_since(at).unwrap_or_default() >= DAILY)
            }
            Err(error) => {
                warn!(%error, "cannot list the database backups");
                false
            }
        };
        if due {
            match db.backup(BackupKind::Daily).await {
                Ok(path) => info!(backup = %path.display(), "database backed up"),
                Err(error) => error!(%error, "the daily database backup failed"),
            }
        }

        tokio::select! {
            () = stop.cancelled() => return,
            () = tokio::time::sleep(BACKUP_CHECK_INTERVAL) => {}
        }
    }
}

/// Every minute, the accounts' upkeep: failed logins reach the audit log, expired sessions go.
/// SFTP's failed logins too, whether or not SFTP still runs. At start and then daily, the audit
/// entries past their retention go too.
async fn upkeep(accounts: Accounts, audit: AuditLog, files: observer_app::Files, stop: CancellationToken) {
    let mut purged_at: Option<Instant> = None;
    loop {
        if let Err(error) = accounts.sweep().await {
            warn!(%error, "the account upkeep failed");
        }
        if let Err(error) = files.sweep().await {
            warn!(%error, "the SFTP login upkeep failed");
        }
        if purged_at.is_none_or(|at| at.elapsed() >= DAILY) {
            match audit.purge().await {
                Ok(0) => {}
                Ok(purged) => info!(purged, "expired audit entries deleted"),
                Err(error) => error!(%error, "the audit retention could not be applied"),
            }
            purged_at = Some(Instant::now());
        }

        tokio::select! {
            () = stop.cancelled() => return,
            () = tokio::time::sleep(UPKEEP_INTERVAL) => {}
        }
    }
}

/// Every second, the audit entries written since the last pass go to the panels that show them
/// live. Reading the log rather than its writers also catches what the command line writes.
async fn publish_audit(audit: AuditLog, stop: CancellationToken) {
    loop {
        if let Err(error) = audit.publish_new().await {
            warn!(%error, "new audit entries could not be read");
        }
        tokio::select! {
            () = stop.cancelled() => return,
            () = tokio::time::sleep(AUDIT_FOLLOW_INTERVAL) => {}
        }
    }
}
