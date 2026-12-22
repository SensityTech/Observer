//! One server's services: started in the order the first start of its FXServer needs, and stopped
//! in the order its stop does. `run.rs` keeps one per server Observer runs.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context;
use jiff::tz::TimeZone;
use observer_app::livekit::LiveKit;
use observer_app::{
    Accounts, Admission, AdmissionSetup, AdmissionTask, ArtifactsTask, AuditLog, Backups, BackupsHook,
    BackupsSetup, BackupsTask, Bans, BansSetup, BansTask, BeforeSpawn, BuildArchive, BuildCatalog, Changes,
    ChangesSetup, Clock, Clothing, ClothingHook, ClothingSetup, ContractSetup, ContractTask, DatabaseFiles,
    DebugCounts, DebugSetup, DebugTask, Diagnostics, DiagnosticsSetup, Drops, DropsSetup, Entities,
    EntitiesSetup, Features, Files, LiveMap, Logs, LogsSetup, MapSetup, Metrics, MetricsSetup, Moderation,
    ModerationSetup, OtherServers, OwnPaths, PRE_LAUNCH_LIMIT, Players, PlayersSetup, Recordings,
    RecordingsSetup, ReplacedRestart, Running, Schedule, ScheduleSetup, ScheduleTask, ScheduleTimings,
    ServerPlace, Servers, Setup, Sources, Statistics, Supervision, Switched, Tools, ToolsHook, ToolsSetup,
    Views, ViewsSetup, feed_bridge, updates,
};
use observer_domain::features::Feature;
use observer_domain::server::ServerStatus;
use observer_domain::servers::ServerEntry;
use observer_fxserver::bridge::Bridges;
use observer_fxserver::console::{ConsoleLog, LogLimits};
use observer_fxserver::supervisor::Switch;
use observer_store::{ChangesDatabase, Database, LogsDatabase};
use observer_web::{AppState, ServerServices};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tracing::{error, info, warn};

use crate::config::DataPaths;
use crate::shutdown::{Signals, StopRequest};
use crate::update::RanBefore;

/// What the services of every server share.
pub struct Shared {
    pub db: Database,
    pub clock: Clock,
    pub features: Features,
    pub accounts: Accounts,
    pub audit: AuditLog,
    pub servers: Servers,
    pub files: Files,
    pub own_paths: OwnPaths,
    pub paths: DataPaths,
    /// Where builds are listed from and downloaded from, for every server and the archive.
    pub catalog: BuildCatalog,
    pub http: observer_artifacts::Http,
    pub archive: BuildArchive,
    pub panel: SocketAddr,
    /// The bridge each server drew: servers on the same build leave each other's in place.
    pub bridges: Bridges,
    /// The account FXServer runs as, apart from Observer's, when the Windows service or
    /// `--fxserver-account` says so.
    #[cfg(any(windows, target_os = "linux"))]
    pub run_as: Option<Arc<observer_platform::RunAs>>,
    /// Observer's own, but in the browser tests.
    pub schedule: ScheduleTimings,
    /// The owner's LiveKit server, which every server's player views go through.
    pub livekit: LiveKit,
}

/// One server's services and the tasks they run, until its stop.
pub struct ServerRun {
    pub id: String,
    pub supervision: Supervision,
    pub schedule: Schedule,
    pub tools: Tools,
    backups: Backups,
    views: Views,
    recordings: Recordings,
    metrics: Option<Metrics>,
    metrics_file: PathBuf,
    supervised: Running,
    building: Option<ArtifactsTask>,
    scheduling: Option<ScheduleTask>,
    backing_up: BackupsTask,
    debugging: DebugTask,
    banning: BansTask,
    admitting: AdmissionTask,
    feeding: ContractTask,
    diagnosing: Option<Switched>,
    following: Option<Switched>,
    playing: Option<Switched>,
    mapping: Option<Switched>,
    listing: Option<Switched>,
    logging: Option<Switched>,
    dropping: Option<Switched>,
    dressing: Option<Switched>,
    sampling: Option<Switched>,
    changes_db: Option<ChangesDatabase>,
    logs_db: Option<LogsDatabase>,
    console_log: ConsoleLog,
    /// Until the panel serves them.
    services: Option<ServerServices>,
    dir: PathBuf,
}

