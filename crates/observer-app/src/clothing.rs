//! The clothing projects as Observer runs them: what the Clothing page reads and changes, the
//! build that starts after every change, and the deployment before the next start of FXServer.
//! The rules that number, check and build a project live in `observer-clothing`; this service
//! decides when they run, keeps the versions, and audits every change.
//!
//! - **One writer.** Every change of any project holds the writer lock, reads the head, and commits
//!   a version: two changes never read the same head, and a batch of edits made over another head
//!   than the one it names is refused.
//! - **Every change is a version.** Undo and Redo move the head between versions; restoring a
//!   version commits it again as a new one. A garment an edit takes out goes to the project's trash.
//! - **Builds run in the background**, the latest head of each project, one at a time. A build the
//!   checks block writes nothing.
//! - **The deployment waits for the next start.** A build is prepared beside the server's resource
//!   while FXServer runs; before the next spawn it is swapped in, the resource it replaces kept
//!   whole. If FXServer then says it could not start it, the previous one goes back before the
//!   start after.

mod drop;
mod files;
mod hook;
mod import;
mod ped;
#[cfg(test)]
mod tests;
mod uploads;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex as SyncMutex, PoisonError};

use jiff::Timestamp;
use observer_clothing::build::{self, Extras};
use observer_clothing::reopen::{self, Assets};
use observer_clothing::resource::ResourceFiles;
use observer_clothing::store::{Record as StoredRecord, Store, StoreError as ClothingStoreError};
use observer_clothing::work::Workers;
use observer_clothing::{edit, exports, places, plan, rules};
use observer_domain::audit::AuditAction;
use observer_domain::clothing::{
    AssetFacts, Budgets, BuildWarning, ClothingOverview, ClothingProjectDelta, ClothingProjectSummary,
    ClothingProjectView, ClothingState, DeployOutcome, Deployment, EditBatch, EditRefusal, Finding,
    FindingCounts, History, Issue, Item, LargestFile, NewProject, PackSummary, Project, ProjectOptions,
    ResourceCandidate, SetAsideReason, Severity, TXD_STORE_MAX_INCREASE, TXD_STORE_POOL, TakeOver, TakenOver,
    TrashEntry, TxdStore, VersionCause, VersionInfo, txd_store_increase_for,
};
use observer_domain::edition::Edition;
use observer_domain::error::{ApiError, ErrorCode};
use serde_json::json;
use tokio::sync::{Mutex, Notify, watch};
use tracing::{info, warn};

use crate::audit::Record;
use crate::{Caller, Clock, Error, OwnPaths, Servers, Supervision};

pub use hook::ClothingHook;
pub use ped::ClipRef;

/// What [`Clothing::new`] works with.
pub struct ClothingSetup {
    pub db: observer_store::Database,
    pub clock: Clock,
    /// The id of the server it works for.
    pub server: String,
    /// Observer's data folder: the projects go to its `clothing`.
    pub data_dir: PathBuf,
    pub servers: Servers,
    pub own_paths: OwnPaths,
    /// FXServer runs as an account of its own, which may change the server folder while Observer
    /// runs as the system: no resource is prepared, put in place or put back there.
    pub fxserver_apart: bool,
}

/// Where a project's build stands, as the builder left it.
#[derive(Debug, Clone, PartialEq)]
enum Build {
    Building {
        version: u32,
        done: u32,
        total: u32,
    },
    Built {
        version: u32,
        at: Timestamp,
        warnings: Vec<BuildWarning>,
        prepared: bool,
    },
    Blocked {
        version: u32,
        errors: u32,
    },
    Failed {
        version: u32,
        at: Timestamp,
    },
}

#[derive(Clone)]
pub struct Clothing {
    inner: Arc<Inner>,
}

struct Inner {
    server: Arc<str>,
    db: observer_store::Database,
    clock: Clock,
    store: Arc<Store>,
    servers: Servers,
    own_paths: OwnPaths,
    fxserver_apart: bool,
    writer: Mutex<()>,
    /// Roll backs asked and waiting for the writer, which the deployment before a spawn waits for.
    rolling_back: AtomicUsize,
    builds: SyncMutex<HashMap<String, Build>>,
    wake: Notify,
    stopping: AtomicBool,
    live: watch::Sender<observer_domain::clothing::ClothingLive>,
    /// The `TxdStore` pool as the cfg last read grows it, and when it was read.
    pool: SyncMutex<Option<(std::time::Instant, Pool)>>,
    /// Where every piece of work off the async threads runs: below FXServer, on a few threads.
    workers: Arc<Workers>,
}

/// How long the work stays on one thread after FXServer reports a hitch.
const HELD_BACK_AFTER_HITCH: std::time::Duration = std::time::Duration::from_secs(30);

fn store_error(error: ClothingStoreError) -> Error {
    match error {
        ClothingStoreError::NoProject(_)
        | ClothingStoreError::NoVersion { .. }
        | ClothingStoreError::BadDigest(_) => ErrorCode::NotFound.into(),
        ClothingStoreError::Io { source, .. } => Error::Io(source),
        ClothingStoreError::Json { path, source } => {
            Error::Io(std::io::Error::other(format!("{}: {source}", path.display())))
        }
    }
}

/// An edit's refusal, as the panel reads it.
fn refused(refusal: &EditRefusal) -> Error {
    ApiError::new(ErrorCode::ClothingEditRefused)
        .with("refusal", serde_json::to_value(refusal).unwrap_or_default())
        .into()
}

fn new_id() -> Result<String, Error> {
    let mut bytes = [0_u8; 12];
    getrandom::fill(&mut bytes).map_err(Error::Random)?;
    Ok(bytes.iter().fold(String::with_capacity(24), |mut id, byte| {
        use std::fmt::Write as _;
        let _ = write!(id, "{byte:02x}");
        id
    }))
}

/// Ids for what an edit makes, from the system's random bytes; a counter if those fail.
fn ids() -> impl FnMut() -> String {
    let mut fallback = 0_u64;
    move || {
        new_id().unwrap_or_else(|_| {
            fallback += 1;
            format!("{fallback:024x}")
        })
    }
}

/// One more of what waits, for as long as it lives.
struct Waiting<'a>(&'a AtomicUsize);

