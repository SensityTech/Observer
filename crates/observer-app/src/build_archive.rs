//! Observer's build archive: the archives of FXServer's builds as Cfx.re served them, downloaded
//! as soon as Cfx.re offers them and kept, so that a build stays installable once Cfx.re stops
//! offering it. One task for all of Observer owns the folder: it looks at the catalog when
//! Observer starts and every hour, downloads one build at a time at the rate the owner set, keeps
//! the archive within its budget, and answers the owner's pins, removals and imports.

mod plan;

use std::collections::{HashMap, VecDeque};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use observer_artifacts::catalog::{Availability as Offer, CatalogBuild, PolicyDate};
use observer_artifacts::{
    ArchiveKind, Error as KeepError, Http, Installer, KeepRequest, Keeper, Kept, KeptContent, KeptFrom,
    Origin, Platform, Progress,
};
use observer_domain::artifacts::{BuildPlatform, DiskSpace, JobStep, PolicyDay, builds_of};
use observer_domain::audit::{ActorKind, AuditAction, Outcome};
use observer_domain::build_archive::{
    ArchiveCheck, ArchiveImport, ArchiveJob, ArchiveJobKind, ArchiveOutcome, ArchiveProtection,
    ArchiveSettings, ArchiveSettingsChange, ArchiveStatus, ArchivedBuild, KeepMode, KeptKind, KeptSource,
    settings_issues,
};
use observer_domain::edition::ServerProgram;
use observer_domain::error::{ApiError, ErrorCode};
use observer_store::artifacts as stored;
use observer_store::{Database, settings as stored_settings};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

use self::plan::{Held, Installed as PlanInstalled, Offered, Want};
use crate::artifacts::{BuildCatalog, DownloadRate, builds_root, program_of};
use crate::audit::Record;
use crate::{Caller, Clock, Error, Servers};

const SETTINGS_KEY: &str = "build_archive";
const COMMANDS: usize = 16;
/// A while after Observer starts, so that the first look does not slow its start.
const FIRST_LOOK: Duration = Duration::from_mins(1);
const LOOK_EVERY: Duration = Duration::from_hours(1);
const PROGRESS_EVERY: Duration = Duration::from_millis(500);
/// A download that failed is not tried again before this; a build installed here is copied
/// meanwhile.
const RETRY_AFTER: SignedDuration = SignedDuration::from_hours(24);
const MIB: u64 = 1024 * 1024;
const GIB: u64 = 1024 * MIB;

/// What [`BuildArchive::start`] works with.
pub struct BuildArchiveSetup {
    pub db: Database,
    pub clock: Clock,
    /// Where the builds are kept unless the owner named a folder: `build-archive` under the data
    /// folder.
    pub default_root: PathBuf,
    /// The artifacts folder, whose installed builds the archive keeps.
    pub artifacts: PathBuf,
    pub catalog: BuildCatalog,
    pub http: Http,
    pub servers: Servers,
    /// Observer's own folders and files, which a folder the owner names must keep clear of.
    pub own: Vec<PathBuf>,
}

/// The archive. Clones talk to the same task.
#[derive(Clone)]
pub struct BuildArchive {
    commands: mpsc::Sender<Command>,
    status: watch::Receiver<ArchiveStatus>,
    shared: Arc<Shared>,
}

/// The archive's task; [`BuildArchiveTask::close`] stops a download under way, then ends.
pub struct BuildArchiveTask {
    task: JoinHandle<()>,
    stop: CancellationToken,
}

impl BuildArchiveTask {
    pub async fn close(self) {
        self.stop.cancel();
        if let Err(error) = self.task.await {
            warn!(%error, "the build archive's task failed");
        }
    }
}

/// What a server's builds read of the archive without asking its task.
struct Shared {
    keeper: Keeper,
    kept: Mutex<Vec<Kept>>,
    /// The builds being installed from the archive, which it does not remove meanwhile.
    leases: Mutex<Vec<(ServerProgram, u32)>>,
}

/// A kept build a server installs from, held until the install ends.
pub(crate) struct KeptCopy {
    pub kept: Kept,
    pub content: PathBuf,
    pub _lease: Lease,
}

pub(crate) struct Lease {
    shared: Arc<Shared>,
    key: (ServerProgram, u32),
}

impl Drop for Lease {
    fn drop(&mut self) {
        let mut leases = self.shared.leases.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(at) = leases.iter().position(|key| *key == self.key) {
            leases.swap_remove(at);
        }
    }
}

type Reply<T> = oneshot::Sender<Result<T, Error>>;

