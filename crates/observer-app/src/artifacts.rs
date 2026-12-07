//! FXServer's builds: the catalog of those Cfx.re publishes, the install and import jobs, which
//! build runs and which runs next, the probation of a new build and the return to the last healthy
//! one, and the cleanup of old builds. One task owns all of it, so that a selection and a deletion
//! never race; the handle asks it, and the `server.artifacts` topic follows its status.

mod catalog;
mod follow;
mod probation;
mod retention;
mod selection;
mod view;

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use jiff::Timestamp;
use observer_artifacts::catalog::{Availability as Offered, Support};
use observer_artifacts::{
    Broken, Error as InstallError, Health, Http, InstallRequest, Installed, Installer, Origin, Platform,
    Progress, Scanned,
};
use observer_domain::artifacts::{
    ApplyMode, ArtifactNotice, ArtifactSettings, ArtifactSettingsChange, ArtifactSettingsField,
    ArtifactSettingsIssue, ArtifactSettingsProblem, ArtifactsStatus, BuildPlatform, CatalogView,
    CleanupBuild, CleanupPreview, CleanupResult, DiskSpace, DownloadProgress, EntryProgress, HealthyBuild,
    Job, JobKind, JobState, JobStep, JobWarning, KeptBuild, MAX_BRANCHES, MAX_KEEP_BUILDS, NoticeKind,
    NoticeReason, PendingBuild, Protection, SelectBuild, SkipReason, SkippedBuild, builds_of,
};
use observer_domain::audit::{ActorKind, AuditAction, Outcome};
use observer_domain::edition::ServerProgram;
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::launch::{LaunchProblem, Platform as PathRules, StoredLaunch, folder_problem};
use observer_domain::permissions::Permissions;
use observer_domain::schedule::ScheduleStatus;
use observer_domain::server::ServerState;
use observer_fxserver::health::Problem;
use observer_fxserver::supervisor::{Cause, Event, EventKind, State};
use observer_store::artifacts::{self as stored, ArtifactState};
use observer_store::launch;
use observer_store::{Database, Transaction};
use serde_json::{Map, Value, json};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

pub use self::catalog::BuildCatalog;
use self::probation::{End, Input, Probation, Verdict};
use self::retention::Candidate;
use self::selection::{Change, Context, Server};
pub(crate) use self::view::failure as failure_of;
use crate::audit::Record;
use crate::build_archive::KeptCopy;
use crate::{Accounts, BuildArchive, Caller, Clock, Error, Servers, Supervision};

const COMMANDS: usize = 16;
/// What the download rate is measured over.
const RATE_WINDOW: Duration = Duration::from_secs(5);
/// The longest the task sleeps while a probation counts down, so that a clock that jumped is
/// caught up with soon.
const PROBATION_TICK: Duration = Duration::from_secs(1);

/// What [`Artifacts::start`] works with.
pub struct ArtifactsSetup {
    pub db: Database,
    pub clock: Clock,
    /// Where builds are installed, one folder per build number: FXServer's there, cfx-server's
    /// in [`builds_root`].
    pub root: PathBuf,
    pub accounts: Accounts,
    pub servers: Servers,
    pub supervision: Supervision,
    pub schedule: watch::Receiver<ScheduleStatus>,
    /// Where builds are listed from: Cfx.re, or a test's fixed catalog, shared by every server.
    pub catalog: BuildCatalog,
    /// Where builds are downloaded from: Cfx.re, or a test's local server.
    pub http: Http,
    /// Where a build Cfx.re no longer offers is installed from.
    pub archive: Option<BuildArchive>,
}

/// Where the builds of `program` live under the artifacts folder: FXServer's at its root, as they
/// always were, cfx-server's in a folder of their own, so that the two numberings never meet.
pub fn builds_root(artifacts: &Path, program: ServerProgram) -> PathBuf {
    match program {
        ServerProgram::FxServer => artifacts.to_path_buf(),
        ServerProgram::CfxServer => artifacts.join("cfx-server"),
    }
}

/// The program of the server's edition: FXServer until the launch settings are first saved.
pub(crate) fn program_of(stored: Option<&StoredLaunch>) -> ServerProgram {
    stored.map_or(ServerProgram::FxServer, |stored| {
        stored.settings.edition.program()
    })
}

#[derive(Debug, Clone, Copy)]
pub struct ArtifactTimings {
    /// How long a new build must stay up once ready to pass its probation.
    pub stable_for: Duration,
    /// How often a job's progress is published.
    pub progress_every: Duration,
    /// How often the latest build is looked for, when the owner follows it.
    pub follow_every: Duration,
}

impl Default for ArtifactTimings {
    fn default() -> Self {
        Self {
            stable_for: Duration::from_mins(10),
            progress_every: Duration::from_millis(250),
            follow_every: Duration::from_hours(1),
        }
    }
}

/// The builds of the default server. Clones talk to the same task.
#[derive(Clone)]
pub struct Artifacts {
    commands: mpsc::Sender<Command>,
    status: watch::Receiver<ArtifactsStatus>,
    catalog: BuildCatalog,
    archive: Option<BuildArchive>,
    accounts: Accounts,
    clock: Clock,
}

/// The artifacts task; [`ArtifactsTask::close`] cancels a running job, waits for it, then ends.
pub struct ArtifactsTask {
    task: JoinHandle<()>,
    stop: CancellationToken,
}

impl ArtifactsTask {
    pub async fn close(self) {
        self.stop.cancel();
        if let Err(error) = self.task.await {
            warn!(%error, "the artifacts task failed");
        }
    }
}

type Reply<T> = oneshot::Sender<Result<T, Error>>;

enum Command {
    Install {
        caller: Caller,
        request: Box<InstallRequest>,
        allow_end_of_life: bool,
        reply: Reply<ArtifactsStatus>,
    },
    Import {
        caller: Caller,
        folder: PathBuf,
        build: u32,
        reply: Reply<ArtifactsStatus>,
    },
    InstallKept {
        caller: Caller,
        copy: Box<KeptCopy>,
        allow_end_of_life: bool,
        reply: Reply<ArtifactsStatus>,
    },
    CancelJob {
        caller: Caller,
        reply: Reply<ArtifactsStatus>,
    },
    Select {
        caller: Caller,
        request: SelectBuild,
        reply: Reply<ArtifactsStatus>,
    },
    CancelPending {
        caller: Caller,
        reply: Reply<ArtifactsStatus>,
    },
    Delete {
        caller: Caller,
        build: u32,
        reply: Reply<ArtifactsStatus>,
    },
    Preview {
        reply: Reply<CleanupPreview>,
    },
    Cleanup {
        caller: Caller,
        builds: Vec<u32>,
        reply: Reply<CleanupResult>,
    },
    Settings {
        caller: Caller,
        change: ArtifactSettingsChange,
        reply: Reply<ArtifactsStatus>,
    },
    /// Looks at the folder again: a build the command line installed shows up.
    Rescan,
}

impl Artifacts {
    /// Reads the stored state, scans the artifacts folder, adopts the build folder of the launch
    /// settings when it already lies there, then follows FXServer. `tune` adjusts the timings,
    /// for tests. A data folder FXServer cannot take builds from is refused here.
    pub async fn start(
        setup: ArtifactsSetup,
        tune: impl FnOnce(&mut ArtifactTimings),
    ) -> Result<(Self, ArtifactsTask), Error> {
        let mut timings = ArtifactTimings::default();
        tune(&mut timings);
        let base = std::path::absolute(&setup.root)?;
        let server = setup.supervision.server_id();
        let program = program_of(setup.servers.launch_settings(&server).await?.as_ref());
        let root = builds_root(&base, program);
        let text = root.to_str().unwrap_or_default();
        if let Some(problem) = folder_problem(text, PathRules::host()) {
            let problem = serde_json::to_value(problem).unwrap_or_default();
            return Err(Error::Io(std::io::Error::other(format!(
                "FXServer cannot run builds from {}: {problem}; choose another data folder",
                root.display()
            ))));
        }
        // Made now, so that the space of its volume is known before the first install.
        tokio::fs::create_dir_all(&root).await?;
        let installer = Arc::new(Installer::new(setup.http.clone(), root.clone(), program));
        installer.sweep().await;
        let server = setup.supervision.server_id();
        let (state, settings) = setup
            .db
            .read(move |conn| {
                Ok::<_, Error>((
                    stored::state(conn, &server, program)?,
                    stored::settings(conn, &server)?,
                ))
            })
            .await?;
        let (settings, version) = match settings {
            Some((settings, version)) => (settings, Some(version)),
            None => (ArtifactSettings::default(), None),
        };
        let catalog = setup.catalog;
        let probation = Probation {
            open: state.probation,
            run: None,
            last_healthy: state.last_healthy.map(|healthy| healthy.build),
        };
        let mut driver = Driver {
            db: setup.db,
            clock: setup.clock.clone(),
            base,
            program,
            http: setup.http,
            root,
            installer,
            servers: setup.servers,
            supervision: setup.supervision,
            schedule: setup.schedule,
            timings,
            catalog: catalog.clone(),
            archive: setup.archive.clone(),
            state,
            settings,
            version,
            installed: Vec::new(),
            running: None,
            elsewhere: Vec::new(),
            probation,
            job: None,
            next_job: 1,
            rollback_after: None,
            disk: None,
            status: watch::channel(placeholder()).0,
            // A while after Observer starts, so that the first look does not slow its start.
            follow_at: Instant::now() + FOLLOW_FIRST.min(timings.follow_every),
            following: None,
        };
        driver.rescan().await;
        driver.adopt().await?;
        let (status_tx, status) = watch::channel(driver.status());
        driver.status = status_tx;

        let (commands, commands_rx) = mpsc::channel(COMMANDS);
        let stop = CancellationToken::new();
        let task = tokio::spawn(driver.run(commands_rx, stop.clone()));
        let artifacts = Self {
            commands,
            status,
            catalog,
            archive: setup.archive,
            accounts: setup.accounts,
            clock: setup.clock,
        };
        Ok((artifacts, ArtifactsTask { task, stop }))
    }