impl<'a> Waiting<'a> {
    fn count(waiting: &'a AtomicUsize) -> Self {
        waiting.fetch_add(1, Ordering::SeqCst);
        Self(waiting)
    }
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Who a version Observer made itself is by: a name no account may take.
const BY_OBSERVER: &str = "observer";

fn count(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

impl Clothing {
    /// The id of the server it works for.
    pub(crate) fn server(&self) -> Arc<str> {
        Arc::clone(&self.inner.server)
    }

    pub fn new(setup: ClothingSetup) -> Result<Self, Error> {
        let store = Store::open(&setup.data_dir.join("clothing")).map_err(store_error)?;
        let workers = Workers::new(store.settings().work_threads);
        Ok(Self {
            inner: Arc::new(Inner {
                server: setup.server.as_str().into(),
                db: setup.db,
                clock: setup.clock,
                store: Arc::new(store),
                servers: setup.servers,
                own_paths: setup.own_paths,
                fxserver_apart: setup.fxserver_apart,
                writer: Mutex::new(()),
                rolling_back: AtomicUsize::new(0),
                builds: SyncMutex::new(HashMap::new()),
                wake: Notify::new(),
                stopping: AtomicBool::new(false),
                live: watch::Sender::new(observer_domain::clothing::ClothingLive::default()),
                pool: SyncMutex::new(None),
                workers,
            }),
        })
        .inspect(Self::publish)
    }

    /// `server.clothing`: each project's head and state, again at each change.
    pub fn live(&self) -> watch::Receiver<observer_domain::clothing::ClothingLive> {
        self.inner.live.subscribe()
    }

    /// Reads every project's head and state again and sends them when they moved.
    fn publish(&self) {
        let builds = self.builds();
        let store = &self.inner.store;
        let projects = store
            .project_ids()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|id| {
                let record = store.record(&id).ok()?;
                let deployments = files::deployments(store, &id);
                Some(observer_domain::clothing::ClothingLiveProject {
                    state: state(&record, builds.get(&id), &deployments),
                    revision: record.head,
                    id,
                })
            })
            .collect();
        self.inner.live.send_if_modified(|live| {
            let moved = live.projects != projects;
            live.projects = projects;
            moved
        });
    }

    /// A change of a project: the builder looks at it, and the panel hears of it.
    fn changed(&self) {
        self.inner.wake.notify_one();
        self.publish();
    }

    /// A build's progress, without reading the projects again.
    fn progressed(&self, id: &str, version: u32, done: u32, total: u32) {
        self.inner.live.send_if_modified(|live| {
            let Some(project) = live.projects.iter_mut().find(|project| project.id == id) else {
                return false;
            };
            let state = ClothingState::Building { version, done, total };
            let percent = |state: &ClothingState| match state {
                ClothingState::Building { done, total, .. } => {
                    Some(u64::from(*done) * 100 / u64::from((*total).max(1)))
                }
                _ => None,
            };
            let moved = percent(&project.state) != percent(&state);
            if moved {
                project.state = state;
            }
            moved
        });
    }

    /// A short read or write the panel waits on.
    async fn blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Store) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        let store = Arc::clone(&self.inner.store);
        tokio::task::spawn_blocking(move || work(&store))
            .await
            .map_err(|error| Error::Io(std::io::Error::other(error.to_string())))?
    }

    /// Work that takes the processor or many files, on the server's workers: below FXServer, on as
    /// many threads as the settings give.
    async fn work<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Store) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        let store = Arc::clone(&self.inner.store);
        let (sent, answer) = tokio::sync::oneshot::channel();
        self.inner.workers.spawn(
            move || work(&store),
            move |result| {
                let _ = sent.send(result);
            },
        )?;
        answer
            .await
            .map_err(|_| Error::Io(std::io::Error::other("the clothing work stopped before it ended")))?
    }

    async fn audit(&self, record: Record) -> Result<(), Error> {
        let now = self.inner.clock.now();
        let record = record.on(&self.server());
        self.inner
            .db
            .write(move |tx| -> Result<(), Error> { Ok(record.write(tx, now)?) })
            .await
    }

    fn builds(&self) -> HashMap<String, Build> {
        self.inner
            .builds
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set_build(&self, id: &str, build: Build) {
        self.inner
            .builds
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id.to_owned(), build);
        self.publish();
    }

    pub async fn overview(&self) -> Result<ClothingOverview, Error> {
        let builds = self.builds();
        let pool = self.pool().await;
        let mut projects = self
            .blocking(move |store| {
                let mut summaries = Vec::new();
                let streamed = streamed(store, pool);
                for id in store.project_ids().map_err(store_error)? {
                    let Ok((record, project)) = store.head(&id) else {
                        continue;
                    };
                    let deployments = files::deployments(store, &id);
                    summaries.push(summary(
                        store,
                        &record,
                        &project,
                        builds.get(&id),
                        &deployments,
                        streamed,
                    ));
                }
                Ok(summaries)
            })
            .await?;
        projects.sort_by(|a, b| (&a.category, &a.resource).cmp(&(&b.category, &b.resource)));
        Ok(ClothingOverview { projects })
    }

    pub async fn view(&self, id: &str) -> Result<ClothingProjectView, Error> {
        let id = id.to_owned();
        let build = self.builds().remove(&id);
        let pool = self.pool().await;
        self.blocking(move |store| {
            let (record, project) = store.head(&id).map_err(store_error)?;
            Ok(view(store, &record, project, build.as_ref(), pool))
        })
        .await
    }

    /// The `TxdStore` pool as the server's cfg grows it: read again at most every few seconds, and
    /// grown by nothing when the cfg cannot be read.
    async fn pool(&self) -> Pool {
        const FRESH: std::time::Duration = std::time::Duration::from_secs(5);
        if let Some((at, pool)) = *self.inner.pool.lock().unwrap_or_else(PoisonError::into_inner)
            && at.elapsed() < FRESH
        {
            return pool;
        }
        let launch = self
            .inner
            .servers
            .launch_settings(&self.server())
            .await
            .ok()
            .flatten();
        let pool = match launch {
            None => Pool::default(),
            Some(launch) => {
                let settings = launch.settings;
                let base = (settings.edition == Edition::FivemLegacy).then_some(TXD_STORE_POOL);
                let increase = tokio::task::spawn_blocking(move || txd_store_increase(&settings))
                    .await
                    .ok()
                    .flatten()
                    .unwrap_or(0);
                Pool { increase, base }
            }
        };
        *self.inner.pool.lock().unwrap_or_else(PoisonError::into_inner) =
            Some((std::time::Instant::now(), pool));
        pool
    }

    /// A new project with no pack yet: the first import or the first pack added makes one.
    pub async fn create(&self, caller: &Caller, request: NewProject) -> Result<ClothingProjectView, Error> {
        if !rules::valid_name(&request.resource) {
            return Err(refused(&EditRefusal::InvalidName {
                value: request.resource,
            }));
        }
        let category = files::clean_category(&request.category).ok_or_else(|| {
            refused(&EditRefusal::InvalidName {
                value: request.category.clone(),
            })
        })?;
        let _writer = self.inner.writer.lock().await;
        self.refuse_taken(&request.resource, &category, None).await?;
        // Its first collection, as Vestium's project is one named after it.
        let first = observer_domain::clothing::Pack {
            id: new_id()?,
            name: request.resource.clone(),
            mode: observer_domain::clothing::PackMode::Addon,
            replace_target: None,
            gen9_locks: Vec::new(),
            auto_split: false,
            kept_suites: Vec::new(),
        };
        let project = Project {
            id: new_id()?,
            resource: request.resource,
            category,
            target: request.target,
            description: String::new(),
            options: ProjectOptions::default(),
            packs: vec![first],
            items: Vec::new(),
            duplicate_exclusions: Vec::new(),
            formats: None,
            rules: observer_domain::clothing::RuleSettings::default(),
        };
        let now = self.inner.clock.now();
        let by = caller.username.clone();
        let stored = project.clone();
        self.blocking(move |store| {
            store
                .create(&stored, now, Some(&by), VersionCause::Created)
                .map_err(store_error)
        })
        .await?;
        self.audit(
            Record::by(caller, AuditAction::ClothingProjectCreated)
                .target(project.resource.clone())
                .details(json!({ "project": project.id, "category": project.category })),
        )
        .await?;
        self.changed();
        self.view(&project.id).await
    }

    /// No two projects build the same resource.
    async fn refuse_taken(&self, resource: &str, category: &str, except: Option<&str>) -> Result<(), Error> {
        let (resource, category, except) = (
            resource.to_owned(),
            category.to_owned(),
            except.map(str::to_owned),
        );
        let taken = self
            .blocking(move |store| {
                for id in store.project_ids().map_err(store_error)? {
                    if Some(&id) == except.as_ref() {
                        continue;
                    }
                    let Ok((_, project)) = store.head(&id) else {
                        continue;
                    };
                    if project.resource == resource && project.category == category {
                        return Ok(true);
                    }
                }
                Ok(false)
            })
            .await?;
        if taken {
            return Err(ApiError::new(ErrorCode::ClothingResourceUnreadable)
                .with("reason", "managed")
                .into());
        }
        Ok(())
    }

    /// The server's data folder, from the launch settings; never one of Observer's own.
    pub(crate) async fn server_folder(&self) -> Result<PathBuf, Error> {
        let server = self.server();
        let launch = self.inner.servers.launch_settings(&server).await?;
        let Some(launch) = launch else {
            return Err(ErrorCode::LaunchNotConfigured.into());
        };
        let folder = PathBuf::from(&launch.settings.data_path);
        let own = self
            .inner
            .own_paths
            .paths()
            .iter()
            .any(|path| folder.starts_with(path) || path.starts_with(&folder) && *path == folder);
        if own {
            return Err(ErrorCode::LaunchNotConfigured.into());
        }
        Ok(folder)
    }

    /// The resources of the server folder that stream clothing of the freemode peds.
    pub async fn candidates(&self) -> Result<Vec<ResourceCandidate>, Error> {
        let server = self.server_folder().await?;
        let managed: BTreeSet<String> = self
            .overview()
            .await?
            .projects
            .into_iter()
            .map(|project| files::joined(&project.category, &project.resource))
            .collect();
        self.blocking(move |_| Ok(files::candidates(&server, &managed)))
            .await
    }

    /// Takes a resource of the server as a project: one pack per collection, every garment at its
    /// place. The resource stays as it is until the project is deployed.
    pub async fn take_over(&self, caller: &Caller, request: TakeOver) -> Result<TakenOver, Error> {
        let server = self.server_folder().await?;
        let (category, resource) = files::split_resource_path(&request.path)
            .ok_or_else(|| ApiError::new(ErrorCode::ClothingResourceUnreadable).with("reason", "noStream"))?;
        let folder = files::resource_folder(&server, &category, &resource);
        let no_stream =
            || Error::from(ApiError::new(ErrorCode::ClothingResourceUnreadable).with("reason", "noStream"));
        let source = self
            .work(move |_| {
                Ok(ResourceFiles::open(&server, &folder)
                    .ok()
                    .filter(|source| source.is_folder("stream")))
            })
            .await?
            .ok_or_else(no_stream)?;
        let _writer = self.inner.writer.lock().await;
        self.refuse_taken(&resource, &category, None).await?;
        let now = self.inner.clock.now();
        let by = caller.username.clone();
        let project_id = new_id()?;
        let named = resource.clone();
        let reopened = self
            .work(move |store| {
                let mut assets = StoreAssets {
                    store,
                    files: HashMap::new(),
                    known: kept_at_once(store, &source),
                };
                let mut next_id = ids();
                let mut reopened = reopen::reopen(
                    &source,
                    &named,
                    ProjectOptions::default(),
                    &mut assets,
                    &mut next_id,
                )
                .map_err(|error| {
                    warn!(%error, "a resource could not be taken over");
                    let reason = match error {
                        reopen::ReopenError::NoStream(_) => "noStream",
                        reopen::ReopenError::NoCollection(_) => "noCollection",
                        reopen::ReopenError::Read { .. } => "unreadable",
                    };
                    Error::from(ApiError::new(ErrorCode::ClothingResourceUnreadable).with("reason", reason))
                })?;
                reopened.project.id = project_id;
                reopened.project.category = category;
                if request.single_pack {
                    observer_clothing::compaction::merge_addon_packs(&mut reopened.project);
                }
                store
                    .create(
                        &reopened.project,
                        now,
                        Some(&by),
                        VersionCause::TakenOver {
                            resource: named.clone(),
                        },
                    )
                    .map_err(store_error)?;
                // What the server holds now is what the first deployment compares with.
                files::remember_deployed(store, &reopened.project.id, &assets.files)?;
                let (mut record, project) = store.head(&reopened.project.id).map_err(store_error)?;
                record.placed = Some(files::joined(&project.category, &project.resource));
                store.save_record(&record).map_err(store_error)?;
                Ok(reopened)
            })
            .await?;
        let garments = reopened
            .project
            .items
            .iter()
            .filter(|item| !item.is_dummy())
            .count();
        self.audit(
            Record::by(caller, AuditAction::ClothingProjectTakenOver)
                .target(reopened.project.resource.clone())
                .details(json!({
                    "project": reopened.project.id,
                    "packs": reopened.project.packs.len(),
                    "garments": garments,
                    "unresolved": reopened.unresolved.len(),
                })),
        )
        .await?;
        self.changed();
        Ok(TakenOver {
            view: self.view(&reopened.project.id).await?,
            unresolved: reopened.unresolved,
        })
    }

    async fn head(&self, id: &str) -> Result<(StoredRecord, Project), Error> {
        let id = id.to_owned();
        self.blocking(move |store| store.head(&id).map_err(store_error))
            .await
    }

    /// Applies a batch of edits over the head it names, as one version.
    pub async fn edit(
        &self,
        caller: &Caller,
        id: &str,
        batch: EditBatch,
    ) -> Result<ClothingProjectView, Error> {
        self.edit_from(caller, id, batch).await.map(|(_, view)| view)
    }

    /// [`Self::edit`], with the project as the head held it, read under the same lock.
    async fn edit_from(
        &self,
        caller: &Caller,
        id: &str,
        batch: EditBatch,
    ) -> Result<(Project, ClothingProjectView), Error> {
        let _writer = self.inner.writer.lock().await;
        let (record, project) = self.head(id).await?;
        if batch.base_revision != record.head {
            return Err(ApiError::new(ErrorCode::ClothingRevisionMoved)
                .with("revision", record.head)
                .into());
        }
        let Some(first) = batch.edits.first() else {
            return Err(refused(&EditRefusal::NoChange));
        };
        let kind = edit::kind(first);
        let mut next_id = ids();
        let mut after = project.clone();
        for change in &batch.edits {
            after = edit::apply(&after, change, &mut next_id).map_err(|refusal| refused(&refusal))?;
        }
        if after.resource != project.resource || after.category != project.category {
            self.refuse_taken(&after.resource, &after.category, Some(id))
                .await?;
        }
        let removed = removed_garments(&project, &after);
        let cause = VersionCause::Edited {
            edit: kind.to_owned(),
            count: count(batch.edits.len()),
        };
        let record = self.commit(caller, after, cause, removed, record.head).await?;
        self.audit(
            Record::by(caller, AuditAction::ClothingProjectEdited)
                .target(project.resource.clone())
                .details(json!({ "project": id, "version": record.head, "edits": batch.edits })),
        )
        .await?;
        Ok((project, self.view(id).await?))
    }

    async fn commit(
        &self,
        caller: &Caller,
        project: Project,
        cause: VersionCause,
        removed: Vec<Item>,
        removed_after: u32,
    ) -> Result<StoredRecord, Error> {
        self.commit_by(Some(caller), project, cause, removed, removed_after)
            .await
    }

    /// A change made by `caller`, or by Observer alone when none.
    async fn commit_by(
        &self,
        caller: Option<&Caller>,
        project: Project,
        cause: VersionCause,
        removed: Vec<Item>,
        removed_after: u32,
    ) -> Result<StoredRecord, Error> {
        let now = self.inner.clock.now();
        let by = caller.map_or_else(|| BY_OBSERVER.to_owned(), |caller| caller.username.clone());
        let record = self
            .blocking(move |store| {
                let trash = removed
                    .into_iter()
                    .map(|item| TrashEntry {
                        id: item.id.clone(),
                        item,
                        removed_after,
                        at: now,
                        by: Some(by.clone()),
                    })
                    .collect();
                store.put_in_trash(&project.id, trash).map_err(store_error)?;
                store.commit(&project, now, Some(&by), cause).map_err(store_error)
            })
            .await?;
        self.changed();
        Ok(record)
    }

    /// [`Self::edit`], answered with what changed of the view.
    pub async fn edit_delta(
        &self,
        caller: &Caller,
        id: &str,
        batch: EditBatch,
    ) -> Result<ClothingProjectDelta, Error> {
        let (before, after) = self.edit_from(caller, id, batch).await?;
        Ok(delta(&before, after))
    }

    /// [`Self::undo`] or [`Self::redo`], answered with what changed of the view.
    pub async fn step_delta(
        &self,
        caller: &Caller,
        id: &str,
        back: bool,
        base: Option<u32>,
    ) -> Result<ClothingProjectDelta, Error> {
        let (before, after) = self.step(caller, id, back, base).await?;
        Ok(delta(&before, after))
    }

    /// Moves the head back; refused when `base` names a head someone else moved since.
    pub async fn undo(
        &self,
        caller: &Caller,
        id: &str,
        base: Option<u32>,
    ) -> Result<ClothingProjectView, Error> {
        self.step(caller, id, true, base).await.map(|(_, view)| view)
    }

    pub async fn redo(
        &self,
        caller: &Caller,
        id: &str,
        base: Option<u32>,
    ) -> Result<ClothingProjectView, Error> {
        self.step(caller, id, false, base).await.map(|(_, view)| view)
    }

    async fn step(
        &self,
        caller: &Caller,
        id: &str,
        back: bool,
        base: Option<u32>,
    ) -> Result<(Project, ClothingProjectView), Error> {
        let _writer = self.inner.writer.lock().await;
        let (record, before) = self.head(id).await?;
        if base.is_some_and(|base| base != record.head) {
            return Err(ApiError::new(ErrorCode::ClothingRevisionMoved)
                .with("revision", record.head)
                .into());
        }
        let project = id.to_owned();
        let moved = self
            .blocking(move |store| {
                if back {
                    store.undo(&project)
                } else {
                    store.redo(&project)
                }
                .map_err(store_error)
            })
            .await?;
        let Some(record) = moved else {
            return Err(refused(&EditRefusal::NoChange));
        };
        let action = if back {
            AuditAction::ClothingEditUndone
        } else {
            AuditAction::ClothingEditRedone
        };
        self.audit(Record::by(caller, action).details(json!({ "project": id, "head": record.head })))
            .await?;
        self.changed();
        Ok((before, self.view(id).await?))
    }

    pub async fn versions(&self, id: &str) -> Result<Vec<VersionInfo>, Error> {
        let id = id.to_owned();
        self.blocking(move |store| store.versions(&id).map_err(store_error))
            .await
    }

    /// The project as `version` holds it.
    pub async fn version(
        &self,
        id: &str,
        version: u32,
    ) -> Result<observer_domain::clothing::VersionView, Error> {
        let id = id.to_owned();
        self.blocking(move |store| {
            let info = store
                .versions(&id)
                .map_err(store_error)?
                .into_iter()
                .find(|info| info.number == version)
                .ok_or(ErrorCode::NotFound)?;
            let project = store.load(&id, version).map_err(store_error)?;
            let placed = places::positions(&project.items, &project.packs);
            let positions = project
                .items
                .iter()
                .map(|item| placed.get(item.id.as_str()).copied())
                .collect();
            Ok(observer_domain::clothing::VersionView {
                info,
                project,
                positions,
            })
        })
        .await
    }

    /// Makes an earlier version the head again, as a new version.
    pub async fn restore_version(
        &self,
        caller: &Caller,
        id: &str,
        version: u32,
    ) -> Result<ClothingProjectView, Error> {
        let _writer = self.inner.writer.lock().await;
        let (record, current) = self.head(id).await?;
        let project_id = id.to_owned();
        let earlier = self
            .blocking(move |store| store.load(&project_id, version).map_err(store_error))
            .await?;
        let removed = removed_garments(&current, &earlier);
        self.commit(
            caller,
            earlier,
            VersionCause::Restored { from: version },
            removed,
            record.head,
        )
        .await?;
        self.audit(
            Record::by(caller, AuditAction::ClothingVersionRestored)
                .details(json!({ "project": id, "version": version })),
        )
        .await?;
        self.view(id).await
    }

    pub async fn trash(&self, id: &str) -> Result<Vec<TrashEntry>, Error> {
        let id = id.to_owned();
        self.blocking(move |store| store.trash(&id).map_err(store_error))
            .await
    }

    /// Puts items of the trash back, each at the end of its slot in its pack, or set aside when its
    /// pack is gone or full.
    pub async fn restore_from_trash(
        &self,
        caller: &Caller,
        id: &str,
        entries: Vec<String>,
    ) -> Result<ClothingProjectView, Error> {
        let _writer = self.inner.writer.lock().await;
        let (record, mut project) = self.head(id).await?;
        let project_id = id.to_owned();
        let wanted: BTreeSet<String> = entries.into_iter().collect();
        let taken = self
            .blocking(move |store| store.take_from_trash(&project_id, &wanted).map_err(store_error))
            .await?;
        if taken.is_empty() {
            return Err(ErrorCode::NotFound.into());
        }
        let restored = count(taken.len());
        let cap = places::slot_cap(project.options.extended_slots);
        for entry in taken {
            let mut item = entry.item;
            let pack = item
                .pack_id
                .as_deref()
                .and_then(|pack| project.packs.iter().find(|candidate| candidate.id == pack));
            let room = pack.is_some_and(|pack| {
                places::free_places(&project.items, pack, item.gender, item.slot, false, cap) > 0
            });
            if !room {
                item.pack_id = None;
                item.set_aside = Some(SetAsideReason::SlotOverflow);
            }
            project.items.retain(|existing| existing.id != item.id);
            project.items.push(item);
        }
        self.commit(
            caller,
            project,
            VersionCause::TakenFromTrash { items: restored },
            Vec::new(),
            record.head,
        )
        .await?;
        self.audit(
            Record::by(caller, AuditAction::ClothingTrashRestored)
                .details(json!({ "project": id, "items": restored })),
        )
        .await?;
        self.view(id).await
    }

    /// The project goes to the trash whole; the server's resource stays as it is.
    pub async fn delete(&self, caller: &Caller, id: &str) -> Result<(), Error> {
        let _writer = self.inner.writer.lock().await;
        let (_, project) = self.head(id).await?;
        let project_id = id.to_owned();
        self.blocking(move |store| store.delete_project(&project_id).map_err(store_error))
            .await?;
        self.inner
            .builds
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
        self.publish();
        self.audit(
            Record::by(caller, AuditAction::ClothingProjectDeleted)
                .target(project.resource)
                .details(json!({ "project": id })),
        )
        .await
    }

    pub async fn deployments(&self, id: &str) -> Result<Vec<Deployment>, Error> {
        let id = id.to_owned();
        self.blocking(move |store| {
            store.record(&id).map_err(store_error)?;
            Ok(files::deployments(store, &id))
        })
        .await
    }

    /// Asks for the resource before the latest deployment to come back at the next start.
    pub async fn roll_back(&self, caller: &Caller, id: &str) -> Result<ClothingProjectView, Error> {
        let _asked = Waiting::count(&self.inner.rolling_back);
        let _writer = self.inner.writer.lock().await;
        let (_, project) = self.head(id).await?;
        let project_id = id.to_owned();
        let now = self.inner.clock.now();
        // Only a resource kept from before can go back.
        let kept = self
            .server_folder()
            .await
            .is_ok_and(|server| observer_clothing::deploy::kept(&files::places(&server, &project)));
        if !kept {
            return Err(ErrorCode::ClothingNothingToRollBack.into());
        }
        self.blocking(move |store| {
            let mut history = files::deployments(store, &project_id);
            let Some(latest) = history.first_mut() else {
                return Err(ErrorCode::ClothingNothingToRollBack.into());
            };
            if !matches!(
                latest.outcome,
                DeployOutcome::Placed | DeployOutcome::Started | DeployOutcome::NotStarted
            ) {
                return Err(ErrorCode::ClothingNothingToRollBack.into());
            }
            latest.outcome = DeployOutcome::RollBackAsked;
            latest.at = now;
            files::save_deployments(store, &project_id, &history)
        })
        .await?;
        self.audit(
            Record::by(caller, AuditAction::ClothingRollBackAsked)
                .target(project.resource)
                .details(json!({ "project": id })),
        )
        .await?;
        self.publish();
        self.view(id).await
    }

    /// Builds the head of every project whose head is not built, one at a time, until Observer
    /// stops.
    pub async fn run_builds(&self) {
        let now = self.inner.clock.now();
        let _ = self
            .work(move |store| {
                keep_built_suites(store, now);
                warm(store);
                Ok(())
            })
            .await;
        self.inner.wake.notify_one();
        let mut swept: Option<std::time::Instant> = None;
        loop {
            tokio::select! {
                () = self.inner.wake.notified() => {}
                () = tokio::time::sleep(std::time::Duration::from_mins(1)) => {}
            }
            if self.inner.stopping.load(Ordering::Relaxed) {
                return;
            }
            self.take_drops().await;
            if swept.is_none_or(|at| at.elapsed() >= std::time::Duration::from_hours(24)) {
                swept = Some(std::time::Instant::now());
                if let Err(error) = self.prune(None).await {
                    warn!(%error, "the clothing store could not be swept");
                }
            }
            let Ok(ids) = self
                .blocking(|store| store.project_ids().map_err(store_error))
                .await
            else {
                continue;
            };
            for id in ids {
                if self.inner.stopping.load(Ordering::Relaxed) {
                    return;
                }
                if let Err(error) = self.build(&id).await {
                    warn!(project = %id, %error, "a clothing build failed");
                }
            }
        }
    }

    /// The garments of every project that every word of `query` matches, up to `limit`.
    pub async fn search(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<observer_domain::clothing::SearchResults, Error> {
        let words = observer_clothing::search::words(query);
        self.blocking(move |store| {
            let mut ids = store.project_ids().map_err(store_error)?;
            ids.sort();
            let mut hits = Vec::new();
            for id in ids {
                let Ok((_, project)) = store.head(&id) else {
                    continue;
                };
                hits.extend(observer_clothing::search::hits(&project, &words));
                if hits.len() > limit {
                    break;
                }
            }
            let truncated = hits.len() > limit;
            hits.truncate(limit);
            Ok(observer_domain::clothing::SearchResults { hits, truncated })
        })
        .await
    }

    /// The project's latest build as a zip, its file name and its length, unless the settings
    /// turned exports off.
    pub async fn export_zip(
        &self,
        caller: &Caller,
        id: &str,
    ) -> Result<(String, tokio::fs::File, u64), Error> {
        let (record, project) = self.head(id).await?;
        let built = match self.builds().get(id) {
            Some(Build::Built { version, .. }) => Some(*version),
            _ => record.deployed,
        };
        let Some(version) = built else {
            return Err(ErrorCode::ClothingNotExportable.into());
        };
        let project_id = id.to_owned();
        let resource = project.resource.clone();
        let path = self
            .work(move |store| {
                if !store.settings().exports {
                    return Err(ErrorCode::ClothingNotExportable.into());
                }
                let folder = files::build_folder(store, &project_id, version)?;
                if !folder.is_dir() {
                    return Err(ErrorCode::ClothingNotExportable.into());
                }
                files::export_zip(store, &project_id, &resource, &folder, version)
            })
            .await?;
        let file = tokio::fs::File::open(&path).await?;
        let length = file.metadata().await?.len();
        self.audit(
            Record::by(caller, AuditAction::ClothingExported)
                .target(project.resource.clone())
                .details(json!({ "project": id, "version": version, "bytes": length })),
        )
        .await?;
        Ok((format!("{}-v{version}.zip", project.resource), file, length))
    }

    /// Checks every file of the store against its digest and looks for the ones garments name;
    /// with `repair`, puts back what a kept build or the server's resource still holds.
    pub async fn check_store(
        &self,
        caller: &Caller,
        repair: bool,
    ) -> Result<observer_domain::clothing::StoreHealth, Error> {
        let _writer = self.inner.writer.lock().await;
        let server = self.server_folder().await.ok();
        let health = self
            .work(move |store| {
                let mut elsewhere = Vec::new();
                if let Some(server) = &server {
                    for id in store.project_ids().map_err(store_error)? {
                        let Ok((_, project)) = store.head(&id) else {
                            continue;
                        };
                        if let Some(manifest) = files::deployed_manifest(store, &id)
                            && let Ok(source) =
                                ResourceFiles::open(server, &files::places(server, &project).resource)
                        {
                            elsewhere.push((source, manifest));
                        }
                    }
                }
                store.check_health(repair, &elsewhere).map_err(store_error)
            })
            .await?;
        self.audit(
            Record::by(caller, AuditAction::ClothingStoreChecked).details(json!({
                "repair": repair,
                "files": health.files,
                "damaged": health.damaged.len(),
                "missing": health.missing.len(),
                "repaired": health.repaired.len(),
            })),
        )
        .await?;
        Ok(health)
    }

    pub async fn settings(&self) -> Result<observer_domain::clothing::ClothingSettings, Error> {
        self.blocking(|store| Ok(store.settings())).await
    }

    pub async fn change_settings(
        &self,
        caller: &Caller,
        settings: observer_domain::clothing::ClothingSettings,
    ) -> Result<observer_domain::clothing::ClothingSettings, Error> {
        let drop_refused =
            || Error::from(ApiError::new(ErrorCode::InvalidClothingSettings).with("field", "dropFolder"));
        if settings.drop_folder.as_ref().is_some_and(|drop| !drop.is_valid()) {
            return Err(drop_refused());
        }
        if !settings.is_valid() {
            return Err(ErrorCode::InvalidClothingSettings.into());
        }
        if let Some(drop) = &settings.drop_folder {
            // Every file of the folder moves once taken: a new watch starts on a folder of its own.
            let moved = self
                .inner
                .store
                .settings()
                .drop_folder
                .is_none_or(|before| before.path != drop.path);
            if moved && let Ok(server) = self.server_folder().await {
                let asked = drop.clone();
                let holds = self
                    .blocking(move |_| Ok(drop::holds_anything(&server, &asked)))
                    .await?;
                if holds {
                    return Err(drop_refused());
                }
            }
            let (_, project) = self
                .head(&drop.project_id)
                .await
                .map_err(|_| Error::from(ErrorCode::InvalidClothingSettings))?;
            if drop
                .pack_id
                .as_ref()
                .is_some_and(|pack| !project.packs.iter().any(|held| held.id == *pack))
            {
                return Err(ErrorCode::InvalidClothingSettings.into());
            }
        }
        let _writer = self.inner.writer.lock().await;
        let saved = settings.clone();
        let before = self
            .blocking(move |store| {
                let before = store.settings();
                store.save_settings(&saved).map_err(store_error)?;
                Ok(before)
            })
            .await?;
        self.inner.workers.set(settings.work_threads);
        if before != settings {
            self.audit(
                Record::by(caller, AuditAction::ClothingSettingsChanged)
                    .details(json!({ "from": before, "to": settings })),
            )
            .await?;
        }
        Ok(settings)
    }

    /// Sweeps the store as the settings say: old versions, old trash, files nothing names.
    pub async fn prune(
        &self,
        caller: Option<&Caller>,
    ) -> Result<observer_domain::clothing::PruneReport, Error> {
        let _writer = self.inner.writer.lock().await;
        let now = self.inner.clock.now();
        let report = self
            .work(move |store| {
                let settings = store.settings();
                let retention = observer_clothing::store::Retention {
                    versions: settings.keep_versions,
                    trash_before: settings.keep_trash_days.map(|days| {
                        now.checked_sub(jiff::SignedDuration::from_hours(i64::from(days) * 24))
                            .unwrap_or(now)
                    }),
                    files_before: std::time::SystemTime::now() - std::time::Duration::from_hours(24),
                };
                store.prune(&retention).map_err(store_error)
            })
            .await?;
        if report != observer_domain::clothing::PruneReport::default() {
            let record = match caller {
                Some(caller) => Record::by(caller, AuditAction::ClothingPruned),
                None => Record::operator(
                    observer_domain::audit::ActorKind::System,
                    AuditAction::ClothingPruned,
                ),
            };
            self.audit(record.details(json!(report))).await?;
        }
        self.publish();
        Ok(report)
    }

    pub fn stop(&self) {
        self.inner.stopping.store(true, Ordering::Relaxed);
        self.changed();
    }

    /// Follows FXServer: once it reports a hitch, a late tick, the work goes on one thread until
    /// it has run on time for [`HELD_BACK_AFTER_HITCH`].
    pub async fn follow_hitches(&self, supervision: Supervision) {
        use observer_fxserver::supervisor::EventKind;
        use tokio::sync::broadcast::error::RecvError;
        let mut events = supervision.supervisor().events();
        loop {
            match events.recv().await {
                Ok(event) if matches!(event.kind, EventKind::Hitch { .. }) => {
                    self.inner.workers.hold_back(HELD_BACK_AFTER_HITCH);
                }
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return,
            }
        }
    }

    /// A build in the audit log, and so in the clothing channel, when the settings ask for it.
    async fn record_build(
        &self,
        resource: &str,
        id: &str,
        version: u32,
        built: &build::Built,
        prepared: bool,
    ) {
        if !self.inner.store.settings().log_builds {
            return;
        }
        let record = Record::operator(
            observer_domain::audit::ActorKind::System,
            AuditAction::ClothingBuilt,
        )
        .target(resource.to_owned())
        .details(json!({
            "project": id,
            "version": version,
            "files": built.files,
            "written": built.written,
            "warnings": built.warnings.len(),
            "prepared": prepared,
        }));
        if let Err(error) = self.audit(record).await {
            warn!(%error, "a clothing build could not be written to the audit log");
        }
    }

    async fn build(&self, id: &str) -> Result<(), Error> {
        let (record, project) = self.head(id).await?;
        let current = self.builds().remove(id);
        let done = matches!(
            current,
            Some(Build::Built { version, .. } | Build::Blocked { version, .. }) if version == record.head
        );
        if done {
            return Ok(());
        }
        let store = Arc::clone(&self.inner.store);
        let issues = rules::check(&project, &|digest| {
            observer_clothing::facts::current(&store, digest)
        });
        if !rules::buildable(&issues) {
            let errors = issues
                .iter()
                .filter(|issue| rules::severity(issue) == Severity::Error)
                .count();
            self.set_build(
                id,
                Build::Blocked {
                    version: record.head,
                    errors: count(errors),
                },
            );
            return Ok(());
        }
        let total = count(project.items.len());
        self.set_build(
            id,
            Build::Building {
                version: record.head,
                done: 0,
                total,
            },
        );
        let version = record.head;
        let deployed = record.deployed;
        let project_id = id.to_owned();
        let now = self.inner.clock.now();
        let builder = self.clone();
        let resource = project.resource.clone();
        let written = self
            .work(move |store| {
                let folder = files::build_folder(store, &project_id, version)?;
                let extras = extras_of(&plan::plan(&project));
                let progress = |done: u32, total: u32| {
                    builder.progressed(&project_id, version, done, total);
                };
                let earlier = files::earlier_build(store, &project_id, version, deployed);
                // Observer's stop ends the build at its next file, rather than wait for it whole.
                let (built, manifest) = build::write(
                    &project,
                    version,
                    store,
                    &extras,
                    &folder,
                    earlier.as_deref(),
                    &builder.inner.stopping,
                    &progress,
                )
                .map_err(|error| Error::Io(std::io::Error::other(error.to_string())))?;
                files::make_thumbnails(store, &project);
                Ok((built, manifest, folder, project))
            })
            .await;
        let result = match written {
            Ok((built, manifest, folder, project)) => {
                let prepared = self.prepare_built(project, version, folder, manifest).await;
                prepared.map(|prepared| (built, prepared))
            }
            Err(error) => Err(error),
        };
        match result {
            Ok((built, prepared)) => {
                self.record_build(&resource, id, version, &built, prepared).await;
                self.set_build(
                    id,
                    Build::Built {
                        version,
                        at: now,
                        warnings: built.warnings,
                        prepared,
                    },
                );
                Ok(())
            }
            Err(error) => {
                self.set_build(id, Build::Failed { version, at: now });
                Err(error)
            }
        }
    }

    /// Prepares a written build beside the server's resource, and drops the builds no longer
    /// wanted. Under the writer lock, which the deployment before a spawn holds: a prepared
    /// folder is never changed while it is swapped in, nor against a deployment it has not read.
    async fn prepare_built(
        &self,
        project: Project,
        version: u32,
        folder: PathBuf,
        manifest: build::Manifest,
    ) -> Result<bool, Error> {
        let _writer = self.inner.writer.lock().await;
        let server = self.server_folder().await.ok();
        // FXServer under an account of its own reads none of Observer's data folder: the build's
        // files are copied, not linked.
        let from_build = if self.inner.fxserver_apart {
            observer_clothing::deploy::FromBuild::Copy
        } else {
            observer_clothing::deploy::FromBuild::Link
        };
        self.work(move |store| {
            let deployed = store.record(&project.id).map_err(store_error)?.deployed;
            files::sweep_builds(store, &project.id, version, deployed);
            // The server holds this version already: the next start has nothing to put in place.
            if deployed == Some(version) {
                return Ok(false);
            }
            Ok(server.as_ref().is_some_and(|server| {
                files::prepare(store, server, &project, version, &folder, &manifest, from_build)
                    .inspect_err(|error| warn!(%error, "a clothing build could not be prepared"))
                    .is_ok()
            }))
        })
        .await
    }

    pub async fn new_upload(&self, caller: &Caller) -> Result<observer_domain::clothing::UploadView, Error> {
        let id = new_id()?;
        let by = caller.username.clone();
        let _ = by;
        let upload_id = id.clone();
        self.blocking(move |store| {
            uploads::Uploads::of(store)
                .create(&upload_id)
                .map_err(uploads::to_error)?;
            Ok(())
        })
        .await?;
        Ok(observer_domain::clothing::UploadView {
            id,
            files: 0,
            bytes: 0,
            archive: 0,
        })
    }

    pub async fn upload_file(
        &self,
        upload: &str,
        path: &str,
        bytes: Vec<u8>,
    ) -> Result<observer_domain::clothing::UploadView, Error> {
        let (upload, path) = (upload.to_owned(), path.to_owned());
        self.blocking(move |store| {
            let held = uploads::Uploads::of(store)
                .add_file(&upload, &path, &bytes)
                .map_err(uploads::to_error)?;
            Ok(uploads::view(&upload, &held))
        })
        .await
    }

    pub async fn upload_part(
        &self,
        upload: &str,
        offset: u64,
        bytes: Vec<u8>,
    ) -> Result<observer_domain::clothing::UploadView, Error> {
        let upload = upload.to_owned();
        self.blocking(move |store| {
            let held = uploads::Uploads::of(store)
                .add_part(&upload, offset, &bytes)
                .map_err(uploads::to_error)?;
            Ok(uploads::view(&upload, &held))
        })
        .await
    }

    pub async fn open_archive(&self, upload: &str) -> Result<observer_domain::clothing::UploadView, Error> {
        let upload = upload.to_owned();
        self.work(move |store| {
            let held = uploads::Uploads::of(store)
                .open_archive(&upload)
                .map_err(uploads::to_error)?;
            Ok(uploads::view(&upload, &held))
        })
        .await
    }
}