enum Command {
    Settings {
        caller: Caller,
        change: ArchiveSettingsChange,
        reply: Reply<()>,
    },
    Pin {
        caller: Caller,
        program: ServerProgram,
        build: u32,
        pinned: bool,
        reply: Reply<()>,
    },
    Remove {
        caller: Caller,
        program: ServerProgram,
        build: u32,
        last_copy: bool,
        reply: Reply<()>,
    },
    Import {
        caller: Caller,
        import: ArchiveImport,
        reply: Reply<()>,
    },
    /// Looks at the catalog now; a reply, when someone asked.
    Look { reply: Option<Reply<()>> },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stored {
    settings: ArchiveSettings,
    version: i64,
}

impl BuildArchive {
    /// Reads the settings and what the folder keeps, then starts the task. The first look at the
    /// catalog comes a minute later.
    pub async fn start(setup: BuildArchiveSetup) -> Result<(Self, BuildArchiveTask), Error> {
        let stored: Option<Stored> = setup
            .db
            .read(|conn| stored_settings::get(conn, SETTINGS_KEY))
            .await?
            .and_then(|text| serde_json::from_str(&text).ok());
        let (settings, version) = stored.map_or((ArchiveSettings::default(), None), |stored| {
            (stored.settings, Some(stored.version))
        });
        // The folder the settings name is taken now, for as long as Observer runs.
        let root = settings
            .folder
            .as_deref()
            .map_or_else(|| setup.default_root.clone(), PathBuf::from);
        let root = std::path::absolute(&root).unwrap_or(root);
        tokio::fs::create_dir_all(&root).await?;
        let keeper = Keeper::new(setup.http.clone(), root);
        keeper.sweep().await;
        let kept = keeper.scan().await.unwrap_or_else(|error| {
            warn!(%error, "the build archive's folder cannot be read");
            Vec::new()
        });
        let shared = Arc::new(Shared {
            keeper,
            kept: Mutex::new(kept),
            leases: Mutex::default(),
        });
        let mut driver = Driver {
            db: setup.db,
            clock: setup.clock,
            artifacts: setup.artifacts,
            catalog: setup.catalog,
            http: setup.http,
            servers: setup.servers,
            own: setup.own,
            shared: Arc::clone(&shared),
            settings,
            version,
            holdings: HashMap::new(),
            queue: VecDeque::new(),
            job: None,
            last: None,
            check: None,
            failed: HashMap::new(),
            disk: None,
            next_look: Instant::now() + FIRST_LOOK,
            status: watch::channel(placeholder()).0,
        };
        driver.read_holdings().await;
        driver.measure_disk().await;
        let (status_tx, status) = watch::channel(driver.status());
        driver.status = status_tx;
        let (commands, commands_rx) = mpsc::channel(COMMANDS);
        let stop = CancellationToken::new();
        let task = tokio::spawn(driver.run(commands_rx, stop.clone()));
        Ok((
            Self {
                commands,
                status,
                shared,
            },
            BuildArchiveTask { task, stop },
        ))
    }

    /// The folder the builds are kept in, as Observer started with it.
    pub fn root(&self) -> &Path {
        self.shared.keeper.root()
    }

    /// The status as the owner sees it, or without the folder for anyone else.
    pub fn status(&self, owner: bool) -> ArchiveStatus {
        let mut status = self.status.borrow().clone();
        if !owner {
            status.folder = None;
        }
        status
    }

    pub async fn change_settings(
        &self,
        caller: &Caller,
        change: ArchiveSettingsChange,
    ) -> Result<ArchiveStatus, Error> {
        self.ask(|reply| Command::Settings {
            caller: caller.clone(),
            change,
            reply,
        })
        .await?;
        Ok(self.status(caller.is_owner))
    }

    pub async fn pin(
        &self,
        caller: &Caller,
        program: ServerProgram,
        build: u32,
        pinned: bool,
    ) -> Result<ArchiveStatus, Error> {
        self.ask(|reply| Command::Pin {
            caller: caller.clone(),
            program,
            build,
            pinned,
            reply,
        })
        .await?;
        Ok(self.status(caller.is_owner))
    }

    pub async fn remove(
        &self,
        caller: &Caller,
        program: ServerProgram,
        build: u32,
        last_copy: bool,
    ) -> Result<ArchiveStatus, Error> {
        self.ask(|reply| Command::Remove {
            caller: caller.clone(),
            program,
            build,
            last_copy,
            reply,
        })
        .await?;
        Ok(self.status(caller.is_owner))
    }

    /// Queues the import of an archive or a folder of the owner's, ahead of the downloads.
    pub async fn import(&self, caller: &Caller, import: ArchiveImport) -> Result<ArchiveStatus, Error> {
        self.ask(|reply| Command::Import {
            caller: caller.clone(),
            import,
            reply,
        })
        .await?;
        Ok(self.status(caller.is_owner))
    }

    /// Looks at the catalog now rather than within the hour.
    pub async fn look(&self, caller: &Caller) -> Result<ArchiveStatus, Error> {
        self.ask(|reply| Command::Look { reply: Some(reply) }).await?;
        Ok(self.status(caller.is_owner))
    }

    /// Asks for a look soon, after a build was installed: the archive keeps the builds installed
    /// here.
    pub(crate) fn nudge(&self) {
        let _ = self.commands.try_send(Command::Look { reply: None });
    }

    /// The kept build of `program` numbered `build`, held for an install until the copy drops.
    pub(crate) fn lend(&self, program: ServerProgram, build: u32) -> Option<KeptCopy> {
        let kept = self
            .shared
            .kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|kept| kept.program == program && kept.build == build && kept.platform == Platform::host())
            .cloned()?;
        let key = (program, build);
        self.shared
            .leases
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(key);
        Some(KeptCopy {
            content: self.shared.keeper.content(&kept),
            kept,
            _lease: Lease {
                shared: Arc::clone(&self.shared),
                key,
            },
        })
    }

    /// The builds of `program` the archive keeps.
    pub(crate) fn kept(&self, program: ServerProgram) -> Vec<u32> {
        self.shared
            .kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|kept| kept.program == program && kept.platform == Platform::host())
            .map(|kept| kept.build)
            .collect()
    }

    async fn ask(&self, command: impl FnOnce(Reply<()>) -> Command) -> Result<(), Error> {
        let (reply, answer) = oneshot::channel();
        self.commands
            .send(command(reply))
            .await
            .map_err(|_| ErrorCode::ShuttingDown)?;
        answer.await.map_err(|_| ErrorCode::ShuttingDown)?
    }
}