    /// The status as it changes.
    pub fn status(&self) -> watch::Receiver<ArtifactsStatus> {
        self.status.clone()
    }

    /// The catalog of the host's platform, with what is installed.
    pub async fn catalog(&self, refresh: bool) -> Result<CatalogView, Error> {
        let _ = self.commands.try_send(Command::Rescan);
        let (program, branches) = {
            let status = self.status.borrow();
            (status.program, status.settings.branches.clone())
        };
        let fetched = self.catalog.listing(program, &branches, refresh).await?;
        let installed: Vec<u32> = self
            .status
            .borrow()
            .installed
            .iter()
            .map(|build| build.build)
            .collect();
        Ok(view::catalog(
            &fetched.listing,
            fetched.taken_at,
            &installed,
            self.clock.now(),
        ))
    }

    /// Starts the download of a build the catalog lists. Everything that would refuse it is
    /// checked before the job starts.
    pub async fn install(
        &self,
        caller: &Caller,
        build: u32,
        allow_end_of_life: bool,
    ) -> Result<ArtifactsStatus, Error> {
        if job_running(&self.status.borrow()) {
            return Err(ErrorCode::JobRunning.into());
        }
        let (program, branches) = {
            let status = self.status.borrow();
            (status.program, status.settings.branches.clone())
        };
        let kept = self
            .archive
            .as_ref()
            .is_some_and(|archive| archive.kept(program).contains(&build));
        let mut fetched = match self.catalog.listing(program, &branches, false).await {
            Ok(fetched) => fetched,
            Err(_) if kept => {
                return self
                    .install_kept(caller, program, build, None, allow_end_of_life)
                    .await;
            }
            Err(error) => return Err(error),
        };
        if fetched.listing.find(build).is_none() && !kept {
            fetched = self.catalog.listing(program, &branches, true).await?;
        }
        let offered = fetched
            .listing
            .find(build)
            .is_some_and(|entry| entry.listed && matches!(entry.availability, Offered::Downloadable { .. }));
        if kept && !offered {
            let entry = fetched.listing.find(build).cloned();
            return self
                .install_kept(caller, program, build, entry, allow_end_of_life)
                .await;
        }
        let entry = fetched.listing.find(build).ok_or(ErrorCode::BuildNotListed)?;
        let not_downloadable =
            |reason: &str| ApiError::new(ErrorCode::NotDownloadable).with("reason", reason);
        match entry.availability {
            Offered::Downloadable { .. } => {}
            Offered::NoCommit => return Err(not_downloadable("noCommit").into()),
            Offered::NoArchive => return Err(not_downloadable("noArchive").into()),
            Offered::Packed { .. } => return Err(not_downloadable("packed").into()),
        }
        if self
            .status
            .borrow()
            .installed
            .iter()
            .any(|installed| installed.build == build)
        {
            return Err(ErrorCode::AlreadyInstalled.into());
        }
        if entry.support(self.clock.now()) == Support::EndOfLife && !allow_end_of_life {
            return Err(ErrorCode::EndOfLife.into());
        }
        let request = fetched
            .listing
            .install_request(build)
            .ok_or_else(|| not_downloadable("noCommit"))?;
        self.ask(|reply| Command::Install {
            caller: caller.clone(),
            request: Box::new(request),
            allow_end_of_life,
            reply,
        })
        .await
    }

    /// Starts the install of a build from the build archive, which Cfx.re no longer offers or
    /// offers as a `server.7z` alone. `entry` is what the catalog still says of it.
    async fn install_kept(
        &self,
        caller: &Caller,
        program: ServerProgram,
        build: u32,
        entry: Option<observer_artifacts::catalog::CatalogBuild>,
        allow_end_of_life: bool,
    ) -> Result<ArtifactsStatus, Error> {
        if self
            .status
            .borrow()
            .installed
            .iter()
            .any(|installed| installed.build == build)
        {
            return Err(ErrorCode::AlreadyInstalled.into());
        }
        let now = self.clock.now();
        if entry.is_some_and(|entry| entry.support(now) == Support::EndOfLife) && !allow_end_of_life {
            return Err(ErrorCode::EndOfLife.into());
        }
        let copy = self
            .archive
            .as_ref()
            .and_then(|archive| archive.lend(program, build))
            .ok_or(ErrorCode::BuildNotListed)?;
        self.ask(|reply| Command::InstallKept {
            caller: caller.clone(),
            copy: Box::new(copy),
            allow_end_of_life,
            reply,
        })
        .await
    }

    /// Starts the copy of a build folder of the owner's. The owner names the build number. A
    /// folder that is missing, not a folder or inside the artifacts folder fails the job at its
    /// check, as what the copy finds does.
    pub async fn import(&self, caller: &Caller, folder: &str, build: u32) -> Result<ArtifactsStatus, Error> {
        let program = self.status.borrow().program;
        if !builds_of(program).contains(&build) {
            return Err(ErrorCode::InvalidRequest.into());
        }
        let problem = folder_problem(folder, PathRules::host())
            .or_else(|| (!Path::new(folder).is_absolute()).then_some(LaunchProblem::NotAbsolute));
        if let Some(problem) = problem {
            return Err(ApiError::new(ErrorCode::InvalidImportFolder)
                .with("problem", serde_json::to_value(problem).unwrap_or_default())
                .into());
        }
        self.ask(|reply| Command::Import {
            caller: caller.clone(),
            folder: PathBuf::from(folder),
            build,
            reply,
        })
        .await
    }

    /// Cancels the running job, until its build is being installed.
    pub async fn cancel_job(&self, caller: &Caller) -> Result<ArtifactsStatus, Error> {
        self.ask(|reply| Command::CancelJob {
            caller: caller.clone(),
            reply,
        })
        .await
    }

    /// Chooses the build FXServer runs, now, at its next start or at the next scheduled restart.
    /// `now` restarts FXServer, which also takes the right to control it, checked as `method
    /// path` before anything changes.
    pub async fn select(
        &self,
        caller: &Caller,
        request: SelectBuild,
        method: &str,
        path: &str,
    ) -> Result<ArtifactsStatus, Error> {
        if request.apply == ApplyMode::Now {
            self.accounts
                .authorize(caller, Permissions::SERVER_CONTROL, method, path)
                .await?;
        }
        self.ask(|reply| Command::Select {
            caller: caller.clone(),
            request,
            reply,
        })
        .await
    }

    pub async fn cancel_pending(&self, caller: &Caller) -> Result<ArtifactsStatus, Error> {
        self.ask(|reply| Command::CancelPending {
            caller: caller.clone(),
            reply,
        })
        .await
    }

    pub async fn delete(&self, caller: &Caller, build: u32) -> Result<ArtifactsStatus, Error> {
        self.ask(|reply| Command::Delete {
            caller: caller.clone(),
            build,
            reply,
        })
        .await
    }

    /// What a cleanup would remove now.
    pub async fn cleanup_preview(&self) -> Result<CleanupPreview, Error> {
        self.ask(|reply| Command::Preview { reply }).await
    }

    /// Removes the builds of the preview the user saw; a preview that changed since is a
    /// conflict.
    pub async fn cleanup(&self, caller: &Caller, builds: Vec<u32>) -> Result<CleanupResult, Error> {
        self.ask(|reply| Command::Cleanup {
            caller: caller.clone(),
            builds,
            reply,
        })
        .await
    }

    pub async fn change_settings(
        &self,
        caller: &Caller,
        change: ArtifactSettingsChange,
    ) -> Result<ArtifactsStatus, Error> {
        self.ask(|reply| Command::Settings {
            caller: caller.clone(),
            change,
            reply,
        })
        .await
    }

    async fn ask<T>(&self, command: impl FnOnce(Reply<T>) -> Command) -> Result<T, Error> {
        let (reply, answer) = oneshot::channel();
        self.commands
            .send(command(reply))
            .await
            .map_err(|_| ErrorCode::ShuttingDown)?;
        answer.await.map_err(|_| ErrorCode::ShuttingDown)?
    }
}

fn job_running(status: &ArtifactsStatus) -> bool {
    status
        .job
        .as_ref()
        .is_some_and(|job| job.state == JobState::Running)
}

/// What a job does, by kind.
enum Work {
    Install(Box<InstallRequest>),
    Import(PathBuf),
    /// From the build archive, which keeps its copy until the job ends.
    Kept {
        copy: Box<KeptCopy>,
        fingerprint: Option<String>,
    },
}

