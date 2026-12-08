//! The deployment before each spawn of FXServer, and what FXServer then says of the resource.

use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use observer_clothing::build::Manifest;
use observer_clothing::deploy;
use observer_domain::audit::{ActorKind, AuditAction};
use observer_domain::clothing::{DeployOutcome, Deployment};
use observer_domain::resources::{ResourceState, ResourcesStage, ResourcesView};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::watch;
use tracing::warn;

use super::{Clothing, files, store_error};
use crate::audit::Record;
use crate::{Error, Features};
use observer_domain::features::Feature;

/// The build prepared beside the server's resource, as the build left it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct PreparedBuild {
    pub version: u32,
    pub manifest: Manifest,
}

/// How long the deployment before a spawn waits for a change of the projects already under way. A
/// take-over, a check of the store or a change to the models holds them for minutes: past this, the
/// start goes on with the resources as they are, and what is prepared goes in place at the next one.
const WAIT: Duration = Duration::from_secs(15);

/// The clothing service, once it exists, for the work before each spawn.
#[derive(Clone)]
pub struct ClothingHook {
    clothing: Arc<OnceLock<Clothing>>,
    features: Option<Features>,
    wait: Duration,
}

impl Default for ClothingHook {
    fn default() -> Self {
        Self {
            clothing: Arc::default(),
            features: None,
            wait: WAIT,
        }
    }
}

impl std::fmt::Debug for ClothingHook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClothingHook")
            .field("bound", &self.clothing.get().is_some())
            .field("wait", &self.wait)
            .field("switched", &self.features.is_some())
            .finish()
    }
}

impl ClothingHook {
    /// A hook that deploys only while the clothing feature runs.
    pub fn switched(features: Features) -> Self {
        Self {
            features: Some(features),
            ..Self::default()
        }
    }

    #[cfg(test)]
    pub(super) fn waiting(self, wait: Duration) -> Self {
        Self { wait, ..self }
    }

    pub fn bind(&self, clothing: Clothing) {
        let _ = self.clothing.set(clothing);
    }

    /// Puts each project's prepared build in place, or the previous resource back where FXServer
    /// did not start the latest one. The lines go to the console.
    pub async fn before_spawn(&self, server: &Path, generation: u32) -> Vec<String> {
        if self
            .features
            .as_ref()
            .is_some_and(|features| !features.runs(Feature::Clothing))
        {
            return Vec::new();
        }
        let Some(clothing) = self.clothing.get() else {
            return Vec::new();
        };
        match clothing.deploy_all(server, generation, self.wait).await {
            Ok(lines) => lines,
            Err(error) => {
                warn!(%error, "the clothing deployment failed");
                vec![format!("clothing: the deployment failed: {error}")]
            }
        }
    }
}

/// What a deployment did for one project: the console's line, and the audit entry.
type Done = (String, Option<(AuditAction, String, serde_json::Value)>);

/// Puts the previous resource back where FXServer did not start the latest one, or was asked to
/// go back.
fn roll_back_project(
    store: &observer_clothing::store::Store,
    id: &str,
    places: &deploy::Places,
    mut record: observer_clothing::store::Record,
    resource: &str,
    mut history: Vec<Deployment>,
) -> Result<Option<Done>, Error> {
    if let Err(error) = deploy::roll_back(places) {
        warn!(%error, project = %id, "a clothing resource could not go back");
        return Ok(Some((
            format!("clothing: {resource} could not go back to the resource before: {error}"),
            None,
        )));
    }
    let back = history
        .iter()
        .skip(1)
        .find(|old| old.outcome == DeployOutcome::Started)
        .map(|old| old.version);
    if let Some(latest) = history.first_mut() {
        latest.outcome = DeployOutcome::RolledBack;
    }
    record.deployed = back;
    store.save_record(&record).map_err(store_error)?;
    files::save_deployments(store, id, &history)?;
    let line = format!("clothing: {resource} went back to the resource before, which FXServer started");
    Ok(Some((
        line,
        Some((
            AuditAction::ClothingRolledBack,
            resource.to_owned(),
            json!({ "project": id }),
        )),
    )))
}