/// The garments a change took out of the project, for the trash.
fn removed_garments(before: &Project, after: &Project) -> Vec<Item> {
    let kept: BTreeSet<&str> = after.items.iter().map(|item| item.id.as_str()).collect();
    before
        .items
        .iter()
        .filter(|item| !item.is_dummy() && !kept.contains(item.id.as_str()))
        .cloned()
        .collect()
}

/// The project's files, kept in the store as the take-over reads them, by their path in the
/// resource, with their digest and size.
struct StoreAssets<'a> {
    store: &'a Store,
    files: HashMap<String, (String, u64)>,
    /// The files already kept, by their path in the resource, with their digest and size.
    known: HashMap<String, (String, u64)>,
}

/// A file kept in the store, read once for its digest, its copy and its facts; with its size. A file
/// another hard link leads to from outside the server folder may be any of the host's, which the
/// store would serve and a build copy back into the server folder: it is kept only when the store
/// holds it already, as it does a resource a project deployed.
fn keep(store: &Store, path: &str, source: &ResourceFiles) -> std::io::Result<(String, u64)> {
    let (bytes, linked_outside) = source.read_linked(path)?;
    let digest = observer_clothing::store::digest_of(&bytes);
    if linked_outside && !store.has_blob(&digest) {
        return Err(std::io::Error::other(format!(
            "{path} is linked from outside the server folder"
        )));
    }
    if !store.has_blob(&digest)
        && let Err(error) = store.add_bytes(&bytes)
        && !store.has_blob(&digest)
    {
        return Err(std::io::Error::other(error.to_string()));
    }
    if store.facts(&digest).is_none() {
        let kind = observer_clothing::facts::FileKind::of_name(path);
        let _ = store.put_facts(&digest, &observer_clothing::facts::read(kind, &bytes));
    }
    Ok((digest, u64::try_from(bytes.len()).unwrap_or(u64::MAX)))
}