/// What to keep, and where it comes from.
#[derive(Debug, Clone)]
enum Work {
    Download(Box<KeepRequest>),
    /// A copy of a build installed here.
    Copy {
        program: ServerProgram,
        build: u32,
        folder: PathBuf,
    },
    Import {
        caller: Box<Caller>,
        import: ArchiveImport,
    },
}

impl Work {
    fn key(&self) -> (ServerProgram, u32) {
        match self {
            Self::Download(request) => (request.program, request.build),
            Self::Copy { program, build, .. } => (*program, *build),
            Self::Import { import, .. } => (import.program, import.build),
        }
    }

    fn kind(&self) -> ArchiveJobKind {
        match self {
            Self::Download(_) => ArchiveJobKind::Download,
            Self::Copy { .. } => ArchiveJobKind::Copy,
            Self::Import { .. } => ArchiveJobKind::Import,
        }
    }
}

#[derive(Default)]
struct Live {
    step: Option<JobStep>,
    received: u64,
    total: u64,
}

struct Running {
    work: Work,
    started_at: Timestamp,
    live: Arc<Mutex<Live>>,
    rate: DownloadRate,
    cancel: CancellationToken,
    task: JoinHandle<()>,
}

struct Finished {
    result: Result<Kept, KeepError>,
}

struct Driver {
    db: Database,
    clock: Clock,
    artifacts: PathBuf,
    catalog: BuildCatalog,
    http: Http,
    servers: Servers,
    own: Vec<PathBuf>,
    shared: Arc<Shared>,
    settings: ArchiveSettings,
    version: Option<i64>,
    /// For each program, the builds the servers use and their last healthy ones, as of the last
    /// read.
    holdings: HashMap<ServerProgram, (Vec<u32>, Vec<u32>)>,
    queue: VecDeque<Work>,
    job: Option<Running>,
    last: Option<ArchiveOutcome>,
    check: Option<ArchiveCheck>,
    /// When a download of a build last failed.
    failed: HashMap<(ServerProgram, u32), Timestamp>,
    disk: Option<DiskSpace>,
    next_look: Instant,
    status: watch::Sender<ArchiveStatus>,
}

impl Driver {
    async fn run(mut self, mut commands: mpsc::Receiver<Command>, stop: CancellationToken) {
        let (finished_tx, mut finished) = mpsc::channel::<Finished>(2);
        loop {
            let busy = self.job.is_some();
            tokio::select! {
                () = stop.cancelled() => break,
                command = commands.recv() => match command {
                    Some(command) => self.command(command, &finished_tx).await,
                    None => break,
                },
                Some(done) = finished.recv() => {
                    self.finished(done).await;
                    self.next_job(&finished_tx);
                    self.publish();
                }
                () = tokio::time::sleep(PROGRESS_EVERY), if busy => self.publish(),
                () = tokio::time::sleep_until(self.next_look) => {
                    self.look().await;
                    self.next_job(&finished_tx);
                    self.publish();
                }
            }
        }
        // The job's end is audited even now: interrupted, or kept when it came first.
        if let Some(job) = &self.job {
            job.cancel.cancel();
            drop(finished_tx);
            if let Some(done) = finished.recv().await {
                self.finished(done).await;
            }
        }
    }

    async fn command(&mut self, command: Command, finished: &mpsc::Sender<Finished>) {
        match command {
            Command::Settings {
                caller,
                change,
                reply,
            } => {
                let _ = reply.send(self.change_settings(&caller, change).await);
            }
            Command::Pin {
                caller,
                program,
                build,
                pinned,
                reply,
            } => {
                let _ = reply.send(self.pin(&caller, program, build, pinned).await);
            }
            Command::Remove {
                caller,
                program,
                build,
                last_copy,
                reply,
            } => {
                self.read_holdings().await;
                let _ = reply.send(self.remove(&caller, program, build, last_copy).await);
            }
            Command::Import {
                caller,
                import,
                reply,
            } => {
                let _ = reply.send(self.queue_import(caller, import));
                self.next_job(finished);
            }
            Command::Look { reply } => {
                self.look().await;
                self.next_job(finished);
                if let Some(reply) = reply {
                    let _ = reply.send(Ok(()));
                }
            }
        }
        self.publish();
    }

    async fn change_settings(&mut self, caller: &Caller, change: ArchiveSettingsChange) -> Result<(), Error> {
        let mut own = self.own.clone();
        own.push(self.artifacts.clone());
        own.extend(self.server_folders().await);
        let issues = settings_issues(&change.settings, |folder| overlaps(Path::new(folder), &own));
        if !issues.is_empty() {
            return Err(ApiError::new(ErrorCode::InvalidArchiveSettings)
                .with("issues", serde_json::to_value(issues).unwrap_or_default())
                .into());
        }
        if change.version != self.version {
            return Err(ErrorCode::Conflict.into());
        }
        if change.settings == self.settings {
            return Ok(());
        }
        let version = self.version.map_or(1, |version| version + 1);
        let record = Record::by(caller, AuditAction::BuildArchiveSettingsChanged)
            .details(changes(&self.settings, &change.settings));
        let stored = serde_json::to_string(&Stored {
            settings: change.settings.clone(),
            version,
        })
        .map_err(|error| Error::Io(std::io::Error::other(error)))?;
        let now = self.clock.now();
        self.db
            .write(move |tx| -> Result<(), Error> {
                stored_settings::set(tx, SETTINGS_KEY, &stored)?;
                record.write(tx, now)?;
                Ok(())
            })
            .await?;
        let look = change.settings.mode != self.settings.mode
            || change.settings.budget_gib != self.settings.budget_gib;
        self.settings = change.settings;
        self.version = Some(version);
        if look {
            self.next_look = Instant::now();
        }
        if self.settings.mode == KeepMode::Off {
            self.queue.retain(|work| matches!(work, Work::Import { .. }));
        }
        Ok(())
    }