/// A deployment still waiting to be judged, its start having ended before FXServer listed its
/// resources, is judged by this start, which runs the same files.
fn take_unjudged(
    store: &observer_clothing::store::Store,
    id: &str,
    record: &observer_clothing::store::Record,
    history: &mut [Deployment],
    generation: u32,
) -> Result<(), Error> {
    if let Some(latest) = history.first_mut()
        && latest.outcome == DeployOutcome::Placed
        && record.deployed == Some(latest.version)
        && latest.generation != Some(generation)
    {
        latest.generation = Some(generation);
        files::save_deployments(store, id, history)?;
    }
    Ok(())
}

/// What the console says of a resource put in place, with the files FXServer on Windows will not
/// stream for the length of their path.
fn placed_line(resource: &str, version: u32, places: &deploy::Places, manifest: &Manifest) -> String {
    let line = format!("clothing: {resource} version {version} put in place");
    let (too_long, longest) = deploy::too_long_paths(&places.resource, manifest);
    if !cfg!(windows) || too_long == 0 {
        return line;
    }
    format!(
        "{line}; {too_long} of its {} files lie at a path of {} characters or more (the longest {longest}), which FXServer on Windows leaves out of what it streams without a word: move the server to a shorter folder",
        manifest.files.len(),
        deploy::PATH_TOO_LONG
    )
}

/// Puts one project's prepared build in place, or its previous resource back.
fn deploy_project(
    store: &observer_clothing::store::Store,
    id: &str,
    places: &deploy::Places,
    now: jiff::Timestamp,
    generation: u32,
) -> Result<Option<Done>, Error> {
    let Ok((mut record, project)) = store.head(id) else {
        return Ok(None);
    };
    let mut history = files::deployments(store, id);
    if history.first().is_some_and(|latest| {
        matches!(
            latest.outcome,
            DeployOutcome::Failed | DeployOutcome::RollBackAsked
        )
    }) {
        return roll_back_project(store, id, places, record, &project.resource, history);
    }
    take_unjudged(store, id, &record, &mut history, generation)?;
    let Some(prepared) =
        deploy::read_record(places).and_then(|bytes| serde_json::from_slice::<PreparedBuild>(&bytes).ok())
    else {
        return Ok(None);
    };
    if record.deployed == Some(prepared.version) {
        let _ = deploy::remove_record(places);
        return Ok(None);
    }
    if !deploy::is_prepared(places) {
        // The prepared folder went with its record left: a swap Observer stopped after, before
        // writing it down, or a folder taken away by hand.
        if !deploy::landed(places, &prepared.manifest) {
            let _ = deploy::remove_record(places);
            return Ok(Some((
                format!(
                    "clothing: {} is not put in place: its prepared folder is gone",
                    project.resource
                ),
                None,
            )));
        }
    } else if !files::may_replace(store, &record, &project, places) {
        return Ok(Some((
            format!(
                "clothing: {} is not put in place: resources/{} holds a resource this project did not put there",
                project.resource,
                files::joined(&project.category, &project.resource)
            ),
            None,
        )));
    } else if let Err(error) = deploy::swap(places) {
        return Ok(Some((
            format!(
                "clothing: {} could not be put in place: {error}",
                project.resource
            ),
            None,
        )));
    }
    // The prepared record goes last: a stop before then is written down at the next start.
    files::save_deployed_manifest(store, id, &prepared.manifest)?;
    let deployment = Deployment {
        version: prepared.version,
        at: now,
        outcome: DeployOutcome::Placed,
        generation: Some(generation),
    };
    history.insert(0, deployment);
    files::save_deployments(store, id, &history)?;
    record.deployed = Some(prepared.version);
    record.placed = Some(files::joined(&project.category, &project.resource));
    store.save_record(&record).map_err(store_error)?;
    let _ = deploy::remove_record(places);
    let line = placed_line(&project.resource, prepared.version, places, &prepared.manifest);
    let details = json!({ "project": id, "version": prepared.version, "generation": generation });
    Ok(Some((
        line,
        Some((AuditAction::ClothingDeployed, project.resource, details)),
    )))
}

impl Clothing {
    /// Whether a project's latest deployment must go back before FXServer starts again.
    async fn roll_back_due(&self) -> Result<bool, Error> {
        self.blocking(|store| {
            Ok(store.project_ids().map_err(store_error)?.iter().any(|id| {
                files::deployments(store, id).first().is_some_and(|latest| {
                    matches!(
                        latest.outcome,
                        DeployOutcome::Failed | DeployOutcome::RollBackAsked
                    )
                })
            }))
        })
        .await
    }