/// Every file of the resource's `stream/` kept in the store on several threads, by its path; a
/// file that does not read is left to be read again, and refused, where the take-over names it.
fn kept_at_once(store: &Store, source: &ResourceFiles) -> HashMap<String, (String, u64)> {
    let paths = source.files_below("stream").unwrap_or_default();
    let kept = observer_clothing::work::each(&paths, |path| keep(store, path, source).ok());
    paths
        .into_iter()
        .zip(kept)
        .filter_map(|(path, kept)| Some((path, kept?)))
        .collect()
}

impl Assets for StoreAssets<'_> {
    fn add(&mut self, path: &str, source: &ResourceFiles) -> std::io::Result<String> {
        let kept = match self.known.get(path) {
            Some(kept) => kept.clone(),
            None => keep(self.store, path, source)?,
        };
        let digest = kept.0.clone();
        self.files.insert(path.to_owned(), kept);
        Ok(digest)
    }
}

/// Every project's items and facts in memory, and in the snapshots the next start reads, so that
/// the first view after a start does not read them one file at a time.
/// Before a name ending with a digit took `<name>_2` for a pack's further collection, the builds
/// named it `<name>2`. Each such collection a kept build or the deployed resource already holds
/// keeps that name, which players' saved outfits point to: the packs say so in a version of their
/// own, once, before any build of the new form.
fn keep_built_suites(store: &Store, now: Timestamp) {
    let Ok(ids) = store.project_ids() else {
        return;
    };
    for id in ids {
        let Ok((_, mut project)) = store.head(&id) else {
            continue;
        };
        let built = files::built_collections(store, &id);
        let mut kept = 0u32;
        for pack in &mut project.packs {
            let name = pack.name.to_ascii_lowercase();
            if !name.chars().last().is_some_and(|last| last.is_ascii_digit()) {
                continue;
            }
            for number in 2..=99 {
                let bare = format!("{name}{number}");
                if built.contains(&bare)
                    && !pack
                        .kept_suites
                        .iter()
                        .any(|kept| kept.eq_ignore_ascii_case(&bare))
                {
                    pack.kept_suites.push(format!("{}{number}", pack.name));
                    kept += 1;
                }
            }
        }
        if kept > 0 {
            let cause = VersionCause::Edited {
                edit: "keepSuiteNames".to_owned(),
                count: kept,
            };
            match store.commit(&project, now, None, cause) {
                Ok(_) => info!(project = %id, kept, "further collections built under Vestium's name keep it"),
                Err(error) => {
                    warn!(project = %id, %error, "the names of further collections could not be kept");
                }
            }
        }
    }
}