/// The progress a job reports, which the task reads at its own pace.
#[derive(Default)]
struct Live {
    step: Option<JobStep>,
    received: u64,
    total: u64,
    entries: Option<(Arc<AtomicU64>, Option<u64>)>,
}

/// The job running, or the last one.
struct Slot {
    job: Job,
    cancel: CancellationToken,
    live: Arc<Mutex<Live>>,
    task: Option<JoinHandle<()>>,
    /// The bytes received at each publication of the last few seconds.
    rate: DownloadRate,
    /// Who started it: nobody for Observer, which follows the latest build.
    starter: Option<Caller>,
}

struct Finished {
    id: u32,
    result: Result<Installed, InstallError>,
}

struct Driver {
    db: Database,
    clock: Clock,
    /// The artifacts folder, FXServer's builds' and the parent of cfx-server's.
    base: PathBuf,
    /// The program of the server's edition, whose builds alone this driver shows and runs.
    program: ServerProgram,
    http: Http,
    root: PathBuf,
    installer: Arc<Installer>,
    servers: Servers,
    supervision: Supervision,
    schedule: watch::Receiver<ScheduleStatus>,
    timings: ArtifactTimings,
    catalog: BuildCatalog,
    archive: Option<BuildArchive>,
    state: ArtifactState,
    settings: ArtifactSettings,
    version: Option<i64>,
    installed: Vec<Scanned>,
    /// The build of the current run, from its spawn until it ends.
    running: Option<u32>,
    /// The builds the other servers hold, read again before any removal.
    elsewhere: Vec<u32>,
    probation: Probation,
    job: Option<Slot>,
    next_job: u32,
    /// The run that failed its probation and must end before the last healthy build starts.
    rollback_after: Option<u32>,
    disk: Option<DiskSpace>,
    status: watch::Sender<ArtifactsStatus>,
    /// When the latest build is next looked for.
    follow_at: Instant,
    /// The build downloading to follow the latest, which waits for the scheduled restart once in.
    following: Option<u32>,
}

impl Driver {
    async fn run(mut self, mut commands: mpsc::Receiver<Command>, stop: CancellationToken) {
        let mut events = self.supervision.supervisor().events();
        let mut launch_changes = self.servers.launch_changes();
        launch_changes.mark_unchanged();
        let (finished_tx, mut finished) = mpsc::channel::<Finished>(4);
        loop {
            let job_running = self.job.as_ref().is_some_and(|slot| slot.task.is_some());
            let probation_due = probation::passes_at(&self.probation, self.timings.stable_for).map(|at| {
                Duration::try_from(self.clock.now().duration_until(at))
                    .unwrap_or(Duration::ZERO)
                    .min(PROBATION_TICK)
            });
            tokio::select! {
                () = stop.cancelled() => break,
                command = commands.recv() => match command {
                    Some(command) => self.command(command, &finished_tx).await,
                    None => break,
                },
                event = events.recv() => match event {
                    Ok(event) => self.event(event).await,
                    Err(RecvError::Lagged(missed)) => {
                        warn!(missed, "the artifacts task missed events of the supervisor");
                    }
                    Err(RecvError::Closed) => break,
                },
                Ok(()) = launch_changes.changed() => self.reload().await,
                Some(done) = finished.recv() => self.finished(done).await,
                () = tokio::time::sleep(self.timings.progress_every), if job_running => {
                    self.publish();
                }
                () = tokio::time::sleep(probation_due.unwrap_or_default()), if probation_due.is_some() => {
                    self.probation_step(Input::Tick, false).await;
                }
                () = tokio::time::sleep_until(self.follow_at), if self.settings.follow_latest => {
                    self.follow(&finished_tx).await;
                }
            }
        }
        if let Some(slot) = self.job.as_mut() {
            slot.cancel.cancel();
            if let Some(task) = slot.task.take()
                && let Err(error) = task.await
            {
                warn!(%error, "the install job failed");
            }
        }
        // The job's end is audited even now: interrupted, or installed when its commit came first,
        // which also records its fingerprint and makes it the first build selected.
        while let Ok(done) = finished.try_recv() {
            self.finished(done).await;
        }
    }

    async fn command(&mut self, command: Command, finished: &mpsc::Sender<Finished>) {
        match command {
            Command::Install {
                caller,
                request,
                allow_end_of_life,
                reply,
            } => {
                let started = self.install(&caller, request, allow_end_of_life, finished).await;
                let _ = reply.send(started);
            }
            Command::Import {
                caller,
                folder,
                build,
                reply,
            } => {
                let started = self.import(&caller, folder, build, finished).await;
                let _ = reply.send(started);
            }
            Command::InstallKept {
                caller,
                copy,
                allow_end_of_life,
                reply,
            } => {
                let started = self
                    .install_kept(&caller, copy, allow_end_of_life, finished)
                    .await;
                let _ = reply.send(started);
            }
            Command::CancelJob { caller, reply } => {
                let _ = reply.send(self.cancel_job(&caller).await);
            }
            Command::Select {
                caller,
                request,
                reply,
            } => {
                let _ = reply.send(self.select(&caller, request).await);
            }
            Command::CancelPending { caller, reply } => {
                let _ = reply.send(self.cancel_pending(&caller).await);
            }
            Command::Delete { caller, build, reply } => {
                self.read_elsewhere().await;
                let _ = reply.send(self.delete(&caller, build).await);
            }
            Command::Preview { reply } => {
                self.read_elsewhere().await;
                let _ = reply.send(Ok(self.preview()));
            }
            Command::Cleanup {
                caller,
                builds,
                reply,
            } => {
                self.read_elsewhere().await;
                let _ = reply.send(self.cleanup(&caller, builds).await);
            }
            Command::Settings {
                caller,
                change,
                reply,
            } => {
                let _ = reply.send(self.change_settings(&caller, change).await);
            }
            Command::Rescan => {
                self.rescan().await;
                self.publish();
            }
        }
    }

    async fn install(
        &mut self,
        caller: &Caller,
        mut request: Box<InstallRequest>,
        allow_end_of_life: bool,
        finished: &mpsc::Sender<Finished>,
    ) -> Result<ArtifactsStatus, Error> {
        let build = request.build;
        self.refuse_job(build)?;
        if request.program != self.program {
            return Err(ErrorCode::Conflict.into());
        }
        let (program, platform) = (self.program, BuildPlatform::host());
        request.fingerprint = self
            .db
            .read(move |conn| stored::fingerprint(conn, program, platform, build))
            .await?;
        request.installed_by = Some(caller.username.clone());
        let mut details = json!({ "build": build, "kind": JobKind::Install });
        if allow_end_of_life {
            details["allowEndOfLife"] = json!(true);
        }
        self.audit(Record::by(caller, AuditAction::BuildInstallStarted).details(details))
            .await?;
        self.start_job(
            Some(caller),
            JobKind::Install,
            build,
            Work::Install(request),
            finished,
        );
        Ok(self.publish())
    }

    async fn import(
        &mut self,
        caller: &Caller,
        folder: PathBuf,
        build: u32,
        finished: &mpsc::Sender<Finished>,
    ) -> Result<ArtifactsStatus, Error> {
        self.refuse_job(build)?;
        // The folder is the owner's to see, as the launch settings' paths are: the log and the
        // manifest keep it, the audit log does not.
        let details = json!({ "build": build, "kind": JobKind::Import });
        self.audit(Record::by(caller, AuditAction::BuildInstallStarted).details(details))
            .await?;
        self.start_job(
            Some(caller),
            JobKind::Import,
            build,
            Work::Import(folder),
            finished,
        );
        Ok(self.publish())
    }

    async fn install_kept(
        &mut self,
        caller: &Caller,
        copy: Box<KeptCopy>,
        allow_end_of_life: bool,
        finished: &mpsc::Sender<Finished>,
    ) -> Result<ArtifactsStatus, Error> {
        let build = copy.kept.build;
        self.refuse_job(build)?;
        if copy.kept.program != self.program {
            return Err(ErrorCode::Conflict.into());
        }
        let (program, platform) = (self.program, BuildPlatform::host());
        let fingerprint = self
            .db
            .read(move |conn| stored::fingerprint(conn, program, platform, build))
            .await?;
        let kind = match copy.kept.content {
            observer_artifacts::KeptContent::Archive { .. } => JobKind::FromArchive,
            observer_artifacts::KeptContent::Folder => JobKind::Import,
        };
        let mut details = json!({ "build": build, "kind": kind, "fromArchive": true });
        if allow_end_of_life {
            details["allowEndOfLife"] = json!(true);
        }
        self.audit(Record::by(caller, AuditAction::BuildInstallStarted).details(details))
            .await?;
        self.start_job(
            Some(caller),
            kind,
            build,
            Work::Kept { copy, fingerprint },
            finished,
        );
        Ok(self.publish())
    }

    fn refuse_job(&self, build: u32) -> Result<(), Error> {
        if self.job.as_ref().is_some_and(|slot| slot.task.is_some()) {
            return Err(ErrorCode::JobRunning.into());
        }
        if self.installed.iter().any(|scanned| scanned.build == build) {
            return Err(ErrorCode::AlreadyInstalled.into());
        }
        Ok(())
    }