impl ServerRun {
    /// Starts the services of server `id`, FXServer left stopped: [`ServerRun::boot`] starts it
    /// once the panel serves them.
    #[expect(
        clippy::too_many_lines,
        reason = "a server's start, each step in the order it must take"
    )]
    pub async fn start(shared: &Shared, id: &str) -> anyhow::Result<Self> {
        let Shared {
            db,
            clock,
            features,
            accounts,
            audit,
            servers,
            files,
            own_paths,
            paths,
            catalog,
            http,
            archive,
            panel,
            bridges,
            #[cfg(any(windows, target_os = "linux"))]
            run_as,
            schedule: timings,
            livekit,
        } = shared;
        let place = paths.server(id);
        let console_log = ConsoleLog::start(&place.console_logs, LogLimits::default(), TimeZone::system())
            .with_context(|| format!("cannot open the console log of server {id}"))?;
        // The server tools run before every spawn, and the backup a restart calls for beside them;
        // both need the supervision's status, so they are bound to their hooks once it exists, well
        // before FXServer first starts. The phase lasts as long as the longest wait for a backup.
        let tools_hook = ToolsHook::switched(features.clone());
        let clothing_hook = ClothingHook::switched(features.clone());
        let backups_hook = BackupsHook::default();
        let diagnosing_at_start = features.runs(Feature::Diagnostics);
        tokio::fs::create_dir_all(&place.dir)
            .await
            .with_context(|| format!("cannot create {}", place.dir.display()))?;
        let (supervision, supervised) = Supervision::start_in(
            ServerPlace::new(id, &place.dir),
            Setup {
                db: db.clone(),
                clock: clock.clone(),
                accounts: accounts.clone(),
                servers: servers.clone(),
                data_dir: paths.root.clone(),
                panel: *panel,
                artifacts: paths.artifacts.clone(),
                console_logs: place.console_logs.clone(),
                log: Some(&console_log),
            },
            |settings| {
                settings.pre_launch = Some(Arc::new(BeforeSpawn {
                    clothing: clothing_hook.clone(),
                    tools: tools_hook.clone(),
                    backups: backups_hook.clone(),
                }));
                settings.pre_launch_limit = PRE_LAUNCH_LIMIT;
                #[cfg(any(windows, target_os = "linux"))]
                {
                    settings.run_as.clone_from(run_as);
                }
                let switches = features.clone();
                settings.counting = Some(Switch::new(move || switches.runs(Feature::Debug)));
                let switches = features.clone();
                settings.views = Some(Switch::new(move || switches.runs(Feature::Views)));
                settings.bridges = bridges.clone();
                let switches = features.clone();
                settings.neighbours = Some(Arc::new(OtherServers::new(servers.clone(), id, move || {
                    switches.runs(Feature::Servers)
                })));
                // A hung server's snapshot is the diagnostics' to read.
                if !diagnosing_at_start {
                    settings.hang_snapshot = None;
                }
            },
        )
        .await?;
        // Before FXServer boots, so that the first run's tree is seen.
        let (diagnostics, diagnosing) = if features.runs(Feature::Diagnostics) {
            let (diagnostics, task) = Diagnostics::start(DiagnosticsSetup {
                db: db.clone(),
                clock: clock.clone(),
                supervision: supervision.clone(),
                data_dir: place.dir.clone(),
            })
            .await?;
            let supervision = supervision.clone();
            let switched = features.switched(Feature::Diagnostics, move || async move {
                supervision.skip_hang_snapshots().await;
                task.close().await;
            });
            (Some(diagnostics), Some(switched))
        } else {
            (None, None)
        };
        // Before FXServer boots, so that its first start gets a snapshot.
        let (changes, changes_db, following) = if features.runs(Feature::Changes) {
            let changes_db = ChangesDatabase::open(&place.changes)
                .await
                .with_context(|| format!("cannot open {}", place.changes.display()))?;
            let (changes, task) = Changes::start(ChangesSetup {
                db: db.clone(),
                store: changes_db.clone(),
                clock: clock.clone(),
                supervision: supervision.clone(),
                data_dir: paths.root.clone(),
                artifacts: paths.artifacts.clone(),
            })
            .await?;
            let switched = features.switched(Feature::Changes, move || task.close());
            (Some(changes), Some(changes_db), Some(switched))
        } else {
            (None, None, None)
        };
        // The statistics' database also holds the players' sessions, which the drops are drawn from.
        let metrics = if [Feature::Metrics, Feature::Players, Feature::Drops]
            .into_iter()
            .any(|feature| features.runs(feature))
        {
            let metrics = Metrics::open(MetricsSetup {
                path: place.metrics.clone(),
                clock: Clock::system(),
            })
            .await
            .with_context(|| format!("cannot open {}", place.metrics.display()))?;
            Some(metrics)
        } else {
            None
        };
        // Before FXServer boots, so that Observer's own start counts as one for the schedule.
        let (schedule, scheduling) = Schedule::start(
            ScheduleSetup {
                db: db.clone(),
                clock: clock.clone(),
                accounts: accounts.clone(),
                supervision: supervision.clone(),
                samples: metrics
                    .as_ref()
                    .filter(|_| features.runs(Feature::Metrics))
                    .map(|metrics| metrics.live().1),
            },
            |tuned| *tuned = *timings,
        )
        .await?;
        // After the schedule, whose zone the backups' times are in.
        let (backups, backing_up) = Backups::start(
            BackupsSetup {
                db: db.clone(),
                clock: clock.clone(),
                server: id.to_owned(),
                data_dir: place.dir.clone(),
                schedule: Some(schedule.status()),
                status: Some(supervision.status()),
                features: Some(features.running()),
            },
            |_| {},
        )
        .await?;
        backups_hook.bind(backups.clone());
        let (artifacts, building) = crate::run::builds(crate::run::Builds {
            db,
            clock,
            accounts,
            servers,
            supervision: &supervision,
            schedule: &schedule,
            paths,
            catalog,
            http,
            archive,
        })
        .await?;
        // Before FXServer boots, so that the first run's players are followed from its start.
        let (players, playing) = match &metrics {
            Some(metrics) if features.runs(Feature::Players) => {
                let (players, task) = Players::start(PlayersSetup {
                    db: db.clone(),
                    metrics: metrics.clone(),
                    clock: clock.clone(),
                    supervision: supervision.clone(),
                    schedule: schedule.status(),
                    data_dir: paths.root.clone(),
                    server_dir: place.dir.clone(),
                })
                .await?;
                let switched = features.switched(Feature::Players, move || task.close());
                (Some(players), Some(switched))
            }
            _ => (None, None),
        };
        // With the players, whose sessions it places.
        let (map, mapping) = match &players {
            Some(players) => {
                let (map, task) = LiveMap::start(MapSetup {
                    db: db.clone(),
                    clock: clock.clone(),
                    supervision: supervision.clone(),
                    players: players.clone(),
                    data_dir: place.dir.clone(),
                });
                let switched = features.switched(Feature::Players, move || task.close());
                (Some(map), Some(switched))
            }
            None => (None, None),
        };
        // Nothing of it runs before a panel looks: the bridge lists the entities only then.
        let (entities, listing) = if features.runs(Feature::Entities) {
            let (entities, task) = Entities::start(EntitiesSetup {
                db: db.clone(),
                clock: clock.clone(),
                supervision: supervision.clone(),
                players: players.clone(),
            });
            let switched = features.switched(Feature::Entities, move || task.close());
            (Some(entities), Some(switched))
        } else {
            (None, None)
        };
        // Before FXServer boots, so that its first start and its players are in the channels.
        let (logs, logs_db, logging) = if features.runs(Feature::Logs) {
            let logs_db = LogsDatabase::open(&place.log_lines)
                .await
                .with_context(|| format!("cannot open {}", place.log_lines.display()))?;
            let (logs, task) = Logs::start(LogsSetup {
                db: db.clone(),
                logs: logs_db.clone(),
                clock: clock.clone(),
                supervision: supervision.clone(),
                audit: audit.clone(),
                features: features.clone(),
                sessions: accounts.session_changes(),
            })
            .await?;
            let switched = features.switched(Feature::Logs, move || task.close());
            (Some(logs), Some(logs_db), Some(switched))
        } else {
            (None, None, None)
        };
        // After the players, whose start closes what an earlier Observer left open.
        let (drops, dropping) = match (&metrics, &players) {
            (Some(metrics), Some(players)) if features.runs(Feature::Drops) => {
                let (drops, task) = Drops::start(DropsSetup {
                    db: db.clone(),
                    metrics: metrics.clone(),
                    clock: clock.clone(),
                    schedule: schedule.status(),
                    players: players.clone(),
                });
                let switched = features.switched(Feature::Drops, move || task.close());
                (Some(drops), Some(switched))
            }
            _ => (None, None),
        };
        // Before FXServer boots, so that a start that counts is read from its first report.
        let (debug, debugging) = DebugCounts::start(DebugSetup {
            db: db.clone(),
            clock: clock.clone(),
            supervision: supervision.clone(),
            features: features.clone(),
        })
        .await?;
        // Before FXServer boots, so that no player gets past the bans.
        let (bans, banning) = Bans::start(BansSetup {
            db: db.clone(),
            clock: clock.clone(),
            supervision: supervision.clone(),
            schedule: schedule.status(),
        });
        let recordings = Recordings::new(RecordingsSetup {
            db: db.clone(),
            clock: clock.clone(),
            server: id.into(),
            data_dir: place.dir.clone(),
            features: features.clone(),
        })
        .await?;
        // Nothing of it runs before a member of the staff watches a player, or a marked player
        // connects while the recordings run.
        let views = Views::new(ViewsSetup {
            db: db.clone(),
            clock: clock.clone(),
            supervision: supervision.clone(),
            bans: bans.clone(),
            features: features.clone(),
            recordings: recordings.clone(),
            livekit: livekit.clone(),
        });
        views.follow_marks();
        // Before FXServer boots too: it answers every connecting player, the bans' verdict included.
        let (admission, admitting) = Admission::start(AdmissionSetup {
            db: db.clone(),
            clock: clock.clone(),
            supervision: supervision.clone(),
            bans: bans.clone(),
            schedule: schedule.status(),
        })
        .await?;
        // Before FXServer boots, so that its first start is told the state once it is online.
        let feeding = feed_bridge(ContractSetup {
            supervision: supervision.clone(),
            schedule: schedule.status(),
            admission: admission.status(),
            files: files.file_changes(),
        });
        let moderation = Moderation::new(ModerationSetup {
            db: db.clone(),
            clock: clock.clone(),
            supervision: supervision.clone(),
            bans: bans.clone(),
        });
        let tools = Tools::new(ToolsSetup {
            db: db.clone(),
            clock: clock.clone(),
            server: id.to_owned(),
            data_dir: place.dir.clone(),
            artifacts: paths.artifacts.clone(),
            status: Some(supervision.status()),
            gate: files.commit_gate(),
            own_paths: own_paths.clone(),
        });
        tools_hook.bind(tools.clone());
        // Clothing projects: built after every change, put in place before each spawn.
        let (clothing, dressing) = if features.runs(Feature::Clothing) {
            let clothing = Clothing::new(ClothingSetup {
                db: db.clone(),
                clock: clock.clone(),
                server: id.to_owned(),
                data_dir: place.dir.clone(),
                servers: servers.clone(),
                own_paths: own_paths.clone(),
            })?;
            clothing_hook.bind(clothing.clone());
            let builder = tokio::spawn({
                let clothing = clothing.clone();
                async move { clothing.run_builds().await }
            });
            let follower = tokio::spawn({
                let clothing = clothing.clone();
                let resources = supervision.resources();
                async move { clothing.follow_starts(resources).await }
            });
            let hitches = tokio::spawn({
                let clothing = clothing.clone();
                let supervision = supervision.clone();
                async move { clothing.follow_hitches(supervision).await }
            });
            let stopping = clothing.clone();
            let switched = features.switched(Feature::Clothing, move || async move {
                stopping.stop();
                follower.abort();
                hitches.abort();
                let _ = builder.await;
            });
            (Some(clothing), Some(switched))
        } else {
            (None, None)
        };
        let statistics = Statistics::new(
            features.clone(),
            metrics.clone(),
            drops.clone(),
            changes.clone(),
            clock.clone(),
        );
        let services = ServerServices {
            supervision: supervision.clone(),
            schedule: schedule.clone(),
            artifacts,
            tools: tools.clone(),
            statistics,
            debug,
            views: views.clone(),
            recordings: recordings.clone(),
            backups: backups.clone(),
            bans,
            moderation,
            admission,
            diagnostics,
            metrics: metrics.clone(),
            players,
            map,
            entities,
            logs,
            drops,
            changes,
            clothing,
        };
        info!(server = id, "server services started");
        Ok(Self {
            id: id.to_owned(),
            supervision,
            schedule,
            tools,
            backups,
            views,
            recordings,
            metrics,
            metrics_file: place.metrics,
            supervised,
            building: Some(building),
            scheduling: Some(scheduling),
            backing_up,
            debugging,
            banning,
            admitting,
            feeding,
            diagnosing,
            following,
            playing,
            mapping,
            listing,
            logging,
            dropping,
            dressing,
            sampling: None,
            changes_db,
            logs_db,
            console_log,
            services: Some(services),
            dir: place.dir,
        })
    }
}