fn warm(store: &Store) {
    let started = std::time::Instant::now();
    let items = store.warm_items().unwrap_or_else(|error| {
        warn!(%error, "the clothing items could not be read ahead");
        0
    });
    let projects: Vec<Project> = store
        .project_ids()
        .unwrap_or_default()
        .iter()
        .filter_map(|id| store.head(id).ok().map(|(_, project)| project))
        .collect();
    let mut read = 0;
    for project in &projects {
        read += store.warm_facts(assets_of(project));
    }
    if read > 0
        && let Err(error) = store.save_facts_snapshot(projects.iter().flat_map(assets_of))
    {
        warn!(%error, "the clothing facts snapshot could not be written");
    }
    info!(
        items,
        facts = read,
        seconds = started.elapsed().as_secs_f32(),
        "clothing items and facts in memory"
    );
}

fn assets_of(project: &Project) -> BTreeSet<&str> {
    let mut assets = BTreeSet::new();
    for item in &project.items {
        assets.extend(item.asset.as_deref());
        assets.extend(item.first_person.as_deref());
        assets.extend(item.physics.as_deref());
        assets.extend(item.alternates.iter().map(String::as_str));
        assets.extend(
            item.textures
                .iter()
                .filter_map(|texture| texture.asset.as_deref()),
        );
    }
    assets
}