    async fn pin(
        &mut self,
        caller: &Caller,
        program: ServerProgram,
        build: u32,
        pinned: bool,
    ) -> Result<(), Error> {
        let mut kept = self
            .find(program, build)
            .ok_or(ErrorCode::ArchivedBuildNotFound)?;
        if kept.pinned == pinned {
            return Ok(());
        }
        kept.pinned = pinned;
        self.shared
            .keeper
            .record(&kept)
            .await
            .map_err(|error| io_error(&error))?;
        self.replace(kept);
        let record = Record::by(caller, AuditAction::ArchivedBuildPinned)
            .target(build.to_string())
            .details(json!({ "program": program, "build": build, "pinned": pinned }));
        self.audit(record).await
    }

    async fn remove(
        &mut self,
        caller: &Caller,
        program: ServerProgram,
        build: u32,
        last_copy: bool,
    ) -> Result<(), Error> {
        let kept = self
            .find(program, build)
            .ok_or(ErrorCode::ArchivedBuildNotFound)?;
        let protected = self.protections(&kept);
        let blocking: Vec<ArchiveProtection> = protected
            .iter()
            .copied()
            .filter(|reason| match reason {
                ArchiveProtection::Pinned | ArchiveProtection::Installing => true,
                ArchiveProtection::NoLongerOffered => !last_copy,
                ArchiveProtection::InUse | ArchiveProtection::LastHealthy => false,
            })
            .collect();
        if !blocking.is_empty() {
            return Err(ApiError::new(ErrorCode::ArchivedBuildProtected)
                .with("reasons", serde_json::to_value(blocking).unwrap_or_default())
                .into());
        }
        if self
            .job
            .as_ref()
            .is_some_and(|job| job.work.key() == (program, build))
        {
            return Err(ErrorCode::ArchiveBusy.into());
        }
        let bytes = self
            .shared
            .keeper
            .remove(&kept)
            .await
            .map_err(|error| io_error(&error))?;
        self.forget(program, build);
        let mut details = json!({ "program": program, "build": build, "bytes": bytes });
        if protected.contains(&ArchiveProtection::NoLongerOffered) {
            details["lastCopy"] = json!(true);
        }
        info!(build, ?program, "a build was removed from the build archive");
        self.measure_disk().await;
        self.audit(
            Record::by(caller, AuditAction::ArchivedBuildRemoved)
                .target(build.to_string())
                .details(details),
        )
        .await
    }

    fn queue_import(&mut self, caller: Caller, import: ArchiveImport) -> Result<(), Error> {
        if !builds_of(import.program).contains(&import.build) {
            return Err(ErrorCode::InvalidRequest.into());
        }
        if !Path::new(&import.path).is_absolute() || import.path.len() > 4096 {
            return Err(ApiError::new(ErrorCode::InvalidImportFolder)
                .with("problem", json!("notAbsolute"))
                .into());
        }
        let key = (import.program, import.build);
        if self.find(key.0, key.1).is_some() {
            return Err(ErrorCode::AlreadyKept.into());
        }
        if self.job.as_ref().is_some_and(|job| job.work.key() == key)
            || self
                .queue
                .iter()
                .any(|work| matches!(work, Work::Import { .. }) && work.key() == key)
        {
            return Err(ErrorCode::ArchiveBusy.into());
        }
        self.queue.retain(|work| work.key() != key);
        self.queue.push_front(Work::Import {
            caller: Box::new(caller),
            import,
        });
        Ok(())
    }

    /// Reads what Cfx.re offers and what the servers hold, then plans the downloads and removes
    /// what the budget no longer leaves room for.
    async fn look(&mut self) {
        self.next_look = Instant::now() + LOOK_EVERY;
        let now = self.clock.now();
        match self.shared.keeper.scan().await {
            Ok(kept) => *self.shared.kept.lock().unwrap_or_else(PoisonError::into_inner) = kept,
            Err(error) => warn!(%error, "the build archive's folder cannot be read"),
        }
        self.read_holdings().await;
        let programs = self.programs().await;
        let mut wants: Vec<Want> = Vec::new();
        let mut sources: HashMap<(ServerProgram, u32), Work> = HashMap::new();
        let mut answered = 0;
        // Off, the archive reads nothing of Cfx.re: it only keeps within its budget what it holds.
        let looking = self.settings.mode != KeepMode::Off;
        for &program in programs.iter().filter(|_| looking) {
            if self.wants_of(program, now, &mut wants, &mut sources).await {
                answered += 1;
            }
        }
        let held: Vec<Held> = self
            .kept_list()
            .iter()
            .map(|kept| Held {
                program: kept.program,
                build: kept.build,
                bytes: kept.bytes,
                protected: !self.protections(kept).is_empty(),
            })
            .collect();
        let budget = (self.settings.budget_gib > 0).then(|| u64::from(self.settings.budget_gib) * GIB);
        let fit = plan::fit(&held, &wants, budget);
        for (program, build) in fit.prune {
            self.prune(program, build).await;
        }
        let running = self.job.as_ref().map(|job| job.work.key());
        self.queue.retain(|work| matches!(work, Work::Import { .. }));
        for want in fit.download {
            let key = (want.program, want.build);
            if Some(key) == running {
                continue;
            }
            if let Some(work) = sources.remove(&key) {
                self.queue.push_back(work);
            }
        }
        self.check = Some(ArchiveCheck {
            at: now,
            failed: looking && !programs.is_empty() && answered == 0,
            over_budget: fit.left_out,
        });
        self.measure_disk().await;
    }