impl ServerRun {
    /// Has the panel serve the server's routes, and samples its statistics from now on: before
    /// FXServer starts, so that the first samples show its start.
    pub fn serve(&mut self, shared: &Shared, state: &AppState) {
        if let Some(services) = self.services.take() {
            state.add_server(&self.id, services);
        }
        self.sample(shared, state.live.sockets());
    }

    fn sample(&mut self, shared: &Shared, sockets: watch::Receiver<usize>) {
        let Some(metrics) = self
            .metrics
            .as_ref()
            .filter(|_| shared.features.runs(Feature::Metrics))
        else {
            return;
        };
        let sampling = metrics.start(Sources {
            supervision: self.supervision.clone(),
            sockets,
            data_dir: shared.paths.root.clone(),
            databases: DatabaseFiles {
                state: shared.paths.database.clone(),
                metrics: self.metrics_file.clone(),
            },
        });
        self.sampling = Some(
            shared
                .features
                .switched(Feature::Metrics, move || sampling.close()),
        );
    }

    /// Settles the tools' writes an earlier Observer cut short. Before the uploads' sweep, which
    /// would remove a tool's temporary file all the same: the journal then tells from the file
    /// itself whether the write landed.
    pub async fn recover(&self, observer_started: jiff::Timestamp) {
        if let Err(error) = self.tools.recover(observer_started).await {
            warn!(server = %self.id, %error, "the server tools' interrupted writes could not be settled");
        }
    }