/// What a build writes beside the plan's files: the script exposing the garments.
fn extras_of(plan: &plan::BuildPlan) -> Extras {
    let dump: serde_json::Value =
        serde_json::from_str(&observer_clothing::dump::clothes_dump(plan)).unwrap_or_default();
    Extras {
        files: vec![(
            exports::SCRIPT.to_owned(),
            exports::script(plan, &dump).into_bytes(),
        )],
        manifest_lines: exports::manifest_lines(),
    }
}

/// What `view` changed of the view of `before`: the items new or changed, the ones gone, the order
/// when it is not the one before with the new ones last, and the facts of the new files.
fn delta(before: &Project, view: ClothingProjectView) -> ClothingProjectDelta {
    let ClothingProjectView {
        mut project,
        revision,
        positions,
        facts,
        budgets,
        findings,
        state,
        history,
        changed,
    } = view;
    let earlier: HashMap<&str, &Item> = before.items.iter().map(|item| (item.id.as_str(), item)).collect();
    let now: BTreeSet<&str> = project.items.iter().map(|item| item.id.as_str()).collect();
    let removed: Vec<String> = before
        .items
        .iter()
        .filter(|item| !now.contains(item.id.as_str()))
        .map(|item| item.id.clone())
        .collect();
    let expected: Vec<&str> = before
        .items
        .iter()
        .map(|item| item.id.as_str())
        .filter(|id| now.contains(id))
        .chain(
            project
                .items
                .iter()
                .map(|item| item.id.as_str())
                .filter(|id| !earlier.contains_key(id)),
        )
        .collect();
    let order = project
        .items
        .iter()
        .map(|item| item.id.as_str())
        .ne(expected.iter().copied())
        .then(|| project.items.iter().map(|item| item.id.clone()).collect());
    let known = assets_of(before);
    let forgotten = known
        .iter()
        .filter(|digest| !facts.contains_key(**digest))
        .map(|digest| (*digest).to_owned())
        .collect();
    let facts = facts
        .into_iter()
        .filter(|(digest, _)| !known.contains(digest.as_str()))
        .collect();
    let items = std::mem::take(&mut project.items)
        .into_iter()
        .filter(|item| earlier.get(item.id.as_str()) != Some(&item))
        .collect();
    ClothingProjectDelta {
        revision,
        project,
        items,
        removed,
        order,
        positions,
        facts,
        forgotten,
        budgets,
        findings,
        state,
        history,
        changed,
    }
}