    fn start_job(
        &mut self,
        caller: Option<&Caller>,
        kind: JobKind,
        build: u32,
        work: Work,
        finished: &mpsc::Sender<Finished>,
    ) {
        let id = self.next_job;
        self.next_job += 1;
        let cancel = CancellationToken::new();
        let live = Arc::new(Mutex::new(Live::default()));
        let mut warnings = Vec::new();
        if self.installer.long_path().is_some() {
            warnings.push(JobWarning::LongPath);
        }
        if self.disk.is_none() {
            warnings.push(JobWarning::FreeSpaceUnknown);
        }
        let task = {
            let (installer, cancel, live, finished) = (
                Arc::clone(&self.installer),
                cancel.clone(),
                Arc::clone(&live),
                finished.clone(),
            );
            let by = Some(starter_name(caller));
            tokio::spawn(async move {
                let report = |progress: Progress| record(&live, &progress);
                let result = match work {
                    Work::Install(request) => installer.install(&request, &cancel, report).await,
                    Work::Import(folder) => installer.import(&folder, build, by, &cancel, report).await,
                    Work::Kept { copy, fingerprint } => {
                        installer
                            .install_kept(&copy.kept, &copy.content, fingerprint, None, by, &cancel, report)
                            .await
                    }
                };
                let _ = finished.send(Finished { id, result }).await;
            })
        };
        info!(build, ?kind, by = %starter_name(caller), "a build job started");
        self.job = Some(Slot {
            job: Job {
                id,
                kind,
                build,
                step: JobStep::PreCheck,
                state: JobState::Running,
                started_by: starter_name(caller),
                started_at: self.clock.now(),
                finished_at: None,
                download: None,
                entries: None,
                cancel_requested: false,
                failure: None,
                warnings,
            },
            cancel,
            live,
            task: Some(task),
            rate: DownloadRate::default(),
            starter: caller.cloned(),
        });
    }

    async fn cancel_job(&mut self, caller: &Caller) -> Result<ArtifactsStatus, Error> {
        let Some(slot) = self.job.as_mut().filter(|slot| slot.task.is_some()) else {
            return Err(ErrorCode::NoJob.into());
        };
        // The step is read and the token cancelled under the lock the job reports through: the job
        // reports its commit, then reads the token, so a cancel either stops it or finds it
        // committing.
        let committing = {
            let live = slot.live.lock().unwrap_or_else(PoisonError::into_inner);
            let committing = live.step == Some(JobStep::Commit);
            if !committing {
                slot.cancel.cancel();
            }
            committing
        };
        refresh(slot);
        if committing {
            return Err(ErrorCode::JobCommitting.into());
        }
        if !slot.job.cancel_requested {
            slot.job.cancel_requested = true;
            let details = json!({ "build": slot.job.build, "kind": slot.job.kind, "step": slot.job.step });
            self.audit(Record::by(caller, AuditAction::BuildInstallCancelled).details(details))
                .await?;
        }
        Ok(self.publish())
    }

    async fn finished(&mut self, done: Finished) {
        let now = self.clock.now();
        let Some(slot) = self.job.as_mut().filter(|slot| slot.job.id == done.id) else {
            return;
        };
        if let Some(task) = slot.task.take() {
            let _ = task.await;
        }
        refresh(slot);
        slot.job.finished_at = Some(now);
        let (build, kind) = (slot.job.build, slot.job.kind);
        let starter = slot.starter.clone();
        let by = |action| match &starter {
            Some(caller) => Record::by(caller, action),
            None => system(action, self.supervision.server()),
        };
        let record = match &done.result {
            Ok(installed) => {
                slot.job.state = JobState::Installed;
                slot.job.step = JobStep::Commit;
                info!(build, ?kind, "a build was installed");
                let mut details = json!({ "build": build, "kind": kind, "bytes": installed.manifest.bytes });
                if let Some(sha256) = installed.manifest.origin.archive_sha256() {
                    details["archiveSha256"] = json!(sha256);
                }
                by(AuditAction::BuildInstallFinished).details(details)
            }
            Err(error) => {
                warn!(build, ?kind, %error, "a build job ended without installing the build");
                // Cancelled by nobody: Observer stopping cut it short.
                let error = match error {
                    InstallError::Cancelled if !slot.job.cancel_requested => &InstallError::Interrupted,
                    error => error,
                };
                let failure = view::failure(error);
                slot.job.state = if matches!(error, InstallError::Cancelled) {
                    JobState::Cancelled
                } else {
                    JobState::Failed
                };
                let reason = serde_json::to_value(&failure)
                    .ok()
                    .and_then(|value| value.get("code").cloned())
                    .unwrap_or_default();
                let details =
                    json!({ "build": build, "kind": kind, "step": slot.job.step, "reason": reason });
                slot.job.failure = Some(failure);
                by(AuditAction::BuildInstallFinished)
                    .outcome(Outcome::Failure)
                    .details(details)
            }
        };
        if let Err(error) = self.audit(record).await {
            warn!(%error, "cannot audit the end of a build job");
        }
        let followed = self.following.take() == Some(build);
        match &done.result {
            Ok(installed) if installed.manifest.program == self.program => {
                self.installed_now(build, installed).await;
                if followed {
                    self.pend_followed(build).await;
                }
            }
            // Installed for the edition the server had when the job started: its fingerprint is
            // kept when that edition's builds are scanned again.
            _ => self.rescan().await,
        }
        self.publish();
    }

    /// Keeps the fingerprint of a new build and, when none is selected yet, selects it: a new
    /// Observer needs no other step. The legacy folder is forgotten once it is imported, or once
    /// a build is selected.
    async fn installed_now(&mut self, build: u32, installed: &Installed) {
        let now = self.clock.now();
        let sha256 = installed.manifest.origin.fingerprint().map(str::to_owned);
        let (program, platform) = (self.program, BuildPlatform::host());
        let first = self.state.selected.is_none();
        let legacy_imported = match (&installed.manifest.origin, &self.state.legacy_build_path) {
            (Origin::Import { folder }, Some(legacy)) => same_folder(folder, Path::new(legacy)),
            _ => false,
        };
        let server = self.supervision.server_id();
        let changed = self
            .change(move |tx, state| {
                if let Some(sha256) = &sha256 {
                    stored::remember_fingerprint(tx, program, platform, build, sha256, now)?;
                }
                if legacy_imported || first {
                    state.legacy_build_path = None;
                }
                if !first {
                    return Ok(false);
                }
                state.selected = Some(build);
                system(AuditAction::BuildSelected, &server)
                    .details(json!({ "build": build, "first": true }))
                    .write(tx, now)?;
                Ok(true)
            })
            .await;
        match changed {
            Ok(true) => self.servers.launch_changed(),
            Ok(false) => {}
            Err(error) => warn!(%error, "cannot record the build just installed"),
        }
        self.rescan().await;
        // The archive keeps the builds installed here.
        if let Some(archive) = &self.archive {
            archive.nudge();
        }
    }

    /// What choosing `build` is decided against.
    fn context(&self, build: u32) -> Context {
        let state = self.supervision.status().borrow().state;
        let server = match state {
            ServerState::Stopping => Server::Stopping,
            ServerState::Starting | ServerState::Online | ServerState::Degraded | ServerState::Hung => {
                Server::Running
            }
            ServerState::Stopped | ServerState::Crashed | ServerState::CrashLoop => Server::Down,
        };
        let now = self.clock.now();
        Context {
            installed: self.health(build),
            selected: self.state.selected,
            pending: self.state.pending.as_ref().map(|pending| pending.build),
            running: self.running,
            highest_run: self.state.highest_run,
            end_of_life: self
                .catalog
                .latest(self.program, &self.settings.branches)
                .is_some_and(|fetched| fetched.end_of_life(build, now)),
            server,
            restart_ahead: self.schedule.borrow().next.is_some(),
        }
    }

    async fn select(&mut self, caller: &Caller, request: SelectBuild) -> Result<ArtifactsStatus, Error> {
        let build = request.build;
        let now = self.clock.now();
        let context = self.context(build);
        let change = selection::decide(request, &context)?;
        let server = self.supervision.server_id();
        let caller_record = |action| Record::by(caller, action).target(&*server);
        match change {
            Change::Nothing => return Ok(self.publish()),
            Change::Select { restart } => {
                let mut details =
                    json!({ "build": build, "from": self.state.selected, "apply": request.apply });
                if request.confirm_kvp_rollback && context.highest_run.is_some_and(|highest| build < highest)
                {
                    details["kvpConfirmed"] = json!(true);
                }
                if request.allow_end_of_life && context.end_of_life {
                    details["endOfLifeAllowed"] = json!(true);
                }
                let record = caller_record(AuditAction::BuildSelected).details(details);
                self.change(move |tx, state| {
                    state.selected = Some(build);
                    state.pending = None;
                    state.notice = None;
                    // FXServer runs a build of the artifacts folder from now on, whatever it ran
                    // before.
                    state.legacy_build_path = None;
                    record.write(tx, now)?;
                    Ok(())
                })
                .await?;
                self.servers.launch_changed();
                if restart {
                    self.supervision.restart_server(caller).await?;
                }
            }
            Change::Pend => {
                let mut details = json!({ "build": build });
                if let Some(previous) = &self.state.pending {
                    details["previous"] = json!(previous.build);
                }
                let record = caller_record(AuditAction::PendingBuildSet).details(details);
                let by = caller.username.clone();
                self.change(move |tx, state| {
                    state.pending = Some(PendingBuild { build, by, at: now });
                    record.write(tx, now)?;
                    Ok(())
                })
                .await?;
            }
        }
        Ok(self.publish())
    }