    /// Starts FXServer if its settings ask for it, or after an update if it ran before.
    pub async fn boot(&self, after_update: bool) {
        let booted = if after_update {
            self.supervision.boot_after_update().await
        } else {
            self.supervision.boot().await
        };
        if let Err(error) = booted {
            error!(server = %self.id, %error, "cannot start FXServer with Observer");
        }
    }

    /// What goes before FXServer's stop: the clothing builds end, and a start queued behind a fix
    /// or an undo from the panel waits for it, so the run ends between two files rather than at
    /// its last.
    pub async fn stopping(&mut self) {
        close(self.dressing.take()).await;
        self.tools.stopping();
        // Likewise: a start waits for a restore under way, so the restore is cancelled first.
        self.backups.stopping();
    }

    /// Stops FXServer for good, shortened while `shortened` holds true, in the place of the
    /// restart `scheduled` if any. The panel keeps serving meanwhile, so that it shows the stop as it
    /// happens.
    pub async fn stop_fxserver(
        &mut self,
        scheduled: Option<ReplacedRestart>,
        mut shortened: watch::Receiver<bool>,
    ) {
        // A running job is cancelled first, then the schedule: it must not restart a server
        // Observer is stopping.
        if let Some(building) = self.building.take() {
            building.close().await;
        }
        if let Some(scheduling) = self.scheduling.take() {
            scheduling.close().await;
        }
        let mut short = *shortened.borrow();
        if let Some(restart) = &scheduled {
            self.supervision.shutdown_scheduled(restart).await;
        } else {
            self.supervision.shutdown(short).await;
        }
        loop {
            tokio::select! {
                () = self.supervised.stopped() => return,
                // A console closed during a graceful stop leaves Windows' few seconds only.
                changed = shortened.changed(), if !short => {
                    if changed.is_err() || *shortened.borrow() {
                        short = true;
                        self.supervision.shutdown(true).await;
                    }
                }
            }
        }
    }

