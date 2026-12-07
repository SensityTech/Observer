//! A backup put back into the database from the Backups page. It begins only while FXServer is
//! stopped, with the database's name typed in; it makes a backup of the database as it is first,
//! reads the copy and checks it is the file Observer made, then sends its SQL to the database's
//! client. One at a time and never beside a backup; a start of FXServer waits for it to end. A
//! file beside the work folder says a restore is under way, for the next start of Observer to
//! find one it cut short.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use observer_backups::Failure;
use observer_backups::destination;
use observer_backups::dump::Client;
use observer_backups::restore::{self as engine, Expected};
use observer_domain::audit::{ActorKind, AuditAction, Outcome};
use observer_domain::backups::{
    BackupDestination, BackupError, BackupOutcome, CopyState, DatabaseConnection, DatabaseRestore,
    DatabaseRestoreView, RestoreOutcome, RestorePhase, RestoreRequest, Secret,
};
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::server::ServerState;
use observer_domain::tools::sha256_from_hex;
use observer_store::backups as store;
use serde_json::json;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

use super::{Asker, Backups, blocking};
use crate::audit::Record;
use crate::{Caller, Error};

/// The restore under way: how to stop it, and how far it got.
pub(super) struct Restoring {
    cancel: CancellationToken,
    fetched: Arc<AtomicU64>,
    restored: Arc<AtomicU64>,
    cancelled_by: Option<String>,
}

/// What a restore reads and writes, settled before it is taken on.
struct Plan {
    caller: Caller,
    run: i64,
    connection: DatabaseConnection,
    client: Client,
    destination: BackupDestination,
    secret: Option<Secret>,
    location: String,
    expected: Expected,
    fetched: Arc<AtomicU64>,
    restored: Arc<AtomicU64>,
}

fn under_way(restore: Option<&DatabaseRestore>) -> bool {
    restore.is_some_and(|restore| restore.outcome.is_none())
}

fn unavailable(failure: &Failure) -> Error {
    ApiError::new(ErrorCode::RestoreUnavailable)
        .with("error", failure.error.as_str())
        .into()
}

impl Backups {
    pub(super) fn restore_under_way(&self) -> bool {
        under_way(self.inner.restore.borrow().as_ref())
    }

    /// The restore under way, with how far it got, or else the latest that ended.
    pub fn restore_view(&self) -> DatabaseRestoreView {
        let mut restore = self.inner.restore.borrow().clone();
        if let Some(restore) = restore.as_mut().filter(|restore| restore.outcome.is_none())
            && let Ok(slot) = self.inner.restoring.lock()
            && let Some(restoring) = slot.as_ref()
        {
            restore.fetched_bytes = restoring.fetched.load(Ordering::Relaxed);
            restore.restored_bytes = restoring.restored.load(Ordering::Relaxed);
        }
        DatabaseRestoreView { restore }
    }