/// The game's `TxdStore` pool as the server's cfg grows it.
#[derive(Debug, Clone, Copy, Default)]
struct Pool {
    increase: u32,
    base: Option<u32>,
}

/// What the cfg the server runs adds to the `TxdStore` pool, the files it `exec`s included; none
/// when it cannot be read.
fn txd_store_increase(settings: &observer_domain::launch::LaunchSettings) -> Option<u32> {
    use observer_fxserver::{cfg, server_data};
    let data = PathBuf::from(&settings.data_path);
    let text = cfg::read(&data.join(&settings.cfg_file)).ok()?;
    let resources = server_data::walk(&data);
    let context = cfg::Context {
        panel: None,
        others: Vec::new(),
        edition: settings.edition,
        onesync: settings.onesync,
        probe_ports: false,
        system_resources: None,
        follow_outside: true,
        convars: None,
        arguments: Vec::new(),
    };
    Some(
        cfg::scan(&data, &settings.cfg_file, &text, &resources, &context)
            .pool_increase("TxdStore", TXD_STORE_MAX_INCREASE),
    )
}

/// What every project streams together: texture dictionaries, and bytes when the settings set a
/// budget for them.
#[derive(Debug, Clone, Copy, Default)]
struct Streamed {
    txd_store: TxdStore,
    bytes: Option<u64>,
}

/// The `.ytd` files a project streams: one per texture of each garment it builds.
fn dictionaries(project: &Project) -> impl Iterator<Item = (&Item, &String)> {
    project
        .items
        .iter()
        .filter(|item| !item.is_dummy() && item.set_aside.is_none())
        .flat_map(|item| {
            item.textures
                .iter()
                .filter_map(move |texture| texture.asset.as_ref().map(|asset| (item, asset)))
        })
}

fn streamed(store: &Store, pool: Pool) -> Streamed {
    let weigh = store.settings().stream_budget_mb.is_some();
    let mut total = Streamed {
        txd_store: TxdStore {
            clothing: 0,
            increase: pool.increase,
            base: pool.base,
        },
        bytes: weigh.then_some(0),
    };
    for id in store.project_ids().unwrap_or_default() {
        let Ok((_, project)) = store.head(&id) else {
            continue;
        };
        total.txd_store.clothing += count(dictionaries(&project).count());
        let Some(bytes) = total.bytes.as_mut() else {
            continue;
        };
        for item in project
            .items
            .iter()
            .filter(|item| !item.is_dummy() && item.set_aside.is_none())
        {
            let files = item
                .asset
                .iter()
                .chain(item.first_person.iter())
                .chain(item.alternates.iter())
                .chain(item.physics.iter())
                .chain(item.textures.iter().filter_map(|texture| texture.asset.as_ref()));
            *bytes += files
                .filter_map(|digest| store.blob_path(digest).ok())
                .filter_map(|path| std::fs::metadata(path).ok())
                .map(|metadata| metadata.len())
                .sum::<u64>();
        }
    }
    total
}

/// The budgets of the settings that every project together passes, and the pool the cfg leaves
/// the game when clothing streams more than it adds.
fn over_budget(store: &Store, streamed: Streamed) -> Vec<Issue> {
    let settings = store.settings();
    let txd_store = streamed.txd_store;
    let mut issues = Vec::new();
    if let Some(budget) = settings
        .texture_dictionary_budget
        .filter(|budget| txd_store.clothing > *budget)
    {
        issues.push(Issue::TextureDictionariesOverBudget {
            count: txd_store.clothing,
            budget,
        });
    }
    let megabytes = streamed
        .bytes
        .map(|bytes| u32::try_from(bytes / (1024 * 1024)).unwrap_or(u32::MAX));
    if let (Some(budget), Some(megabytes)) = (settings.stream_budget_mb, megabytes)
        && megabytes > budget
    {
        issues.push(Issue::StreamOverBudget { megabytes, budget });
    }
    if txd_store.clothing > txd_store.increase {
        issues.push(Issue::TxdStorePool {
            dictionaries: txd_store.clothing,
            increase: txd_store.increase,
            suggested: txd_store_increase_for(txd_store.clothing),
        });
    }
    issues
}

fn findings(
    project: &Project,
    facts: &BTreeMap<String, AssetFacts>,
    store: &Store,
    streamed: Streamed,
) -> Vec<Finding> {
    rules::check(project, &|digest| {
        facts
            .get(digest)
            .cloned()
            .or_else(|| observer_clothing::facts::current(store, digest))
    })
    .into_iter()
    .chain(
        over_budget(store, streamed)
            .into_iter()
            .filter(|issue| !rules::left_out(project, issue)),
    )
    .map(|issue| Finding {
        severity: rules::severity(&issue),
        issue,
    })
    .collect()
}

fn finding_counts(findings: &[Finding]) -> FindingCounts {
    let mut counts = FindingCounts::default();
    for finding in findings {
        match finding.severity {
            Severity::Error => counts.errors += 1,
            Severity::Warning => counts.warnings += 1,
            Severity::Message => counts.messages += 1,
        }
    }
    counts
}

fn state(record: &StoredRecord, build: Option<&Build>, deployments: &[Deployment]) -> ClothingState {
    if let Some(latest) = deployments.first() {
        match latest.outcome {
            DeployOutcome::Failed => {
                return ClothingState::InError {
                    version: latest.version,
                    since: latest.at,
                };
            }
            DeployOutcome::RollBackAsked => {
                return ClothingState::RollingBack {
                    version: latest.version,
                    since: latest.at,
                };
            }
            _ => {}
        }
    }
    let ready = match build {
        Some(Build::Built {
            version,
            prepared: true,
            ..
        }) if record.deployed != Some(*version) => Some(*version),
        _ => None,
    };
    match build {
        Some(Build::Building { version, done, total }) => ClothingState::Building {
            version: *version,
            done: *done,
            total: *total,
        },
        Some(Build::Blocked { version, errors }) => ClothingState::HeldByErrors {
            version: *version,
            errors: *errors,
            ready: None,
        },
        Some(Build::Failed { version, at }) => ClothingState::Failed {
            version: *version,
            at: *at,
        },
        Some(Build::Built { version, at, .. }) if ready.is_some() => ClothingState::Ready {
            version: *version,
            built_at: *at,
        },
        _ => match (record.deployed, deployments.first()) {
            (Some(version), Some(latest)) => ClothingState::Deployed {
                version,
                at: latest.at,
            },
            _ => ClothingState::New,
        },
    }
}