    async fn cancel_pending(&mut self, caller: &Caller) -> Result<ArtifactsStatus, Error> {
        let Some(pending) = self.state.pending.clone() else {
            return Err(ErrorCode::NoPending.into());
        };
        let server = self.supervision.server_id();
        let record = Record::by(caller, AuditAction::PendingBuildCancelled)
            .target(&*server)
            .details(json!({ "build": pending.build }));
        let now = self.clock.now();
        self.change(move |tx, state| {
            state.pending = None;
            record.write(tx, now)?;
            Ok(())
        })
        .await?;
        Ok(self.publish())
    }

    async fn delete(&mut self, caller: &Caller, build: u32) -> Result<ArtifactsStatus, Error> {
        if !self.installed.iter().any(|scanned| scanned.build == build) {
            return Err(ErrorCode::BuildNotInstalled.into());
        }
        let reasons = self.protections().remove(&build).unwrap_or_default();
        if !reasons.is_empty() {
            return Err(ApiError::new(ErrorCode::BuildProtected)
                .with("reasons", serde_json::to_value(reasons).unwrap_or_default())
                .into());
        }
        match self.remove(build).await {
            Ok(bytes) => {
                let server = self.supervision.server_id();
                let record = Record::by(caller, AuditAction::BuildDeleted)
                    .target(&*server)
                    .details(json!({ "build": build, "bytes": bytes }));
                self.audit(record).await?;
                self.rescan().await;
                Ok(self.publish())
            }
            Err(Removal::InUse | Removal::Busy) => Err(ErrorCode::BuildInUse.into()),
            Err(Removal::Failed(error)) => Err(error),
        }
    }

    /// Deletes a build no process runs from. The process check comes first: on Linux a running
    /// build renames fine.
    async fn remove(&mut self, build: u32) -> Result<u64, Removal> {
        let folder = self.root.join(build.to_string());
        let users = tokio::task::spawn_blocking(move || observer_platform::processes_in(&folder))
            .await
            .map_err(|error| Removal::Failed(std::io::Error::other(error).into()))?
            .map_err(|error| Removal::Failed(error.into()))?;
        if !users.is_empty() {
            return Err(Removal::InUse);
        }
        match self.installer.delete(build).await {
            Ok(bytes) => Ok(bytes),
            Err(InstallError::Busy(_)) => Err(Removal::Busy),
            Err(error) => {
                warn!(build, %error, "cannot delete a build");
                Err(Removal::Failed(Error::Io(std::io::Error::other(
                    error.to_string(),
                ))))
            }
        }
    }

    fn preview(&self) -> CleanupPreview {
        let protected = self.protections();
        let candidates: Vec<Candidate> = self
            .installed
            .iter()
            .map(|scanned| Candidate {
                build: scanned.build,
                installed_at: scanned.manifest.as_ref().map(|manifest| manifest.installed_at),
                valid: scanned.health == Health::Valid,
            })
            .collect();
        let (remove, keep) = retention::plan(&candidates, &protected, usize::from(self.settings.keep_builds));
        let latest = self.catalog.latest(self.program, &self.settings.branches);
        let remove: Vec<CleanupBuild> = remove
            .into_iter()
            .map(|build| CleanupBuild {
                build,
                bytes: self.bytes(build),
                reinstallable: latest
                    .as_ref()
                    .is_some_and(|fetched| fetched.reinstallable(build)),
            })
            .collect();
        CleanupPreview {
            freed: remove.iter().map(|build| build.bytes).sum(),
            remove,
            keep: keep
                .into_iter()
                .map(|(build, protected)| KeptBuild { build, protected })
                .collect(),
        }
    }

    async fn cleanup(&mut self, caller: &Caller, builds: Vec<u32>) -> Result<CleanupResult, Error> {
        let mut asked = builds;
        asked.sort_unstable();
        let mut planned: Vec<u32> = self.preview().remove.iter().map(|build| build.build).collect();
        planned.sort_unstable();
        if asked != planned {
            return Err(ErrorCode::Conflict.into());
        }
        let mut result = CleanupResult {
            deleted: Vec::new(),
            skipped: Vec::new(),
            freed: 0,
        };
        for build in planned.into_iter().rev() {
            if self
                .protections()
                .get(&build)
                .is_some_and(|reasons| !reasons.is_empty())
            {
                continue;
            }
            match self.remove(build).await {
                Ok(bytes) => {
                    let server = self.supervision.server_id();
                    let record = Record::by(caller, AuditAction::BuildDeleted)
                        .target(&*server)
                        .details(json!({ "build": build, "bytes": bytes, "cleanup": true }));
                    self.audit(record).await?;
                    result.deleted.push(build);
                    result.freed += bytes;
                }
                Err(Removal::InUse) => result.skipped.push(SkippedBuild {
                    build,
                    reason: SkipReason::InUse,
                }),
                Err(Removal::Busy) => result.skipped.push(SkippedBuild {
                    build,
                    reason: SkipReason::Busy,
                }),
                Err(Removal::Failed(error)) => return Err(error),
            }
        }
        self.rescan().await;
        self.publish();
        Ok(result)
    }

    async fn change_settings(
        &mut self,
        caller: &Caller,
        change: ArtifactSettingsChange,
    ) -> Result<ArtifactsStatus, Error> {
        let issues = settings_issues(&change.settings);
        if !issues.is_empty() {
            return Err(ApiError::new(ErrorCode::InvalidArtifactSettings)
                .with("issues", serde_json::to_value(issues).unwrap_or_default())
                .into());
        }
        if change.version != self.version {
            return Err(ErrorCode::Conflict.into());
        }
        if change.settings == self.settings {
            return Ok(self.publish());
        }
        let version = self.version.map_or(1, |version| version + 1);
        let server = self.supervision.server_id();
        let record = Record::by(caller, AuditAction::ArtifactSettingsChanged)
            .target(&*server)
            .details(setting_changes(&self.settings, &change.settings));
        let (settings, now) = (change.settings.clone(), self.clock.now());
        let server = self.supervision.server_id();
        self.db
            .write(move |tx| -> Result<(), Error> {
                stored::save_settings(tx, &server, &settings, version, now)?;
                record.write(tx, now)?;
                Ok(())
            })
            .await?;
        // Turned on, the latest build is looked for at once.
        if change.settings.follow_latest && !self.settings.follow_latest {
            self.follow_at = Instant::now();
        }
        self.settings = change.settings;
        self.version = Some(version);
        Ok(self.publish())
    }

    /// One step towards the newest build Cfx.re lists, for an owner who follows it: its download,
    /// then its wait for the next scheduled restart, which the probation then judges.
    async fn follow(&mut self, finished: &mpsc::Sender<Finished>) {
        self.follow_at = Instant::now() + self.timings.follow_every;
        let fetched = match self
            .catalog
            .listing(self.program, &self.settings.branches, false)
            .await
        {
            Ok(fetched) => fetched,
            Err(error) => {
                warn!(%error, "the latest build could not be looked up; Observer looks again within the hour");
                return;
            }
        };
        let now = self.clock.now();
        let latest = fetched
            .listing
            .builds
            .iter()
            .find(|entry| entry.latest && entry.listed)
            .map(|entry| follow::Latest {
                build: entry.build,
                downloadable: matches!(entry.availability, Offered::Downloadable { .. }),
                end_of_life: entry.support(now) == Support::EndOfLife,
            });
        let installed: Vec<u32> = self.installed.iter().map(|scanned| scanned.build).collect();
        let facts = follow::Facts {
            latest,
            installed: &installed,
            selected: self.state.selected,
            pending: self.state.pending.as_ref().map(|pending| pending.build),
            highest_run: self.state.highest_run,
            job_running: self.job.as_ref().is_some_and(|slot| slot.task.is_some()),
            probation_open: self.probation.open.is_some(),
            restart_ahead: self.schedule.borrow().next.is_some(),
        };
        match follow::step(&facts) {
            follow::Step::Nothing => {}
            follow::Step::Pend(build) => self.pend_followed(build).await,
            follow::Step::Install(build) => {
                let Some(mut request) = fetched.listing.install_request(build) else {
                    return;
                };
                let (program, platform) = (self.program, BuildPlatform::host());
                request.fingerprint = match self
                    .db
                    .read(move |conn| stored::fingerprint(conn, program, platform, build))
                    .await
                {
                    Ok(fingerprint) => fingerprint,
                    Err(error) => {
                        warn!(%error, build, "the latest build's fingerprint could not be read");
                        return;
                    }
                };
                request.installed_by = Some(OBSERVER.to_owned());
                let details = json!({ "build": build, "kind": JobKind::Install, "reason": FOLLOW_REASON });
                if let Err(error) = self
                    .audit(
                        system(AuditAction::BuildInstallStarted, self.supervision.server()).details(details),
                    )
                    .await
                {
                    warn!(%error, build, "the download of the latest build could not be audited");
                    return;
                }
                info!(
                    build,
                    "Observer downloads the latest build, which the owner follows"
                );
                self.following = Some(build);
                self.start_job(
                    None,
                    JobKind::Install,
                    build,
                    Work::Install(Box::new(request)),
                    finished,
                );
                self.publish();
            }
        }
    }