    /// The builds of `program` the mode wants, with where each comes from. False when the catalog
    /// could not be read.
    async fn wants_of(
        &mut self,
        program: ServerProgram,
        now: Timestamp,
        wants: &mut Vec<Want>,
        sources: &mut HashMap<(ServerProgram, u32), Work>,
    ) -> bool {
        let listing = match self.catalog.listing(program, &[], false).await {
            Ok(fetched) => Some(fetched),
            Err(error) => {
                warn!(%error, ?program, "the build archive could not read the catalog; it looks again within the hour");
                None
            }
        };
        let builds = listing.as_ref().map(|fetched| fetched.listing.builds.as_slice());
        if let Some(builds) = builds {
            self.learn(program, builds).await;
        }
        let artifacts = Installer::new(self.http.clone(), builds_root(&self.artifacts, program), program);
        let scanned = artifacts.installed().await.unwrap_or_default();
        let (in_use, healthy) = self.holdings.get(&program).cloned().unwrap_or_default();
        let offers: Vec<Offered> = builds
            .unwrap_or_default()
            .iter()
            .filter(|entry| offered(entry))
            .map(|entry| Offered {
                build: entry.build,
                recommended: entry.recommended,
                latest: entry.latest,
                bytes: size(entry),
            })
            .collect();
        let here: Vec<PlanInstalled> = scanned
            .iter()
            .filter(|scanned| scanned.manifest.is_some())
            .map(|scanned| PlanInstalled {
                build: scanned.build,
                in_use: in_use.contains(&scanned.build) || healthy.contains(&scanned.build),
                bytes: scanned.manifest.as_ref().map(|manifest| match &manifest.origin {
                    Origin::Download { archive_bytes, .. } => *archive_bytes,
                    Origin::Import { .. } => manifest.bytes,
                }),
            })
            .collect();
        for want in plan::wanted(self.settings.mode, program, &offers, &here) {
            let source = match builds.and_then(|builds| builds.iter().find(|entry| entry.build == want.build))
            {
                Some(entry) if offered(entry) && !self.failed_lately(program, want.build, now) => self
                    .request(program, entry)
                    .await
                    .map(|request| Work::Download(Box::new(request))),
                _ => scanned
                    .iter()
                    .find(|scanned| scanned.build == want.build)
                    .and_then(|scanned| self.installed_source(program, scanned, now)),
            };
            if let Some(source) = source {
                sources.insert((program, want.build), source);
                wants.push(want);
            }
        }
        listing.is_some()
    }

    /// Keeps what the catalog says of the kept builds: whether Cfx.re still offers them, and the
    /// dates of its support policy.
    async fn learn(&mut self, program: ServerProgram, builds: &[CatalogBuild]) {
        for mut kept in self
            .kept_list()
            .into_iter()
            .filter(|kept| kept.program == program)
        {
            let entry = builds.iter().find(|entry| entry.build == kept.build);
            let before = kept.clone();
            kept.offered = entry.is_some_and(offered);
            if let Some(entry) = entry {
                if let Some(PolicyDate::At(at)) = entry.end_of_support {
                    kept.end_of_support = Some(at);
                }
                if let Some(PolicyDate::At(at)) = entry.end_of_life {
                    kept.end_of_life = Some(at);
                }
            }
            if kept != before {
                match self.shared.keeper.record(&kept).await {
                    Ok(()) => self.replace(kept),
                    Err(error) => {
                        warn!(%error, build = kept.build, "the build archive cannot update a kept build's record");
                    }
                }
            }
        }
    }

    /// What downloading a build the catalog offers takes.
    async fn request(&self, program: ServerProgram, entry: &CatalogBuild) -> Option<KeepRequest> {
        let platform = Platform::host();
        let (url, kind, sha256) = match &entry.availability {
            Offer::Downloadable {
                url, kind, sha256, ..
            } => (url.clone(), *kind, sha256.clone()),
            Offer::Packed { url, .. } => (url.clone(), ArchiveKind::SevenZip, None),
            Offer::NoCommit | Offer::NoArchive => return None,
        };
        let fingerprint = if kind == platform.archive() {
            let build = entry.build;
            self.db
                .read(move |conn| stored::fingerprint(conn, program, BuildPlatform::host(), build))
                .await
                .ok()
                .flatten()
        } else {
            None
        };
        let at = |date: Option<PolicyDate>| match date {
            Some(PolicyDate::At(at)) => Some(at),
            _ => None,
        };
        Some(KeepRequest {
            build: entry.build,
            program,
            platform,
            url,
            kind,
            sha256,
            fingerprint,
            commit: entry.commit,
            branch: entry.branch.clone(),
            end_of_support: at(entry.end_of_support),
            end_of_life: at(entry.end_of_life),
            pace: Some(u64::from(self.settings.rate_mib) * MIB),
        })
    }