    /// Closes what is left once FXServer is down, in the order its stop needs: the statistics
    /// last, so that the stop is in them.
    pub async fn close(mut self) -> Closed {
        // Once FXServer is down: waits for a fix or an undo from the panel to end between two files.
        self.tools.close().await;
        // Once FXServer is down, so that no restart waits on it: a backup under way is cancelled.
        self.backing_up.close().await;
        self.supervised.close().await;
        close(self.diagnosing.take()).await;
        // After the supervision, so that FXServer's stop closes the sessions.
        close(self.mapping.take()).await;
        close(self.listing.take()).await;
        // After the supervision: who still watched a player is audited as FXServer stopped.
        self.views.close().await;
        // After the views, whose relay hands it what came: what came is written.
        self.recordings.close().await;
        close(self.playing.take()).await;
        close(self.dropping.take()).await;
        // After the supervision: the bridge answers no one once FXServer is down.
        self.admitting.close().await;
        self.feeding.close().await;
        self.banning.close().await;
        self.debugging.close().await;
        // After the supervision: a stop of FXServer ends a snapshot's job, which this joins.
        close(self.following.take()).await;
        // After the supervision, so that FXServer's stop is in the statistics.
        close(self.sampling.take()).await;
        Closed {
            logging: self.logging,
            console_log: self.console_log,
            metrics: self.metrics,
            logs_db: self.logs_db,
            changes_db: self.changes_db,
        }
    }