    /// Makes a build Observer installed to follow the latest wait for the next scheduled restart.
    async fn pend_followed(&mut self, build: u32) {
        let request = SelectBuild {
            build,
            apply: ApplyMode::ScheduledRestart,
            confirm_kvp_rollback: false,
            allow_end_of_life: false,
        };
        match selection::decide(request, &self.context(build)) {
            Ok(Change::Pend) => {}
            Ok(_) => return,
            Err(error) => {
                info!(build, code = ?error.code, "the latest build does not wait for the scheduled restart");
                return;
            }
        }
        let now = self.clock.now();
        let mut details = json!({ "build": build, "reason": FOLLOW_REASON });
        if let Some(previous) = &self.state.pending {
            details["previous"] = json!(previous.build);
        }
        let record = system(AuditAction::PendingBuildSet, self.supervision.server()).details(details);
        let pended = self
            .change(move |tx, state| {
                state.pending = Some(PendingBuild {
                    build,
                    by: OBSERVER.to_owned(),
                    at: now,
                });
                record.write(tx, now)?;
                Ok(())
            })
            .await;
        if let Err(error) = pended {
            warn!(%error, build, "the latest build could not be set to wait for the scheduled restart");
        }
        self.publish();
    }

    async fn event(&mut self, event: Event) {
        let generation = event.generation;
        match event.kind {
            EventKind::Spawned { build, .. } => {
                self.running = self.build_of(&build);
                let Some(build) = self.running else {
                    return;
                };
                if self.state.highest_run.is_none_or(|highest| build > highest)
                    && let Err(error) = self
                        .change(move |_, state| {
                            state.highest_run = Some(build);
                            Ok(())
                        })
                        .await
                {
                    warn!(%error, "cannot record the highest build run");
                }
                self.probation_step(Input::Spawned { generation, build }, false)
                    .await;
            }
            EventKind::State { to, cause, .. } => {
                match to {
                    State::Online | State::Degraded => {
                        let silent = matches!(&cause, Cause::Unhealthy { problems } if late(problems));
                        self.probation_step(Input::Ready { generation, silent }, false)
                            .await;
                    }
                    State::Stopping => {
                        let end = End::Requested;
                        self.probation_step(Input::Ended { generation, end }, false).await;
                    }
                    State::Hung => {
                        let end = End::Hung;
                        self.probation_step(Input::Ended { generation, end }, true).await;
                    }
                    State::Crashed => {
                        self.running = None;
                        let end = match cause {
                            Cause::BindError { .. } => End::BindError,
                            Cause::Hang { .. } => End::Hung,
                            _ => End::Crashed,
                        };
                        self.probation_step(Input::Ended { generation, end }, false).await;
                    }
                    State::Stopped => {
                        self.running = None;
                        if matches!(cause, Cause::LicenceRejected { .. }) {
                            let end = End::LicenceRejected;
                            self.probation_step(Input::Ended { generation, end }, false).await;
                        }
                    }
                    State::CrashLoop => self.running = None,
                    State::Starting => {}
                }
                let ended = matches!(to, State::Crashed | State::Stopped | State::CrashLoop);
                if ended && self.rollback_after == Some(generation) {
                    self.rollback_after = None;
                    self.start_last_healthy().await;
                }
                self.publish();
            }
            // Only a degraded run's problems change.
            EventKind::Health { problems } => {
                let silent = late(&problems);
                self.probation_step(Input::Ready { generation, silent }, false)
                    .await;
                self.publish();
            }
            _ => {}
        }
    }

    /// The build number of a folder FXServer was started from, when it is one of the artifacts
    /// folder's.
    fn build_of(&self, folder: &Path) -> Option<u32> {
        let folder = std::path::absolute(folder).ok()?;
        if folder.parent()? != self.root {
            return None;
        }
        folder
            .file_name()?
            .to_str()?
            .parse()
            .ok()
            .filter(|build| builds_of(self.program).contains(build))
    }

    /// Runs the probation one step and does what it says. `still_running` is a run that failed
    /// before it ended, as a hang does: the last healthy build waits for its end.
    async fn probation_step(&mut self, input: Input, still_running: bool) {
        let now = self.clock.now();
        let (next, verdicts) = probation::step(self.probation.clone(), input, now, self.timings.stable_for);
        self.probation = next;
        let generation = match input {
            Input::Ended { generation, .. } => Some(generation),
            _ => None,
        };
        for verdict in verdicts {
            if let Err(error) = self.verdict(verdict, generation, still_running).await {
                warn!(%error, ?verdict, "cannot record the probation's verdict");
            }
        }
        self.publish();
    }

    async fn verdict(
        &mut self,
        verdict: Verdict,
        generation: Option<u32>,
        still_running: bool,
    ) -> Result<(), Error> {
        let now = self.clock.now();
        match verdict {
            Verdict::Opened { build, from } => {
                info!(build, ?from, "a probation opened");
                self.change(move |_, state| {
                    state.probation = Some(stored::OpenProbation { build, from });
                    Ok(())
                })
                .await
            }
            Verdict::Closed { .. } => {
                self.change(move |_, state| {
                    state.probation = None;
                    Ok(())
                })
                .await
            }
            Verdict::Passed { build } => {
                info!(build, "a probation passed");
                let server = self.supervision.server_id();
                self.change(move |tx, state| {
                    state.probation = None;
                    state.last_healthy = Some(HealthyBuild { build, since: now });
                    system(AuditAction::ProbationPassed, &server)
                        .details(json!({ "build": build }))
                        .write(tx, now)?;
                    Ok(())
                })
                .await
            }
            Verdict::Failed { build, from, reason } => {
                self.probation_failed(build, from, reason, generation, still_running)
                    .await
            }
        }
    }

    /// Goes back to the last healthy build when it may, and says why when it does not.
    async fn probation_failed(
        &mut self,
        build: u32,
        from: Option<u32>,
        reason: probation::Failure,
        generation: Option<u32>,
        still_running: bool,
    ) -> Result<(), Error> {
        let now = self.clock.now();
        let valid = from.is_some_and(|from| self.health(from) == Some(Ok(())));
        let target =
            probation::rollback_target(self.settings.auto_rollback, from, valid, self.state.highest_run);
        let server = self.supervision.server_id();
        let failure = self
            .change(move |tx, state| {
                state.probation = None;
                let (kept, other) = match target {
                    // Chosen while the build was on probation, so already handed over: the
                    // supervisor's recovery starts it, and nothing goes back.
                    _ if state.selected != Some(build) => (NoticeReason::Replaced, state.selected),
                    Err(kept) => (kept.reason(), None),
                    Ok(to) => {
                        state.selected = Some(to);
                        state.notice = Some(ArtifactNotice {
                            kind: NoticeKind::RolledBack,
                            build,
                            other: Some(to),
                            reason: reason.reason(),
                            at: now,
                        });
                        system(AuditAction::BuildRolledBack, &server)
                            .outcome(Outcome::Failure)
                            .details(json!({ "from": build, "to": to, "reason": reason.reason() }))
                            .write(tx, now)?;
                        return Ok(Fallback::RolledBack(to));
                    }
                };
                state.notice = Some(ArtifactNotice {
                    kind: NoticeKind::ProbationFailed,
                    build,
                    other,
                    reason: kept,
                    at: now,
                });
                system(AuditAction::ProbationFailed, &server)
                    .outcome(Outcome::Failure)
                    .details(json!({ "build": build, "reason": reason.reason(), "why": kept }))
                    .write(tx, now)?;
                Ok(Fallback::Kept(kept))
            })
            .await?;
        match failure {
            Fallback::Kept(why) => {
                warn!(
                    build,
                    ?reason,
                    ?why,
                    "a build failed its probation: nothing goes back"
                );
            }
            Fallback::RolledBack(to) => {
                warn!(
                    build,
                    ?reason,
                    to,
                    "a build failed its probation: going back to the last healthy one"
                );
                self.servers.launch_changed();
                if still_running {
                    self.rollback_after = generation;
                } else {
                    self.start_last_healthy().await;
                }
            }
        }
        Ok(())
    }

    async fn start_last_healthy(&mut self) {
        if let Err(error) = self.supervision.start_after_rollback().await {
            warn!(%error, "cannot start the last healthy build");
        }
    }

    /// Takes in a change another writer made: the schedule's promotion of the pending build, or a
    /// setup that moved the server to an edition of another program.
    async fn reload(&mut self) {
        let server = self.supervision.server_id();
        match self.servers.launch_settings(&server).await {
            Ok(stored) if program_of(stored.as_ref()) != self.program => {
                self.switch(program_of(stored.as_ref())).await;
                return;
            }
            Ok(_) => {}
            Err(error) => warn!(%error, "cannot read the launch settings"),
        }
        let program = self.program;
        let server = self.supervision.server_id();
        match self
            .db
            .read(move |conn| stored::state(conn, &server, program))
            .await
        {
            Ok(state) => {
                self.state = state;
                self.publish();
            }
            Err(error) => warn!(%error, "cannot read the artifact state"),
        }
    }