    /// How to keep a build installed here that the catalog does not offer: its archive again from
    /// where it was downloaded, or a copy of its folder.
    fn installed_source(
        &self,
        program: ServerProgram,
        scanned: &observer_artifacts::Scanned,
        now: Timestamp,
    ) -> Option<Work> {
        let manifest = scanned.manifest.as_ref()?;
        if let Origin::Download {
            source_url,
            commit,
            branch,
            ..
        } = &manifest.origin
            && !self.failed_lately(program, scanned.build, now)
            && let Ok(url) = source_url.parse::<reqwest::Url>()
            && let Some(kind) = kind_of(&url)
        {
            return Some(Work::Download(Box::new(KeepRequest {
                build: scanned.build,
                program,
                platform: Platform::host(),
                url,
                kind,
                sha256: None,
                fingerprint: manifest.origin.fingerprint().map(str::to_owned),
                commit: *commit,
                branch: branch.clone(),
                end_of_support: None,
                end_of_life: None,
                pace: Some(u64::from(self.settings.rate_mib) * MIB),
            })));
        }
        (scanned.health == observer_artifacts::Health::Valid).then(|| Work::Copy {
            program,
            build: scanned.build,
            folder: scanned.path.clone(),
        })
    }

    async fn prune(&mut self, program: ServerProgram, build: u32) {
        let Some(kept) = self.find(program, build) else {
            return;
        };
        match self.shared.keeper.remove(&kept).await {
            Ok(bytes) => {
                self.forget(program, build);
                info!(
                    build,
                    ?program,
                    "the build archive removed a build to stay within its budget"
                );
                let record = Record::operator(ActorKind::System, AuditAction::BuildArchivePruned)
                    .target(build.to_string())
                    .details(json!({
                        "program": program,
                        "build": build,
                        "bytes": bytes,
                        "budgetGib": self.settings.budget_gib,
                    }));
                if let Err(error) = self.audit(record).await {
                    warn!(%error, build, "the build archive cannot audit a removal");
                }
            }
            Err(error) => warn!(%error, build, "the build archive cannot remove a build"),
        }
    }

    fn next_job(&mut self, finished: &mpsc::Sender<Finished>) {
        if self.job.is_some() {
            return;
        }
        let Some(work) = self.queue.pop_front() else {
            return;
        };
        let cancel = CancellationToken::new();
        let live = Arc::new(Mutex::new(Live::default()));
        let task = {
            let (keeper, cancel, live, finished, work) = (
                self.shared.keeper.clone(),
                cancel.clone(),
                Arc::clone(&live),
                finished.clone(),
                work.clone(),
            );
            let db = self.db.clone();
            tokio::spawn(async move {
                let report = |progress: Progress| track(&live, &progress);
                let result = match work {
                    Work::Download(request) => keeper.keep(&request, &cancel, report).await,
                    Work::Copy {
                        program,
                        build,
                        folder,
                    } => {
                        keeper
                            .import_folder(&folder, build, program, KeptFrom::Installed, &cancel, report)
                            .await
                    }
                    Work::Import { import, .. } => {
                        let path = PathBuf::from(&import.path);
                        if tokio::fs::metadata(&path)
                            .await
                            .is_ok_and(|metadata| metadata.is_dir())
                        {
                            keeper
                                .import_folder(
                                    &path,
                                    import.build,
                                    import.program,
                                    KeptFrom::Import,
                                    &cancel,
                                    report,
                                )
                                .await
                        } else {
                            let (program, build) = (import.program, import.build);
                            let fingerprint = db
                                .read(move |conn| {
                                    stored::fingerprint(conn, program, BuildPlatform::host(), build)
                                })
                                .await
                                .ok()
                                .flatten();
                            keeper
                                .import_archive(&path, build, program, fingerprint, &cancel, report)
                                .await
                        }
                    }
                };
                let _ = finished.send(Finished { result }).await;
            })
        };
        let (program, build) = work.key();
        info!(build, ?program, kind = ?work.kind(), "the build archive keeps a build");
        self.job = Some(Running {
            work,
            started_at: self.clock.now(),
            live,
            rate: DownloadRate::default(),
            cancel,
            task,
        });
    }

    async fn finished(&mut self, done: Finished) {
        let Some(job) = self.job.take() else {
            return;
        };
        let _ = job.task.await;
        let now = self.clock.now();
        let (program, build) = job.work.key();
        let kind = job.work.kind();
        let step = job.live.lock().unwrap_or_else(PoisonError::into_inner).step;
        let mut record = match &job.work {
            Work::Import { caller, .. } => Record::by(caller, AuditAction::BuildArchived),
            _ => Record::operator(ActorKind::System, AuditAction::BuildArchived),
        }
        .target(build.to_string());
        let failure = match done.result {
            Ok(kept) => {
                info!(
                    build,
                    ?program,
                    bytes = kept.bytes,
                    "the build archive kept a build"
                );
                let mut details =
                    json!({ "program": program, "build": build, "kind": kind, "bytes": kept.bytes });
                if let Some(sha256) = kept.sha256() {
                    details["sha256"] = json!(sha256);
                }
                record = record.details(details);
                if let Some(fingerprint) = kept.fingerprint().map(str::to_owned) {
                    let platform = BuildPlatform::host();
                    if let Err(error) = self
                        .db
                        .write(move |tx| {
                            stored::remember_fingerprint(tx, program, platform, build, &fingerprint, now)
                        })
                        .await
                    {
                        warn!(%error, build, "the build archive cannot remember a build's fingerprint");
                    }
                }
                self.failed.remove(&(program, build));
                // Whether Cfx.re offers what the owner brought is the catalog's to say, at once.
                if kind == ArchiveJobKind::Import {
                    self.next_look = Instant::now();
                }
                self.shared
                    .kept
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(kept);
                None
            }
            Err(error) => {
                warn!(build, ?program, %error, "the build archive did not keep a build");
                let error = match error {
                    KeepError::Cancelled => KeepError::Interrupted,
                    error => error,
                };
                let failure = crate::artifacts::failure_of(&error);
                let reason = serde_json::to_value(&failure)
                    .ok()
                    .and_then(|value| value.get("code").cloned())
                    .unwrap_or_default();
                record = record.outcome(Outcome::Failure).details(json!({
                    "program": program,
                    "build": build,
                    "kind": kind,
                    "step": step.unwrap_or(JobStep::PreCheck),
                    "reason": reason,
                }));
                if !matches!(error, KeepError::Interrupted) {
                    self.failed.insert((program, build), now);
                }
                Some(failure)
            }
        };
        self.last = Some(ArchiveOutcome {
            kind,
            program,
            build,
            at: now,
            failure,
        });
        if let Err(error) = self.audit(record).await {
            warn!(%error, build, "the build archive cannot audit a kept build");
        }
        self.measure_disk().await;
    }