    /// Stops a server removed while Observer runs, then sets its folder aside: what it kept stays
    /// on disk, out of the way of a server added later under the same id.
    pub async fn remove(mut self) -> anyhow::Result<()> {
        self.stopping().await;
        let (_never, shortened) = watch::channel(false);
        self.stop_fxserver(None, shortened).await;
        let dir = self.dir.clone();
        self.close().await.finish().await?;
        set_aside(&dir).await
    }
}

/// What of a server closes once the panel stopped serving.
pub struct Closed {
    logging: Option<Switched>,
    console_log: ConsoleLog,
    metrics: Option<Metrics>,
    logs_db: Option<LogsDatabase>,
    changes_db: Option<ChangesDatabase>,
}

impl Closed {
    /// The log channels, after the audit's last entries, then the console log and the databases.
    pub async fn finish(self) -> anyhow::Result<()> {
        close(self.logging).await;
        self.console_log.close().await;
        if let Some(metrics) = self.metrics {
            metrics
                .close()
                .await
                .context("cannot close the metrics database")?;
        }
        if let Some(logs_db) = self.logs_db {
            logs_db
                .close()
                .await
                .context("cannot close the log channels' database")?;
        }
        if let Some(changes_db) = self.changes_db {
            changes_db
                .close()
                .await
                .context("cannot close the changes database")?;
        }
        Ok(())
    }
}