    /// Moves to the builds of another program, after a setup that changed the edition: its own
    /// folder, state and probation. A job under way installs for the edition it started for, and
    /// is cancelled: a build of the other program is of no use to this one.
    async fn switch(&mut self, program: ServerProgram) {
        info!(
            ?program,
            "the edition changed: builds of another server program are shown and run"
        );
        if let Some(slot) = self.job.as_mut().filter(|slot| slot.task.is_some()) {
            slot.job.cancel_requested = true;
            slot.cancel.cancel();
        }
        let root = builds_root(&self.base, program);
        if let Err(error) = tokio::fs::create_dir_all(&root).await {
            warn!(%error, "cannot make the folder of the builds");
        }
        self.program = program;
        self.installer = Arc::new(Installer::new(self.http.clone(), root.clone(), program));
        self.root = root;
        self.installer.sweep().await;
        let server = self.supervision.server_id();
        match self
            .db
            .read(move |conn| stored::state(conn, &server, program))
            .await
        {
            Ok(state) => self.state = state,
            Err(error) => {
                warn!(%error, "cannot read the artifact state");
                self.state = ArtifactState::default();
            }
        }
        self.probation = Probation {
            open: self.state.probation,
            run: None,
            last_healthy: self.state.last_healthy.map(|healthy| healthy.build),
        };
        self.rollback_after = None;
        self.installed = Vec::new();
        self.rescan().await;
        self.publish();
    }

    /// Changes the stored state in one transaction, from what is stored now: the schedule's
    /// promotion writes it too.
    async fn change<T, F>(&mut self, change: F) -> Result<T, Error>
    where
        T: Send + 'static,
        F: FnOnce(&Transaction<'_>, &mut ArtifactState) -> Result<T, observer_store::StoreError>
            + Send
            + 'static,
    {
        let (now, program) = (self.clock.now(), self.program);
        let server = self.supervision.server_id();
        let (state, value) = self
            .db
            .write(move |tx| -> Result<_, Error> {
                let mut state = stored::state(tx, &server, program)?;
                let value = change(tx, &mut state)?;
                let saved = stored::save_state(tx, &server, program, &state, now)?;
                Ok((saved, value))
            })
            .await?;
        self.probation.last_healthy = state.last_healthy.map(|healthy| healthy.build);
        self.probation.open = state.probation;
        self.state = state;
        Ok(value)
    }

    /// Looks at the folder, the volume and the manifests again. A build the command line
    /// installed shows up, with its fingerprint.
    async fn rescan(&mut self) {
        let distrusted: Vec<u32> = self
            .installed
            .iter()
            .filter(|scanned| scanned.health == Health::Broken(Broken::ArchiveChanged))
            .map(|scanned| scanned.build)
            .collect();
        match self.installer.installed().await {
            Ok(installed) => self.installed = installed,
            Err(error) => warn!(%error, "cannot list the installed builds"),
        }
        let root = self.root.clone();
        self.disk = tokio::task::spawn_blocking(move || observer_platform::volume_space(&root))
            .await
            .ok()
            .and_then(Result::ok)
            .map(|space| DiskSpace {
                free: space.available,
                total: space.total,
            });
        let fingerprints: Vec<(u32, String)> = self
            .installed
            .iter()
            .filter_map(|scanned| {
                let manifest = scanned.manifest.as_ref()?;
                Some((scanned.build, manifest.origin.fingerprint()?.to_owned()))
            })
            .collect();
        if fingerprints.is_empty() {
            return;
        }
        // The first archive seen of a build is the one trusted: a build whose manifest names
        // another, installed by hand or by a command line that did not compare, is not run.
        let (program, platform, now) = (self.program, BuildPlatform::host(), self.clock.now());
        let changed = self
            .db
            .write(move |tx| {
                let mut changed = Vec::new();
                for (build, sha256) in &fingerprints {
                    match stored::fingerprint(tx, program, platform, *build)? {
                        Some(first) if first != *sha256 => changed.push(*build),
                        Some(_) => {}
                        None => stored::remember_fingerprint(tx, program, platform, *build, sha256, now)?,
                    }
                }
                Ok::<_, Error>(changed)
            })
            .await;
        let changed = match changed {
            Ok(changed) => changed,
            Err(error) => {
                warn!(%error, "cannot compare the installed builds with their fingerprints");
                return;
            }
        };
        for scanned in &mut self.installed {
            if changed.contains(&scanned.build) {
                if !distrusted.contains(&scanned.build) {
                    warn!(
                        build = scanned.build,
                        "a build came from an archive other than the one first installed: it is not run"
                    );
                }
                scanned.health = Health::Broken(Broken::ArchiveChanged);
            }
        }
    }

    /// Selects the build folder of the launch settings from before, when it already lies in the
    /// artifacts folder: it is the build FXServer ran, installed by the command line.
    async fn adopt(&mut self) -> Result<(), Error> {
        let Some(legacy) = self.state.legacy_build_path.clone() else {
            return Ok(());
        };
        if self.program != ServerProgram::FxServer {
            return Ok(());
        }
        if self.state.selected.is_some() {
            return Ok(());
        }
        let Some(build) = std::fs::canonicalize(&legacy).ok().and_then(|folder| {
            let root = std::fs::canonicalize(&self.root).ok()?;
            if folder.parent()? != root {
                return None;
            }
            folder.file_name()?.to_str()?.parse::<u32>().ok()
        }) else {
            return Ok(());
        };
        if self.health(build) != Some(Ok(())) {
            return Ok(());
        }
        let now = self.clock.now();
        let server = self.supervision.server_id();
        self.change(move |tx, state| {
            state.selected = Some(build);
            state.last_healthy = Some(HealthyBuild { build, since: now });
            // It ran on this server's data, which the KVP guard must know before its next spawn.
            state.highest_run = state.highest_run.max(Some(build));
            state.legacy_build_path = None;
            system(AuditAction::BuildSelected, &server)
                .details(json!({ "build": build, "adopted": true }))
                .write(tx, now)?;
            Ok(())
        })
        .await?;
        info!(
            build,
            "the build folder of the launch settings is the selected build"
        );
        Ok(())
    }

    fn health(&self, build: u32) -> Option<Result<(), observer_domain::artifacts::BrokenReason>> {
        let scanned = self.installed.iter().find(|scanned| scanned.build == build)?;
        Some(match scanned.health {
            Health::Valid => Ok(()),
            Health::Broken(broken) => Err(view::broken_reason(broken)),
        })
    }

    fn bytes(&self, build: u32) -> u64 {
        self.installed
            .iter()
            .find(|scanned| scanned.build == build)
            .map_or(0, |scanned| scanned.bytes)
    }

    /// Reads which builds the other servers hold. Unreadable, every installed build counts as
    /// held, so that nothing another server needs goes.
    async fn read_elsewhere(&mut self) {
        let server = self.supervision.server_id();
        let program = self.program;
        match self
            .db
            .read(move |conn| stored::held_elsewhere(conn, &server, program))
            .await
        {
            Ok(held) => self.elsewhere = held,
            Err(error) => {
                warn!(%error, "cannot read the builds the other servers hold");
                self.elsewhere = self.installed.iter().map(|scanned| scanned.build).collect();
            }
        }
    }

    /// Why each build in use may not be deleted.
    fn protections(&self) -> BTreeMap<u32, Vec<Protection>> {
        let mut protected: BTreeMap<u32, Vec<Protection>> = BTreeMap::new();
        let mut protect = |build: Option<u32>, reason| {
            if let Some(build) = build {
                protected.entry(build).or_default().push(reason);
            }
        };
        protect(self.state.selected, Protection::Selected);
        protect(
            self.state.pending.as_ref().map(|pending| pending.build),
            Protection::Pending,
        );
        protect(self.running, Protection::Running);
        protect(
            self.state.last_healthy.map(|healthy| healthy.build),
            Protection::LastHealthy,
        );
        protect(
            self.state.probation.map(|probation| probation.build),
            Protection::Probation,
        );
        for &build in &self.elsewhere {
            protect(Some(build), Protection::OtherServer);
        }
        protected
    }

    async fn audit(&self, record: Record) -> Result<(), Error> {
        let now = self.clock.now();
        let server = self.supervision.server_id();
        let record = record.target(&*server);
        self.db
            .write(move |tx| record.write(tx, now).map_err(Error::from))
            .await
    }

    fn status(&self) -> ArtifactsStatus {
        let probation = self
            .probation
            .open
            .map(|open| observer_domain::artifacts::Probation {
                build: open.build,
                from: open.from,
                ready_at: self.probation.run.and_then(|run| run.ready_at),
                passes_at: probation::passes_at(&self.probation, self.timings.stable_for),
            });
        ArtifactsStatus {
            program: self.program,
            platform: BuildPlatform::host(),
            installed: self.installed.iter().map(view::installed).collect(),
            selected: self.state.selected,
            pending: self.state.pending.clone(),
            running: self.running,
            last_healthy: self.state.last_healthy,
            probation,
            highest_run: self.state.highest_run,
            notice: self.state.notice.clone(),
            job: self.job.as_ref().map(|slot| slot.job.clone()),
            settings: self.settings.clone(),
            version: self.version,
            legacy_folder: self.state.legacy_build_path.is_some(),
            long_path: self
                .installer
                .long_path()
                .and_then(|length| u32::try_from(length).ok()),
            disk: self.disk,
        }
    }

    /// Republishes the status when it changed, a running job's progress included, and returns it.
    fn publish(&mut self) -> ArtifactsStatus {
        if let Some(slot) = self.job.as_mut().filter(|slot| slot.task.is_some()) {
            refresh(slot);
        }
        let next = self.status();
        self.status.send_if_modified(|current| {
            let changed = *current != next;
            if changed {
                current.clone_from(&next);
            }
            changed
        });
        next
    }
}

enum Removal {
    InUse,
    Busy,
    Failed(Error),
}

/// What a failed probation led to.
enum Fallback {
    /// Nothing went back, for this reason.
    Kept(NoticeReason),
    /// The last healthy build is selected again.
    RolledBack(u32),
}

/// Whether a degraded run's problems hold a late heartbeat or HTTP: the silence a hang starts
/// with, which holds a probation's pass. A slow tick, a refused probe or a watchdog bark say the
/// server still answers.
fn late(problems: &[Problem]) -> bool {
    problems
        .iter()
        .any(|problem| matches!(problem, Problem::HeartbeatLate | Problem::HttpLate))
}

/// Whether two paths name the same folder, as the file system resolves them when it can.
fn same_folder(one: &Path, other: &Path) -> bool {
    match (std::fs::canonicalize(one), std::fs::canonicalize(other)) {
        (Ok(one), Ok(other)) => one == other,
        _ => one == other,
    }
}

/// The name Observer starts a job, and sets a pending build, under.
const OBSERVER: &str = "observer";
/// Why Observer itself installed, or set pending, a build.
const FOLLOW_REASON: &str = "followLatest";
/// How long after Observer starts the latest build is first looked for.
const FOLLOW_FIRST: Duration = Duration::from_mins(1);

fn starter_name(caller: Option<&Caller>) -> String {
    caller.map_or_else(|| OBSERVER.to_owned(), |caller| caller.username.clone())
}

fn system(action: AuditAction, server: &str) -> Record {
    Record::operator(ActorKind::System, action)
        .on(server)
        .target(server)
}

/// What a job reported, kept for the task to read.
fn record(live: &Mutex<Live>, progress: &Progress) {
    let mut live = live.lock().unwrap_or_else(PoisonError::into_inner);
    live.step = Some(view::step(progress));
    match progress {
        Progress::Downloading { received, total } => {
            live.received = *received;
            live.total = *total;
        }
        Progress::Extracting { total, done } => live.entries = Some((Arc::clone(done), *total)),
        Progress::Copying { total, done } => live.entries = Some((Arc::clone(done), Some(*total))),
        Progress::Checking | Progress::Verifying | Progress::Validating | Progress::Committing => {}
    }
}

/// The bytes a download receives per second, over the last few seconds.
#[derive(Debug, Default)]
pub(crate) struct DownloadRate {
    samples: VecDeque<(Instant, u64)>,
}

impl DownloadRate {
    pub(crate) fn measure(&mut self, received: u64, total: u64) -> DownloadProgress {
        let now = Instant::now();
        self.samples.push_back((now, received));
        while self
            .samples
            .front()
            .is_some_and(|(at, _)| now.duration_since(*at) > RATE_WINDOW)
        {
            self.samples.pop_front();
        }
        let rate = match (self.samples.front(), self.samples.back()) {
            (Some((first, from)), Some((last, to))) if last > first => {
                let seconds = last.duration_since(*first).as_secs_f64();
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    clippy::cast_precision_loss,
                    reason = "a rate of bytes per second, shown to a tenth of a megabyte"
                )]
                let rate = (to.saturating_sub(*from) as f64 / seconds) as u64;
                rate
            }
            _ => 0,
        };
        DownloadProgress {
            received,
            total,
            rate,
        }
    }
}