    fn failed_lately(&self, program: ServerProgram, build: u32, now: Timestamp) -> bool {
        self.failed
            .get(&(program, build))
            .is_some_and(|at| now.duration_since(*at) < RETRY_AFTER)
    }

    /// The programs the servers' editions run, those Observer installs on this platform.
    async fn programs(&self) -> Vec<ServerProgram> {
        let mut programs = Vec::new();
        let ids: Vec<String> = match self.servers.list(true).await {
            Ok(list) => list.servers.into_iter().map(|server| server.id).collect(),
            Err(error) => {
                warn!(%error, "the build archive cannot list the servers");
                vec![Servers::DEFAULT.to_owned()]
            }
        };
        for id in ids {
            let program = program_of(self.servers.launch_settings(&id).await.ok().flatten().as_ref());
            let measured = !(program == ServerProgram::CfxServer && Platform::host() == Platform::Linux);
            if measured && !programs.contains(&program) {
                programs.push(program);
            }
        }
        programs
    }

    async fn server_folders(&self) -> Vec<PathBuf> {
        let mut folders = Vec::new();
        if let Ok(list) = self.servers.list(true).await {
            for server in list.servers {
                if let Ok(Some(launch)) = self.servers.launch_settings(&server.id).await
                    && !launch.settings.data_path.is_empty()
                {
                    folders.push(PathBuf::from(launch.settings.data_path));
                }
            }
        }
        folders
    }

    async fn read_holdings(&mut self) {
        for program in [ServerProgram::FxServer, ServerProgram::CfxServer] {
            match self.db.read(move |conn| stored::held(conn, program)).await {
                Ok(held) => {
                    self.holdings.insert(program, held);
                }
                Err(error) => warn!(%error, "the build archive cannot read the builds the servers hold"),
            }
        }
    }

    async fn measure_disk(&mut self) {
        let root = self.shared.keeper.root().to_path_buf();
        self.disk = tokio::task::spawn_blocking(move || observer_platform::volume_space(&root))
            .await
            .ok()
            .and_then(Result::ok)
            .map(|space| DiskSpace {
                free: space.available,
                total: space.total,
            });
    }

    fn protections(&self, kept: &Kept) -> Vec<ArchiveProtection> {
        let (in_use, healthy) = self.holdings.get(&kept.program).cloned().unwrap_or_default();
        let leased = self
            .shared
            .leases
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(&(kept.program, kept.build));
        [
            (in_use.contains(&kept.build), ArchiveProtection::InUse),
            (healthy.contains(&kept.build), ArchiveProtection::LastHealthy),
            (kept.pinned, ArchiveProtection::Pinned),
            (!kept.offered, ArchiveProtection::NoLongerOffered),
            (leased, ArchiveProtection::Installing),
        ]
        .into_iter()
        .filter_map(|(holds, protection)| holds.then_some(protection))
        .collect()
    }

    fn kept_list(&self) -> Vec<Kept> {
        self.shared
            .kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn find(&self, program: ServerProgram, build: u32) -> Option<Kept> {
        self.shared
            .kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|kept| kept.program == program && kept.build == build)
            .cloned()
    }

    fn replace(&self, kept: Kept) {
        let mut list = self.shared.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(slot) = list
            .iter_mut()
            .find(|held| held.program == kept.program && held.build == kept.build)
        {
            *slot = kept;
        }
    }