/// Moves a removed server's folder under `servers/.removed/`, named after the moment.
async fn set_aside(dir: &Path) -> anyhow::Result<()> {
    let Some(name) = dir.file_name().and_then(|name| name.to_str()) else {
        return Ok(());
    };
    let Some(servers) = dir.parent() else {
        return Ok(());
    };
    let removed = servers.join(".removed");
    tokio::fs::create_dir_all(&removed).await?;
    let stamp = jiff::Timestamp::now().strftime("%Y%m%dT%H%M%SZ");
    let target = removed.join(format!("{name}-{stamp}"));
    tokio::fs::rename(dir, &target)
        .await
        .with_context(|| format!("cannot set {} aside", dir.display()))?;
    info!(folder = %target.display(), "the removed server's folder is set aside");
    Ok(())
}

/// Closes a feature's tasks, when it started with the server and still runs.
pub async fn close(switched: Option<Switched>) {
    if let Some(switched) = switched {
        switched.close().await;
    }
}

/// A server that runs, as the status window and systemd show it.
#[derive(Clone)]
pub struct ServerLine {
    pub id: String,
    pub name: String,
    pub status: watch::Receiver<ServerStatus>,
}

impl ServerLine {
    /// The servers that run as `lines` holds them now. The list is let go before any server's
    /// status is read: a second read asked while a first is held waits for good once a sender
    /// waits between them.
    pub fn now(lines: &watch::Receiver<Vec<Self>>) -> Vec<Self> {
        lines.borrow().clone()
    }
}

/// The servers Observer runs, the default one first, each with its services.
#[derive(Default)]
pub struct Runs {
    servers: Vec<ServerRun>,
    closed: Vec<Closed>,
    /// The servers that run, in the panel's order, with their names.
    lines: watch::Sender<Vec<ServerLine>>,
}