/// Brings a job's step and counters up to what it reported, with the rate over the last seconds.
fn refresh(slot: &mut Slot) {
    let live = slot.live.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(step) = live.step {
        slot.job.step = step;
    }
    if live.total > 0 {
        slot.job.download = Some(slot.rate.measure(live.received, live.total));
    }
    if let Some((done, total)) = &live.entries {
        slot.job.entries = Some(EntryProgress {
            done: done.load(Ordering::Relaxed),
            total: *total,
        });
    }
}

/// Everything wrong with artifact settings, at most one problem per branch.
fn settings_issues(settings: &ArtifactSettings) -> Vec<ArtifactSettingsIssue> {
    let mut issues = Vec::new();
    if !(1..=MAX_KEEP_BUILDS).contains(&settings.keep_builds) {
        issues.push(ArtifactSettingsIssue {
            field: ArtifactSettingsField::KeepBuilds,
            index: None,
            problem: ArtifactSettingsProblem::OutOfRange,
        });
    }
    if settings.branches.len() > MAX_BRANCHES {
        issues.push(ArtifactSettingsIssue {
            field: ArtifactSettingsField::Branches,
            index: None,
            problem: ArtifactSettingsProblem::TooMany,
        });
    }
    for (index, name) in settings.branches.iter().enumerate().take(MAX_BRANCHES) {
        let problem = match name.parse::<observer_artifacts::Branch>() {
            Err(_) => Some(ArtifactSettingsProblem::Invalid),
            Ok(branch) if branch.is_master() => Some(ArtifactSettingsProblem::Master),
            Ok(_) if settings.branches[..index].contains(name) => Some(ArtifactSettingsProblem::Duplicate),
            Ok(_) => None,
        };
        if let Some(problem) = problem {
            issues.push(ArtifactSettingsIssue {
                field: ArtifactSettingsField::Branches,
                index: Some(index),
                problem,
            });
        }
    }
    issues
}

/// Each setting that differs, with its value before and after.
fn setting_changes(before: &ArtifactSettings, after: &ArtifactSettings) -> Value {
    let fields = |settings: &ArtifactSettings| match serde_json::to_value(settings) {
        Ok(Value::Object(fields)) => fields,
        _ => Map::new(),
    };
    let old = fields(before);
    let changed: Map<String, Value> = fields(after)
        .into_iter()
        .filter_map(|(name, value)| {
            let previous = old.get(&name).cloned().unwrap_or(Value::Null);
            (previous != value).then(|| (name, json!({ "before": previous, "after": value })))
        })
        .collect();
    Value::Object(changed)
}

/// What the status watch holds until the first real status is made.
fn placeholder() -> ArtifactsStatus {
    ArtifactsStatus {
        program: ServerProgram::FxServer,
        platform: BuildPlatform::host(),
        installed: Vec::new(),
        selected: None,
        pending: None,
        running: None,
        last_healthy: None,
        probation: None,
        highest_run: None,
        notice: None,
        job: None,
        settings: ArtifactSettings::default(),
        version: None,
        legacy_folder: false,
        long_path: None,
        disk: None,
    }
}

/// What a scheduled restart did with the pending build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Promotion {
    Applied {
        build: u32,
        from: Option<u32>,
    },
    /// Deleted or broken since it was chosen: the restart goes ahead on the selected build.
    Dropped {
        build: u32,
    },
}

/// Makes the pending build the selected one, when it is still installed and valid, or drops it
/// with a notice. It runs in the transaction of the schedule's restart, before the launch is
/// handed over, so that the restart starts the build it applied.
pub(crate) fn promote_pending(
    tx: &Transaction<'_>,
    server: &str,
    artifacts: &Path,
    now: Timestamp,
) -> Result<Option<Promotion>, Error> {
    let program = program_of(launch::get(tx, server)?.as_ref());
    let state = stored::state(tx, server, program)?;
    let Some(pending) = state.pending.clone() else {
        return Ok(None);
    };
    let folder = builds_root(artifacts, program).join(pending.build.to_string());
    let (manifest, mut health) =
        observer_artifacts::inspect(&folder, pending.build, Platform::host(), program);
    let archive = manifest
        .as_ref()
        .and_then(|manifest| manifest.origin.archive_sha256());
    if let Some(sha256) = archive
        && stored::fingerprint(tx, program, BuildPlatform::host(), pending.build)?
            .is_some_and(|first| first != sha256)
    {
        health = Health::Broken(Broken::ArchiveChanged);
    }
    let mut next = ArtifactState {
        pending: None,
        ..state.clone()
    };
    let promotion = if health == Health::Valid {
        next.selected = Some(pending.build);
        system(AuditAction::PendingBuildApplied, server)
            .details(json!({ "build": pending.build, "from": state.selected, "at": now }))
            .write(tx, now)?;
        Promotion::Applied {
            build: pending.build,
            from: state.selected,
        }
    } else {
        let reason = if std::fs::symlink_metadata(&folder).is_err() {
            NoticeReason::NotInstalled
        } else {
            NoticeReason::Broken
        };
        next.notice = Some(ArtifactNotice {
            kind: NoticeKind::PendingDropped,
            build: pending.build,
            other: None,
            reason,
            at: now,
        });
        system(AuditAction::PendingBuildDropped, server)
            .outcome(Outcome::Failure)
            .details(json!({ "build": pending.build, "reason": reason }))
            .write(tx, now)?;
        Promotion::Dropped { build: pending.build }
    };
    stored::save_state(tx, server, program, &next, now)?;
    Ok(Some(promotion))
}

#[cfg(test)]
mod tests;