    async fn deploy_all(&self, server: &Path, generation: u32, wait: Duration) -> Result<Vec<String>, Error> {
        let _writer = match tokio::time::timeout(wait, self.inner.writer.lock()).await {
            Ok(writer) => writer,
            // A resource FXServer did not start, or one asked back, never starts again: going back
            // waits its turn, behind a roll back still waiting for the writer.
            Err(_) if self.inner.rolling_back.load(Ordering::SeqCst) > 0 || self.roll_back_due().await? => {
                self.inner.writer.lock().await
            }
            Err(_) => {
                warn!("a change of the clothing projects is under way: nothing put in place at this start");
                return Ok(vec![
                    "clothing: nothing put in place at this start, since a change of the projects is under way; what is prepared goes in place at the next start".to_owned(),
                ]);
            }
        };
        let server = server.to_path_buf();
        let own = self.inner.own_paths.clone();
        let now = self.inner.clock.now();
        let done = self
            .blocking(move |store| {
                let mut done = Vec::new();
                for id in store.project_ids().map_err(store_error)? {
                    let Ok((_, project)) = store.head(&id) else {
                        continue;
                    };
                    if files::clean_category(&project.category).as_deref() != Some(project.category.as_str())
                    {
                        let line = format!(
                            "clothing: {} is not put in place: its category is not a folder under resources/",
                            project.resource
                        );
                        done.push((line, None));
                        continue;
                    }
                    let places = files::places(&server, &project);
                    if files::touches_own(&places, &own) {
                        let line = format!(
                            "clothing: {} is not put in place: it would write Observer's own folders",
                            project.resource
                        );
                        done.push((line, None));
                        continue;
                    }
                    done.extend(deploy_project(store, &id, &places, now, generation)?);
                }
                Ok(done)
            })
            .await?;
        self.publish();
        let mut lines = Vec::new();
        for (line, record) in done {
            lines.push(line);
            if let Some((action, target, details)) = record {
                self.audit(
                    Record::operator(ActorKind::System, action)
                        .target(target)
                        .details(details),
                )
                .await?;
            }
        }
        Ok(lines)
    }

    /// Follows the server's resources: once a start lists them, each deployment put in place for
    /// that start learns whether FXServer started its resource.
    pub async fn follow_starts(&self, mut resources: watch::Receiver<ResourcesView>) {
        loop {
            let view = resources.borrow_and_update().clone();
            if view.stage == ResourcesStage::Listed
                && let Err(error) = self.settle(&view).await
            {
                warn!(%error, "the clothing deployments could not be settled");
            }
            if resources.changed().await.is_err() {
                return;
            }
        }
    }

    pub(super) async fn settle(&self, view: &ResourcesView) -> Result<(), Error> {
        let view = view.clone();
        let settled = self
            .blocking(move |store| {
                let mut settled = Vec::new();
                for id in store.project_ids().map_err(store_error)? {
                    let mut history = files::deployments(store, &id);
                    let Some(latest) = history.first_mut() else {
                        continue;
                    };
                    if latest.outcome != DeployOutcome::Placed || latest.generation != Some(view.generation) {
                        continue;
                    }
                    let Ok((_, project)) = store.head(&id) else {
                        continue;
                    };
                    let row = view.resources.iter().find(|row| row.name == project.resource);
                    latest.outcome = match row {
                        Some(row) if row.failed_at.is_some() => DeployOutcome::Failed,
                        Some(row) if row.state == ResourceState::Started => DeployOutcome::Started,
                        Some(row) if row.state == ResourceState::Starting => continue,
                        _ => DeployOutcome::NotStarted,
                    };
                    settled.push((project.resource.clone(), latest.outcome, latest.version));
                    files::save_deployments(store, &id, &history)?;
                }
                Ok(settled)
            })
            .await?;
        for (resource, outcome, version) in settled {
            if outcome == DeployOutcome::Failed {
                self.audit(
                    Record::operator(ActorKind::System, AuditAction::ClothingDeployFailed)
                        .target(resource)
                        .details(json!({ "version": version })),
                )
                .await?;
            }
        }
        self.publish();
        Ok(())
    }
}