impl Runs {
    /// Starts server `id`'s services. Only the default server's failure stops Observer: another
    /// one's is logged, and it stays down until Observer starts again.
    pub async fn start(&mut self, shared: &Shared, id: &str) -> anyhow::Result<()> {
        match ServerRun::start(shared, id).await {
            Ok(run) => {
                self.servers.push(run);
                Ok(())
            }
            Err(error) if id != Servers::DEFAULT => {
                error!(server = id, "the server's services did not start: {error:#}");
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    /// The default server's, whose controls the window has, and which the updates follow.
    pub fn first(&self) -> &ServerRun {
        &self.servers[0]
    }

    /// The servers that run, as they change.
    pub fn lines(&self) -> watch::Receiver<Vec<ServerLine>> {
        self.lines.subscribe()
    }

    /// Names the servers that run as `rows`, the registry's, name them, in their order.
    pub fn publish(&self, rows: &[ServerEntry]) {
        let lines = rows
            .iter()
            .filter_map(|row| {
                let run = self.servers.iter().find(|run| run.id == row.id)?;
                Some(ServerLine {
                    id: row.id.clone(),
                    name: row.name.clone(),
                    status: run.supervision.status(),
                })
            })
            .collect();
        self.lines.send_replace(lines);
    }
}

impl Runs {
    /// Settles each server's tools' writes an earlier Observer cut short.
    pub async fn recover(&self, observer_started: jiff::Timestamp) {
        for run in &self.servers {
            run.recover(observer_started).await;
        }
    }

    /// Serves each server's routes, and samples its statistics from now on.
    pub fn serve(&mut self, shared: &Shared, state: &AppState) {
        for run in &mut self.servers {
            run.serve(shared, state);
        }
    }

    /// Starts each FXServer its settings start with Observer, or that ran before an update.
    pub async fn boot(&self, ran_before: &RanBefore) {
        for run in &self.servers {
            run.boot(ran_before.ran(&run.id)).await;
        }
    }

    /// The servers besides the first whose FXServer runs now.
    pub fn others_running(&self) -> Vec<String> {
        self.servers
            .iter()
            .filter(|run| {
                run.id != Servers::DEFAULT && updates::runs(run.supervision.status().borrow().state)
            })
            .map(|run| run.id.clone())
            .collect()
    }

    /// Starts the servers the registry gained and stops those it lost, while Observer runs.
    pub async fn follow(&mut self, shared: &Shared, state: &AppState) {
        let wanted = match shared.servers.list(shared.features.runs(Feature::Servers)).await {
            Ok(list) => list.servers,
            Err(error) => {
                warn!(%error, "cannot read which servers there are");
                return;
            }
        };
        let (kept, gone): (Vec<ServerRun>, Vec<ServerRun>) = std::mem::take(&mut self.servers)
            .into_iter()
            .partition(|run| wanted.iter().any(|row| row.id == run.id));
        self.servers = kept;
        for run in gone {
            state.remove_server(&run.id);
            shared.bridges.release(&run.dir);
            let id = run.id.clone();
            if let Err(error) = run.remove().await {
                error!(server = %id, "the removed server did not stop cleanly: {error:#}");
            }
        }
        for row in &wanted {
            if self.servers.iter().any(|run| run.id == row.id) {
                continue;
            }
            if let Err(error) = self.start(shared, &row.id).await {
                error!(server = %row.id, "the new server's services did not start: {error:#}");
                continue;
            }
            if let Some(run) = self.servers.last_mut().filter(|run| run.id == row.id) {
                run.recover(shared.clock.now()).await;
                run.serve(shared, state);
                run.boot(false).await;
            }
        }
        // After a rename too, which changes the registry and nothing else.
        self.publish(&wanted);
    }

    pub async fn stopping(&mut self) {
        for run in &mut self.servers {
            run.stopping().await;
        }
    }

    /// Stops every FXServer at once, as `first` asked; a second request that shortens the stop
    /// shortens each.
    pub async fn stop_fxservers(
        &mut self,
        signals: &mut Signals,
        first: StopRequest,
        scheduled: Option<ReplacedRestart>,
    ) {
        let (shorten, shortened) = watch::channel(first.shortened);
        let stops: Vec<JoinHandle<ServerRun>> = std::mem::take(&mut self.servers)
            .into_iter()
            .map(|mut run| {
                let shortened = shortened.clone();
                // An update waits for the default server's planned restart; the others stop then.
                let scheduled = scheduled.clone().filter(|_| run.id == Servers::DEFAULT);
                tokio::spawn(async move {
                    run.stop_fxserver(scheduled, shortened).await;
                    run
                })
            })
            .collect();
        let mut stops = std::pin::pin!(join_runs(stops));
        let mut short = first.shortened;
        self.servers = loop {
            tokio::select! {
                runs = &mut stops => break runs,
                // A console closed during a graceful stop leaves Windows' few seconds only.
                request = signals.next(), if !short => {
                    if request.shortened {
                        short = true;
                        info!("the console is closing; shortening the stop");
                        shorten.send_replace(true);
                    }
                }
            }
        };
    }

    /// Closes each server's services once every FXServer is down.
    pub async fn close(&mut self) {
        for run in std::mem::take(&mut self.servers) {
            self.closed.push(run.close().await);
        }
    }

    /// What closes once the panel has stopped serving: the log channels, the console logs and
    /// the databases of each server.
    pub async fn finish(self) -> anyhow::Result<()> {
        for closed in self.closed {
            closed.finish().await?;
        }
        Ok(())
    }
}

async fn join_runs(stops: Vec<JoinHandle<ServerRun>>) -> Vec<ServerRun> {
    let mut runs = Vec::with_capacity(stops.len());
    for stop in stops {
        match stop.await {
            Ok(run) => runs.push(run),
            Err(error) => error!(%error, "a server's stop failed"),
        }
    }
    runs
}