    fn forget(&self, program: ServerProgram, build: u32) {
        self.shared
            .kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|kept| kept.program != program || kept.build != build);
    }

    async fn audit(&self, record: Record) -> Result<(), Error> {
        let now = self.clock.now();
        self.db.write(move |tx| record.write(tx, now)).await?;
        Ok(())
    }

    fn status(&mut self) -> ArchiveStatus {
        let mut kept = self.kept_list();
        kept.sort_by_key(|kept| (kept.program.as_str(), std::cmp::Reverse(kept.build)));
        let builds: Vec<ArchivedBuild> = kept
            .iter()
            .filter(|kept| kept.platform == Platform::host())
            .map(|kept| ArchivedBuild {
                program: kept.program,
                build: kept.build,
                kind: match &kept.content {
                    KeptContent::Archive { archive, .. } => match archive {
                        ArchiveKind::Zip => KeptKind::Zip,
                        ArchiveKind::SevenZip => KeptKind::SevenZip,
                        ArchiveKind::TarXz => KeptKind::TarXz,
                    },
                    KeptContent::Folder => KeptKind::Folder,
                },
                source: match kept.from {
                    KeptFrom::Download { .. } => KeptSource::Cfx,
                    KeptFrom::Import => KeptSource::Import,
                    KeptFrom::Installed => KeptSource::Installed,
                },
                bytes: kept.bytes,
                kept_at: kept.kept_at,
                sha256: kept.sha256().map(str::to_owned),
                pinned: kept.pinned,
                offered: kept.offered,
                end_of_support: kept.end_of_support.map(|at| PolicyDay::At { at }),
                end_of_life: kept.end_of_life.map(|at| PolicyDay::At { at }),
                protected: self.protections(kept),
            })
            .collect();
        let job = self.job.as_mut().map(|job| {
            let live = job.live.lock().unwrap_or_else(PoisonError::into_inner);
            let (step, received, total) = (live.step, live.received, live.total);
            drop(live);
            let (program, build) = job.work.key();
            ArchiveJob {
                kind: job.work.kind(),
                program,
                build,
                step: step.unwrap_or(JobStep::PreCheck),
                started_at: job.started_at,
                download: (total > 0).then(|| job.rate.measure(received, total)),
                queued: 0,
            }
        });
        let queued = u32::try_from(self.queue.len()).unwrap_or(u32::MAX);
        let root = self.shared.keeper.root();
        let named = self.settings.folder.as_deref().map(PathBuf::from);
        ArchiveStatus {
            settings: self.settings.clone(),
            version: self.version,
            folder: Some(root.display().to_string()),
            folder_pending: named.is_some_and(|named| !same(&named, root)),
            bytes: builds.iter().map(|build| build.bytes).sum(),
            builds,
            disk: self.disk,
            job: job.map(|job| ArchiveJob { queued, ..job }),
            last: self.last.clone(),
            check: self.check,
        }
    }

    fn publish(&mut self) {
        let status = self.status();
        self.status.send_replace(status);
    }
}

/// Whether the catalog offers the build now, as an archive the archive can keep.
fn offered(entry: &CatalogBuild) -> bool {
    entry.listed
        && matches!(
            entry.availability,
            Offer::Downloadable { .. } | Offer::Packed { .. }
        )
}

fn size(entry: &CatalogBuild) -> Option<u64> {
    match &entry.availability {
        Offer::Downloadable { size, .. } | Offer::Packed { size, .. } => *size,
        Offer::NoCommit | Offer::NoArchive => None,
    }
}

/// The archive a link downloads, by its file's name.
fn kind_of(url: &reqwest::Url) -> Option<ArchiveKind> {
    let file = url.path_segments()?.next_back()?.to_ascii_lowercase();
    if file == "server.7z" {
        Some(ArchiveKind::SevenZip)
    } else if Path::new(&file)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
    {
        Some(ArchiveKind::Zip)
    } else if file.strip_suffix(".tar.xz").is_some() {
        Some(ArchiveKind::TarXz)
    } else {
        None
    }
}

fn track(live: &Mutex<Live>, progress: &Progress) {
    let mut live = live.lock().unwrap_or_else(PoisonError::into_inner);
    live.step = Some(match progress {
        Progress::Checking => JobStep::PreCheck,
        Progress::Downloading { received, total } => {
            live.received = *received;
            live.total = *total;
            JobStep::Download
        }
        Progress::Verifying => JobStep::Verify,
        Progress::Extracting { .. } => JobStep::Extract,
        Progress::Copying { .. } => JobStep::Copy,
        Progress::Validating => JobStep::Validate,
        Progress::Committing => JobStep::Commit,
    });
}

fn io_error(error: &KeepError) -> Error {
    Error::Io(std::io::Error::other(error.to_string()))
}

/// Each changed setting, before and after.
fn changes(before: &ArchiveSettings, after: &ArchiveSettings) -> Value {
    let (before, after) = (
        serde_json::to_value(before).unwrap_or_default(),
        serde_json::to_value(after).unwrap_or_default(),
    );
    let mut changed = serde_json::Map::new();
    if let (Value::Object(before), Value::Object(after)) = (before, after) {
        for (key, value) in after {
            let old = before.get(&key).cloned().unwrap_or(Value::Null);
            if old != value {
                changed.insert(key, json!({ "from": old, "to": value }));
            }
        }
    }
    Value::Object(changed)
}

/// Whether `folder` lies inside one of `own`, or holds one, by their paths as written: a folder
/// that does not exist yet is compared too.
fn overlaps(folder: &Path, own: &[PathBuf]) -> bool {
    let folder = parts(folder);
    own.iter()
        .map(|path| parts(path))
        .any(|own| !own.is_empty() && (folder.starts_with(&own) || own.starts_with(&folder)))
}

fn same(one: &Path, other: &Path) -> bool {
    parts(one) == parts(other)
}

/// A path's components, resolved as far as it exists, in lower case on Windows, where the file
/// system ignores case.
fn parts(path: &Path) -> Vec<String> {
    let resolved = std::fs::canonicalize(path)
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_path_buf());
    resolved
        .components()
        .filter(|component| !matches!(component, Component::CurDir))
        .map(|component| {
            let text = component.as_os_str().to_string_lossy();
            let text = text.trim_start_matches(r"\\?\");
            if cfg!(windows) {
                text.to_lowercase()
            } else {
                text.to_owned()
            }
        })
        .collect()
}

fn placeholder() -> ArchiveStatus {
    ArchiveStatus {
        settings: ArchiveSettings::default(),
        version: None,
        folder: None,
        folder_pending: false,
        builds: Vec::new(),
        bytes: 0,
        disk: None,
        job: None,
        last: None,
        check: None,
    }
}

#[cfg(test)]
mod tests;