    /// Takes on a restore of a stored copy into the database the settings name, and answers once
    /// it began: every check that can refuse it is made before.
    pub async fn restore(
        &self,
        caller: &Caller,
        request: RestoreRequest,
    ) -> Result<DatabaseRestoreView, Error> {
        // The runs' slot is held while the restore is decided, so that no backup begins meanwhile.
        let slot = self.inner.running.lock().await;
        if self.restore_under_way() {
            return Err(ErrorCode::RestoreRunning.into());
        }
        if slot.is_some() {
            return Err(ErrorCode::BackupRunning.into());
        }
        if self.inner.stop.is_cancelled() || self.inner.stopping.load(Ordering::Relaxed) {
            return Err(ErrorCode::ShuttingDown.into());
        }
        self.require_stopped()?;
        let (plan, restore) = self.plan(caller, request).await?;
        write_marker(self.inner.marker.clone(), &restore).await?;
        let now = restore.started_at;
        let record = Record::by(caller, AuditAction::BackupRestoreStarted)
            .target(plan.run.to_string())
            .details(json!({
                "copy": restore.copy,
                "destination": restore.destination,
                "database": restore.database,
            }));
        let written = self
            .inner
            .db
            .write(move |tx| record.write(tx, now).map_err(Error::from))
            .await;
        if let Err(error) = written {
            remove_marker(self.inner.marker.clone()).await;
            return Err(error);
        }
        let cancel = self.inner.stop.child_token();
        *self
            .inner
            .restoring
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Restoring {
            cancel: cancel.clone(),
            fetched: Arc::clone(&plan.fetched),
            restored: Arc::clone(&plan.restored),
            cancelled_by: None,
        });
        info!(run = plan.run, copy = restore.copy, database = %restore.database, "a restore of the database began");
        self.inner.restore.send_replace(Some(restore));
        drop(slot);
        let backups = self.clone();
        self.inner.tasks.spawn(backups.restore_job(plan, cancel));
        Ok(self.restore_view())
    }

    /// What a restore of the copy would read and write, refused for anything it lacks.
    async fn plan(&self, caller: &Caller, request: RestoreRequest) -> Result<(Plan, DatabaseRestore), Error> {
        let id = request.copy;
        let server = self.server();
        let copy = self
            .inner
            .db
            .read(move |conn| store::copy(conn, &server, id))
            .await?
            .ok_or(ErrorCode::NotFound)?;
        if copy.state != CopyState::Stored {
            return Err(ErrorCode::BackupCopyUnavailable.into());
        }
        let run = self.run(copy.run).await?;
        let expected = match (
            run.file_bytes,
            run.file_sha256.as_deref().and_then(sha256_from_hex),
        ) {
            (Some(bytes), Some(sha256)) => Expected { bytes, sha256 },
            _ => return Err(ErrorCode::BackupCopyUnavailable.into()),
        };
        let (settings, _) = self.stored_settings().await?;
        let server = self.server();
        let (password, enabled) = self
            .inner
            .db
            .read(move |conn| -> Result<_, Error> {
                let enabled = store::destinations(conn, &server)?
                    .iter()
                    .filter(|destination| destination.enabled)
                    .count();
                Ok((store::password(conn, &server)?, enabled))
            })
            .await?;
        let connection = self
            .connection(&settings, password, None)
            .await?
            .map_err(|failure| unavailable(&failure))?;
        let client = self
            .client(&settings)
            .await
            .map_err(|failure| unavailable(&failure))?;
        if client.shell.is_none() {
            return Err(unavailable(&Failure::new(BackupError::ClientMissing)));
        }
        if request.confirm != connection.database {
            return Err(ErrorCode::RestoreNotConfirmed.into());
        }
        // The backup of the database as it is needs somewhere to go.
        if enabled == 0 {
            return Err(ErrorCode::BackupNotConfigured.into());
        }
        let (destination, secret) = self.destination_with_secret(copy.destination_id).await?;
        let restore = DatabaseRestore {
            run: run.id,
            backed_up_at: run.started_at,
            copy: copy.id,
            destination: destination.name.clone(),
            database: connection.database.clone(),
            by: caller.username.clone(),
            started_at: self.inner.clock.now(),
            phase: RestorePhase::SafetyBackup,
            safety_run: None,
            fetched_bytes: 0,
            file_bytes: Some(expected.bytes),
            restored_bytes: 0,
            sql_bytes: run.sql_bytes,
            finished_at: None,
            outcome: None,
            error: None,
            error_detail: None,
        };
        let plan = Plan {
            caller: caller.clone(),
            run: run.id,
            connection,
            client,
            location: copy.location,
            destination,
            secret,
            expected,
            fetched: Arc::default(),
            restored: Arc::default(),
        };
        Ok((plan, restore))
    }

    /// Cancels the restore under way. Once it writes, the database keeps what it took so far.
    pub fn cancel_restore(&self, caller: &Caller) -> Result<(), Error> {
        let mut slot = self
            .inner
            .restoring
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(restoring) = slot.as_mut() else {
            return Err(ErrorCode::NotFound.into());
        };
        restoring.cancelled_by = Some(caller.username.clone());
        restoring.cancel.cancel();
        Ok(())
    }

    /// Tells the restore under way to end, and refuses any other, as Observer begins to stop: a
    /// start of FXServer waiting for it would hold the stop.
    pub fn stopping(&self) {
        self.inner.stopping.store(true, Ordering::Relaxed);
        if let Some(restoring) = self
            .inner
            .restoring
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
        {
            restoring.cancel.cancel();
        }
    }

    /// Waits for the restore under way to end, if there is one, and says so for the console.
    pub async fn restore_ended(&self) -> Option<String> {
        let mut restore = self.inner.restore.subscribe();
        if !under_way(restore.borrow_and_update().as_ref()) {
            return None;
        }
        let began = Instant::now();
        let ended = restore
            .wait_for(|restore| !under_way(restore.as_ref()))
            .await
            .ok()?
            .clone()?;
        let outcome = ended.outcome.map_or("ended", RestoreOutcome::as_str);
        Some(format!(
            "FXServer waited {}s for the restore of {} to end ({outcome}) before starting.",
            began.elapsed().as_secs(),
            ended.database,
        ))
    }

    fn require_stopped(&self) -> Result<(), Error> {
        let stopped = self.inner.status.as_ref().is_none_or(|status| {
            matches!(
                status.borrow().state,
                ServerState::Stopped | ServerState::CrashLoop
            )
        });
        if stopped {
            Ok(())
        } else {
            Err(ErrorCode::RestoreNeedsStop.into())
        }
    }

    /// Runs the restore and records how it ended, even when its steps panic.
    async fn restore_job(self, plan: Plan, cancel: CancellationToken) {
        let caller = plan.caller.clone();
        let backups = self.clone();
        let steps = tokio::spawn(async move { backups.restore_steps(&plan, &cancel).await });
        let ended = steps.await.unwrap_or_else(|error| {
            Err(Failure::with(
                BackupError::Io,
                format!("the restore stopped unexpectedly: {error}"),
            ))
        });
        if let Err(error) = self.finish_restore(&caller, ended).await {
            warn!(%error, "the end of a restore could not be recorded");
        }
    }

    async fn restore_steps(&self, plan: &Plan, cancel: &CancellationToken) -> Result<(), Failure> {
        self.safety_backup(plan, cancel).await?;
        self.restore_phase(RestorePhase::Fetching).await;
        let file = self.inner.work.join(format!("restore-{}.sql.gz", plan.run));
        let (reader, _) =
            destination::open(&plan.destination.target, plan.secret.as_ref(), &plan.location).await?;
        engine::fetch(reader, &file, plan.expected, &plan.fetched, cancel).await?;
        if cancel.is_cancelled() {
            remove_file(file).await;
            return Err(Failure::new(BackupError::Cancelled));
        }
        self.restore_phase(RestorePhase::Restoring).await;
        let restored = engine::restore(engine::RestoreRequest {
            client: &plan.client,
            connection: &plan.connection,
            work: &self.inner.work,
            name: &format!("restore-{}", plan.run),
            file: &file,
            progress: Arc::clone(&plan.restored),
            cancel: cancel.clone(),
        })
        .await;
        remove_file(file).await;
        restored
    }

    /// The backup of the database as it is, which must reach a destination before anything else.
    async fn safety_backup(&self, plan: &Plan, cancel: &CancellationToken) -> Result<(), Failure> {
        let running = self
            .begin(Asker::BeforeRestore(plan.caller.clone()), None)
            .await
            .map_err(|error| Failure::with(BackupError::SafetyBackupFailed, error.to_string()))?;
        self.advance(|restore| restore.safety_run = Some(running.run))
            .await;
        let mut ended = running.ended.clone();
        let cancelled = tokio::select! {
            _ = ended.wait_for(|ended| *ended) => false,
            () = cancel.cancelled() => true,
        };
        if cancelled {
            running.cancel.cancel();
            let _ = ended.wait_for(|ended| *ended).await;
            return Err(Failure::new(BackupError::Cancelled));
        }
        let run = self
            .run(running.run)
            .await
            .map_err(|error| Failure::with(BackupError::SafetyBackupFailed, error.to_string()))?;
        if let Some(BackupOutcome::Succeeded | BackupOutcome::Partial) = run.outcome {
            Ok(())
        } else {
            let said = run.error.map_or_else(String::new, |error| {
                format!(
                    "{}{}",
                    error.as_str(),
                    run.error_detail
                        .map(|detail| format!(": {detail}"))
                        .unwrap_or_default()
                )
            });
            Err(Failure::with(BackupError::SafetyBackupFailed, said))
        }
    }

    async fn restore_phase(&self, phase: RestorePhase) {
        self.advance(|restore| restore.phase = phase).await;
    }

    /// Changes the restore under way: the marker first, then what the page and a waiting start see.
    async fn advance(&self, change: impl Fn(&mut DatabaseRestore)) {
        let changed = self.inner.restore.borrow().clone().map(|mut restore| {
            change(&mut restore);
            restore
        });
        if let Some(restore) = &changed
            && let Err(error) = write_marker(self.inner.marker.clone(), restore).await
        {
            warn!(%error, "the file that says a restore is under way could not be written");
        }
        self.inner.restore.send_modify(|restore| {
            if let Some(restore) = restore {
                change(restore);
            }
        });
    }

    async fn finish_restore(&self, caller: &Caller, ended: Result<(), Failure>) -> Result<(), Error> {
        let now = self.inner.clock.now();
        let restoring = self
            .inner
            .restoring
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        let (outcome, failure) = match ended {
            Ok(()) => (RestoreOutcome::Succeeded, None),
            Err(failure) if failure.error == BackupError::Cancelled => {
                (RestoreOutcome::Cancelled, Some(failure))
            }
            Err(failure) => (RestoreOutcome::Failed, Some(failure)),
        };
        let Some(mut finished) = self.inner.restore.borrow().clone() else {
            return Ok(());
        };
        if let Some(restoring) = &restoring {
            finished.fetched_bytes = restoring.fetched.load(Ordering::Relaxed);
            finished.restored_bytes = restoring.restored.load(Ordering::Relaxed);
        }
        finished.finished_at = Some(now);
        finished.outcome = Some(outcome);
        finished.error = failure.as_ref().map(|failure| failure.error);
        finished.error_detail = failure.as_ref().and_then(|failure| failure.detail.clone());
        remove_marker(self.inner.marker.clone()).await;
        if outcome == RestoreOutcome::Succeeded {
            info!(run = finished.run, database = %finished.database, "the database was restored");
        } else {
            warn!(
                run = finished.run,
                outcome = outcome.as_str(),
                error = ?finished.error,
                "a restore of the database did not succeed"
            );
        }
        let mut details = json!({
            "outcome": outcome.as_str(),
            "database": finished.database,
            "safetyRun": finished.safety_run,
            "leftPartial": finished.left_partial(),
        });
        if let Some(error) = finished.error {
            details["error"] = json!(error.as_str());
        }
        if let Some(by) = restoring.and_then(|restoring| restoring.cancelled_by) {
            details["cancelledBy"] = json!(by);
        }
        let record = Record::by(caller, AuditAction::BackupRestoreFinished)
            .target(finished.run.to_string())
            .outcome(if outcome == RestoreOutcome::Succeeded {
                Outcome::Success
            } else {
                Outcome::Failure
            })
            .details(details);
        let recorded = self
            .inner
            .db
            .write(move |tx| record.write(tx, now).map_err(Error::from))
            .await;
        // Last, so that whoever waits for the end finds it recorded.
        self.inner.restore.send_replace(Some(finished));
        recorded
    }

    /// Ends, as interrupted, a restore the previous run of Observer left under way.
    pub(super) async fn recover_restore(&self) -> Result<(), Error> {
        let marker = self.inner.marker.clone();
        let read = blocking(move || std::fs::read(marker)).await?;
        let bytes = match read {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.into()),
        };
        let Ok(mut restore) = serde_json::from_slice::<DatabaseRestore>(&bytes) else {
            warn!("the file of a restore cut short does not read; it is set aside");
            remove_marker(self.inner.marker.clone()).await;
            return Ok(());
        };
        let now = self.inner.clock.now();
        restore.finished_at = Some(now);
        restore.outcome = Some(RestoreOutcome::Interrupted);
        restore.error = Some(BackupError::Interrupted);
        warn!(run = restore.run, database = %restore.database, phase = ?restore.phase, "Observer stopped during a restore of the database");
        let record = Record::operator(ActorKind::System, AuditAction::BackupRestoreFinished)
            .on(&self.inner.server)
            .target(restore.run.to_string())
            .outcome(Outcome::Failure)
            .details(json!({
                "outcome": RestoreOutcome::Interrupted.as_str(),
                "database": restore.database,
                "safetyRun": restore.safety_run,
                "leftPartial": restore.left_partial(),
                "error": BackupError::Interrupted.as_str(),
                "by": restore.by,
            }));
        self.inner
            .db
            .write(move |tx| record.write(tx, now).map_err(Error::from))
            .await?;
        self.inner.restore.send_replace(Some(restore));
        remove_marker(self.inner.marker.clone()).await;
        Ok(())
    }
}

/// Writes the marker whole, through a temporary file renamed over it.
async fn write_marker(marker: std::path::PathBuf, restore: &DatabaseRestore) -> Result<(), Error> {
    let text = serde_json::to_vec(restore).map_err(io::Error::other)?;
    blocking(move || {
        let partial = marker.with_extension("json.partial");
        std::fs::write(&partial, text)?;
        std::fs::rename(&partial, &marker)
    })
    .await??;
    Ok(())
}

async fn remove_marker(marker: std::path::PathBuf) {
    remove_file(marker).await;
}

async fn remove_file(path: std::path::PathBuf) {
    if let Err(error) = tokio::fs::remove_file(&path).await
        && error.kind() != io::ErrorKind::NotFound
    {
        warn!(path = %path.display(), %error, "a restore's file could not be removed");
    }
}