fn summary(
    store: &Store,
    record: &StoredRecord,
    project: &Project,
    build: Option<&Build>,
    deployments: &[Deployment],
    streamed: Streamed,
) -> ClothingProjectSummary {
    let garments: Vec<&Item> = project
        .items
        .iter()
        .filter(|item| !item.is_dummy() && item.set_aside.is_none())
        .collect();
    let assets = assets_of(project);
    store.warm_facts(assets.iter().copied());
    let bytes = assets
        .iter()
        .filter_map(|digest| store.facts(digest))
        .map(|facts| facts.size())
        .sum();
    let uses = rules::slot_uses(project);
    let packs = project
        .packs
        .iter()
        .map(|pack| {
            let mine = || {
                garments
                    .iter()
                    .filter(|item| item.pack_id.as_deref() == Some(pack.id.as_str()))
            };
            PackSummary {
                id: pack.id.clone(),
                name: pack.name.clone(),
                mode: pack.mode,
                replace_target: pack.replace_target.clone(),
                male: count(
                    mine()
                        .filter(|item| item.gender == observer_domain::clothing::Gender::Male)
                        .count(),
                ),
                female: count(
                    mine()
                        .filter(|item| item.gender == observer_domain::clothing::Gender::Female)
                        .count(),
                ),
                fullest: uses
                    .iter()
                    .filter(|usage| usage.pack_id == pack.id)
                    .max_by_key(|usage| usage.garments + usage.dummies + usage.locked)
                    .cloned(),
                locks: count(pack.gen9_locks.len()),
            }
        })
        .collect();
    ClothingProjectSummary {
        id: project.id.clone(),
        resource: project.resource.clone(),
        category: project.category.clone(),
        target: project.target,
        frozen: project.options.frozen,
        state: state(record, build, deployments),
        garments: count(garments.len()),
        textures: count(garments.iter().map(|item| item.textures.len()).sum()),
        bytes,
        findings: finding_counts(&findings(project, &BTreeMap::new(), store, streamed)),
        packs,
        gen9: {
            let (covered, garments) = rules::gen9_coverage(project, &|digest| {
                observer_clothing::facts::current(store, digest)
            });
            observer_domain::clothing::Gen9Coverage { covered, garments }
        },
        thumbnails: garments
            .iter()
            .filter_map(|item| item.textures.iter().find_map(|texture| texture.asset.clone()))
            .take(8)
            .collect(),
    }
}

fn budgets(project: &Project, facts: &BTreeMap<String, AssetFacts>, txd_store: TxdStore) -> Budgets {
    let mut texture_dictionaries = 0;
    let mut largest: Option<LargestFile> = None;
    for (item, asset) in dictionaries(project) {
        texture_dictionaries += 1;
        let bytes = facts.get(asset).map_or(0, AssetFacts::size);
        if largest.as_ref().is_none_or(|known| bytes > known.bytes) {
            largest = Some(LargestFile {
                item_id: item.id.clone(),
                asset: asset.clone(),
                bytes,
            });
        }
    }
    Budgets {
        slots: rules::slot_uses(project),
        ymt: rules::ymt_budget(project),
        texture_dictionaries,
        largest_texture_file: largest,
        txd_store,
    }
}

fn view(
    store: &Store,
    record: &StoredRecord,
    project: Project,
    build: Option<&Build>,
    pool: Pool,
) -> ClothingProjectView {
    let deployments = files::deployments(store, &project.id);
    let positions = places::positions(&project.items, &project.packs);
    let positions = project
        .items
        .iter()
        .map(|item| positions.get(item.id.as_str()).copied())
        .collect();
    let assets = assets_of(&project);
    store.warm_facts(assets.iter().copied());
    let facts: BTreeMap<String, AssetFacts> = assets
        .into_iter()
        .filter_map(|digest| {
            observer_clothing::facts::current(store, digest).map(|facts| (digest.to_owned(), facts))
        })
        .collect();
    let changed = match record
        .deployed
        .and_then(|version| store.load(&project.id, version).ok())
    {
        Some(deployed) => {
            let before: HashMap<&str, &Item> = deployed
                .items
                .iter()
                .map(|item| (item.id.as_str(), item))
                .collect();
            project
                .items
                .iter()
                .filter(|item| before.get(item.id.as_str()) != Some(item))
                .map(|item| item.id.clone())
                .collect()
        }
        None => Vec::new(),
    };
    let history = History {
        undo: (!record.undo.is_empty())
            .then(|| store.cause(&project.id, record.head))
            .flatten(),
        redo: record
            .redo
            .last()
            .and_then(|next| store.cause(&project.id, *next)),
    };
    let streamed = streamed(store, pool);
    ClothingProjectView {
        revision: record.head,
        positions,
        budgets: budgets(&project, &facts, streamed.txd_store),
        findings: findings(&project, &facts, store, streamed),
        state: state(record, build, &deployments),
        history,
        changed,
        facts,
        project,
    }
}

impl Clothing {
    /// The project's output formats: its own, or the two every project starts with.
    pub async fn formats(&self, id: &str) -> Result<Vec<observer_domain::clothing::OutputFormat>, Error> {
        let (_, project) = self.head(id).await?;
        Ok(observer_clothing::formats::of(project.formats.as_ref()))
    }

    /// A format rendered against the head, without saving it.
    /// What a compaction or a rebalancing of the props would do to the project as it stands.
    pub async fn plan_packs(
        &self,
        id: &str,
        request: observer_domain::clothing::PacksPlanRequest,
    ) -> Result<observer_domain::clothing::PacksPlan, Error> {
        use observer_clothing::compaction;
        use observer_domain::clothing::{PacksPlan, PacksPlanRequest};
        let (_, project) = self.head(id).await?;
        self.blocking(move |_| {
            let cap = places::slot_cap(project.options.extended_slots);
            Ok(match request {
                PacksPlanRequest::Compact { options } => PacksPlan::Compact {
                    summary: compaction::compact(&project.items, &project.packs, options, cap).1,
                },
                PacksPlanRequest::RebalanceProps => PacksPlan::RebalanceProps {
                    summary: compaction::rebalance_props(&project.items, &project.packs, cap).1,
                },
            })
        })
        .await
    }

    pub async fn preview_format(
        &self,
        id: &str,
        format: observer_domain::clothing::OutputFormat,
    ) -> Result<observer_domain::clothing::FormatPreview, Error> {
        let (_, project) = self.head(id).await?;
        self.blocking(move |_| {
            let context = observer_clothing::formats::context(&plan::plan(&project));
            Ok(match observer_clothing::formats::render(&format, &context) {
                Ok(output) => observer_domain::clothing::FormatPreview {
                    output,
                    valid: true,
                    error: None,
                },
                Err(error) => observer_domain::clothing::FormatPreview {
                    output: String::new(),
                    valid: false,
                    error: Some(observer_domain::clothing::FormatProblem {
                        line: error.line().unwrap_or(0),
                        message: error.to_string(),
                    }),
                },
            })
        })
        .await
    }

    /// A file of the project, by its digest: only one the head names.
    async fn asset_bytes(&self, id: &str, digest: &str) -> Result<Vec<u8>, Error> {
        let (_, project) = self.head(id).await?;
        if !assets_of(&project).contains(digest) {
            return Err(ErrorCode::NotFound.into());
        }
        let digest = digest.to_owned();
        self.blocking(move |store| store.read_blob(&digest).map_err(store_error))
            .await
    }

    /// A file of the project, as stored.
    pub async fn asset_file(&self, id: &str, digest: &str) -> Result<Vec<u8>, Error> {
        self.asset_bytes(id, digest).await
    }

    /// A model of the project as a binary glTF: its high levels, or every level with `all_levels`.
    pub async fn model_glb(&self, id: &str, digest: &str, all_levels: bool) -> Result<Vec<u8>, Error> {
        let bytes = self.asset_bytes(id, digest).await?;
        self.work(move |_| {
            observer_clothing::preview::model_glb(&bytes, all_levels).map_err(|_| {
                ApiError::new(ErrorCode::ClothingResourceUnreadable)
                    .with("reason", "unreadable")
                    .into()
            })
        })
        .await
    }

    /// A texture of the project as PNG, no side past `most` pixels when the file stores such a
    /// level.
    pub async fn texture_png(&self, id: &str, digest: &str, most: u32) -> Result<Vec<u8>, Error> {
        let bytes = self.asset_bytes(id, digest).await?;
        let digest = digest.to_owned();
        self.work(move |store| {
            let thumbnail = most <= observer_clothing::preview::THUMBNAIL;
            if thumbnail && let Some(png) = files::thumbnail(store, &digest) {
                return Ok(png);
            }
            let png = observer_clothing::preview::texture_png(&bytes, most).map_err(|_| {
                Error::from(ApiError::new(ErrorCode::ClothingResourceUnreadable).with("reason", "unreadable"))
            })?;
            if thumbnail {
                files::keep_thumbnail(store, &digest, &png);
            }
            Ok(png)
        })
        .await
    }
}
