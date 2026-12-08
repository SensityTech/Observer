//! The texture optimiser as Observer runs it. The owner picks heavy files from FXServer's warnings
//! and a longest side; the plan is a report run of its own, which FXServer may run beside, and
//! builds each file to weigh it. The owner stages it, and before the next start that is not a crash
//! recovery the files it writes are planned again, without building them, since that work has a
//! time limit: the plan is written through the tools' journal if it is still the one staged, and
//! dropped once read either way. An undo puts the originals back, with FXServer stopped. Only on
//! FiveM for GTA V Legacy: the texture layout of Enhanced is not measured yet, so a plan there is
//! refused.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use observer_domain::audit::AuditAction;
use observer_domain::edition::Edition;
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::tools::{
    MAX_TEXTURE_FILES, TEXTURE_SIDES, TextureAsked, TexturePlanRequest, TextureReport, ToolKind, ToolRun,
    ToolRunMode, ToolRunOutcome, ToolUndoRequest, ToolView, ToolsView,
};
use observer_fxserver::cfg::Scan;
use observer_fxserver::pre_launch::PreLaunchRequest;
use observer_fxserver::supervisor::Cause;
use observer_store::StoreError;
use observer_store::tools::{self as stored, ToolChangeRow};
use observer_tools::edit::{Edit, plan_digest};
use observer_tools::fix::{self, Backups, Journal as _, Outcome, Selection, ServerFolder};
use observer_tools::resources::{self, ServerIndex};
use observer_tools::textures::{self, Gain};
use serde_json::json;

use super::journal::StoreJournal;
use super::work::{Finished, Prepared, Target, count, written};
use super::{Asker, CLOSED_KEPT, CLOSED_LISTED, Tools, blocking, detached, not_available};
use crate::{Caller, Error};

const TEXTURES: ToolKind = ToolKind::HeavyTextures;
/// The longest resource or file name a plan takes.
const MAX_NAME: usize = 255;

/// What the start's work hands the texture optimiser, taken before the archetypes' work uses the
/// request.
pub(super) struct TexturesAtStart {
    folder: PathBuf,
    edition: Edition,
    scan: Scan,
    system_resources: PathBuf,
    /// The start recovers from a crash: the staged plan waits for the next one.
    recovery: bool,
    cancel: Arc<AtomicBool>,
}

impl TexturesAtStart {
    pub(super) fn of(request: &PreLaunchRequest) -> Self {
        Self {
            folder: PathBuf::from(&request.launch.settings.data_path),
            edition: request.launch.settings.edition,
            scan: request.scan.clone(),
            system_resources: request.layout.system_resources(),
            recovery: request.cause == Cause::Recovery,
            cancel: Arc::clone(&request.cancel),
        }
    }
}

/// What a texture run does on its blocking thread.
enum Work {
    /// Plans the files asked for a longest side.
    Plan(Vec<TextureAsked>, u32),
    /// Plans again the files the report writes, and writes the plan if it is still the one
    /// confirmed.
    Fix(TextureReport, [u8; 32]),
    Undo(Selection),
}

impl Tools {
    /// The texture optimiser's part of the Tools page.
    pub(super) async fn textures_view(&self) -> Result<ToolView, Error> {
        let since = self.inner.clock.now() - CLOSED_KEPT;
        let server = self.server();
        let (settings, version, last_run, last_report, changes, staged) = self
            .inner
            .db
            .read(move |conn| -> Result<_, StoreError> {
                let (settings, version) = stored::settings(conn, &server, TEXTURES)?;
                let staged = stored::staged(conn, &server, TEXTURES)?;
                let last_run = match stored::runs(conn, &server, TEXTURES, 1)?.first() {
                    Some(latest) => stored::run(conn, latest.id)?,
                    None => None,
                };
                let last_report = stored::last_report(conn, &server, TEXTURES)?
                    .filter(|report| last_run.as_ref().is_none_or(|last| last.id != report.id));
                let changes = stored::changes(conn, &server, TEXTURES, since, CLOSED_LISTED)?;
                Ok((settings, version, last_run, last_report, changes, staged))
            })
            .await?;
        let backup_bytes = self.backup_bytes(&changes).await?;
        let (elsewhere, unreachable) = self.reach(&changes.open).await?;
        Ok(ToolView {
            tool: TEXTURES,
            settings,
            version,
            last_run,
            last_report,
            open: changes.open.iter().map(ToolChangeRow::view).collect(),
            elsewhere,
            unreachable,
            closed: changes.closed.iter().map(ToolChangeRow::view).collect(),
            backup_bytes,
            staged,
        })
    }

    /// Plans the heavy files the owner picked for a longest side, and records the report. Writes
    /// nothing; FXServer may run. Refused on FiveM for GTA V Enhanced and on RedM.
    pub async fn plan_textures(
        &self,
        caller: &Caller,
        request: TexturePlanRequest,
    ) -> Result<ToolRun, Error> {
        check_request(&request)?;
        let tools = self.clone();
        let asker = Asker::Owner(Box::new(caller.clone()));
        detached(async move {
            let target = tools.launch_target().await?;
            refuse_enhanced(target.edition())?;
            let prepared = tools.prepare(target.clone()).await?;
            if !prepared.supported() {
                return Err(not_available());
            }
            let run = tools.insert_run_of(TEXTURES, &asker, ToolRunMode::Report).await?;
            let work = Work::Plan(request.files, request.max_side);
            let finished = tools
                .run_textures(&target, prepared, run, Arc::default(), work)
                .await?;
            Ok(tools.finish_of(TEXTURES, run, &asker, finished).await?.run)
        })
        .await
    }

    /// Keeps the latest texture plan for the next start, as [`Tools::stage`] keeps a fix.
    pub async fn stage_textures(&self, caller: &Caller, plan: &str) -> Result<ToolsView, Error> {
        self.stage_of(TEXTURES, caller, plan).await
    }

    pub async fn unstage_textures(&self, caller: &Caller) -> Result<ToolsView, Error> {
        self.unstage_of(TEXTURES, caller).await
    }

    /// Puts back the originals the owner names, with FXServer stopped.
    pub async fn undo_textures(&self, caller: &Caller, request: ToolUndoRequest) -> Result<ToolRun, Error> {
        let tools = self.clone();
        let asker = Asker::Owner(Box::new(caller.clone()));
        detached(async move {
            let _writer = Arc::clone(&tools.inner.writer).lock_owned().await;
            tools.require_stopped()?;
            let target = tools.undo_target_of(TEXTURES, &request.scope).await?;
            let prepared = tools.prepare(target.clone()).await?;
            let selection = tools
                .selection_of(TEXTURES, &prepared.folder, request.scope)
                .await?;
            let run = tools.insert_run_of(TEXTURES, &asker, ToolRunMode::Undo).await?;
            let gate = tools.inner.gate.exclusive().await;
            let cancel = Arc::clone(&tools.inner.stopping);
            let finished = tools
                .run_textures(&target, prepared, run, cancel, Work::Undo(selection))
                .await?;
            drop(gate);
            Ok(tools.finish_of(TEXTURES, run, &asker, finished).await?.run)
        })
        .await
    }

    /// The texture optimiser's work before a start: the plan staged, written if planning the same
    /// files again gives the same plan, then dropped. A crash recovery leaves it staged. At most
    /// one line for the console.
    pub(super) async fn textures_before_start(&self, start: TexturesAtStart) -> Result<Vec<String>, Error> {
        if start.recovery {
            return Ok(Vec::new());
        }
        // Awaited whatever the cancel flag says: FXServer must not start while another run writes.
        let _writer = Arc::clone(&self.inner.writer).lock_owned().await;
        let server = self.server();
        let (staged, report) = self
            .inner
            .db
            .read(move |conn| -> Result<_, StoreError> {
                Ok((
                    stored::staged(conn, &server, TEXTURES)?,
                    stored::last_report(conn, &server, TEXTURES)?,
                ))
            })
            .await?;
        let Some(staged) = staged else {
            return Ok(Vec::new());
        };
        let confirmed = observer_domain::tools::sha256_from_hex(&staged.plan);
        let planned = report
            .filter(|run| run.plan.as_deref() == Some(staged.plan.as_str()))
            .and_then(|run| run.textures);
        let (Some(confirmed), Some(planned)) = (confirmed, planned) else {
            self.drop_staged_textures(true).await?;
            return Ok(vec![format!(
                "heavy textures: the plan {} staged was not written: it is no longer kept, to plan again on the Heavy assets page",
                staged.staged_by
            )]);
        };
        if start.edition == Edition::FivemEnhanced {
            self.drop_staged_textures(true).await?;
            return Ok(vec![format!(
                "heavy textures: the plan {} staged was not written: Observer does not rewrite the textures of FiveM for GTAV Enhanced yet",
                staged.staged_by
            )]);
        }
        let target = Target::Scanned {
            folder: start.folder,
            edition: start.edition,
            system_resources: Some(start.system_resources),
            scan: Box::new(start.scan),
        };
        let prepared = self.prepare(target.clone()).await?;
        if !prepared.supported() {
            self.drop_staged_textures(true).await?;
            return Ok(Vec::new());
        }
        let run = self
            .insert_run_of(TEXTURES, &Asker::Start, ToolRunMode::Fix)
            .await?;
        let gate = self.inner.gate.exclusive().await;
        let work = Work::Fix(planned, confirmed);
        let finished = self
            .run_textures(&target, prepared, run, start.cancel, work)
            .await?;
        drop(gate);
        let changed = finished.plan_changed;
        let whole = finished.outcome() == ToolRunOutcome::Done && !changed;
        let said = match (finished.outcome(), &finished.summary.problem) {
            _ if changed => format!(
                "the plan {} staged was not written: its files changed since, to plan again on the Heavy assets page",
                staged.staged_by
            ),
            (ToolRunOutcome::Done, _) => format!(
                "made {} lighter in {}",
                plural(finished.summary.removals, "texture", "textures"),
                plural(finished.summary.files_changed, "file", "files"),
            ),
            (ToolRunOutcome::Failed, problem) => format!(
                "failed: {}",
                problem.as_deref().unwrap_or("for a reason the log gives")
            ),
            (ToolRunOutcome::Cancelled | ToolRunOutcome::TimedOut, _) => format!(
                "stopped before the end, {} written: the rest is to plan again on the Heavy assets page",
                plural(finished.summary.files_changed, "file", "files"),
            ),
        };
        let line = format!("heavy textures: {said}");
        self.finish_of(TEXTURES, run, &Asker::Start, finished).await?;
        // Dropped whatever happened: a plan left staged would hold every next start as long.
        self.drop_staged_textures(!whole).await?;
        Ok(vec![line])
    }

    /// Drops the staged texture plan once a start read it, recorded when it was not written.
    async fn drop_staged_textures(&self, not_written: bool) -> Result<(), Error> {
        let record = Asker::Start
            .record_on(TEXTURES, AuditAction::ToolFixUnstaged, &self.server())
            .details(json!({ "planChanged": true }));
        let now = self.inner.clock.now();
        let server = self.server();
        self.inner
            .db
            .write(move |tx| -> Result<(), Error> {
                if stored::unstage(tx, &server, TEXTURES)? && not_written {
                    record.write(tx, now)?;
                }
                Ok(())
            })
            .await
    }

    /// Runs `work` on a blocking thread, with the texture optimiser's journal.
    async fn run_textures(
        &self,
        target: &Target,
        prepared: Prepared,
        run: i64,
        cancel: Arc<AtomicBool>,
        work: Work,
    ) -> Result<Finished, Error> {
        let open = self.open_count_of(TEXTURES, &prepared.folder).await?;
        let journal = StoreJournal::new(
            self.server(),
            TEXTURES,
            self.inner.db.clone(),
            self.inner.clock.clone(),
            target.folder().to_string_lossy().into_owned(),
            HashMap::new(),
        );
        let job = TextureJob {
            folder: target.folder().to_path_buf(),
            prepared,
            backups: self.inner.backups.clone(),
            journal,
            run,
            cancel,
            open,
        };
        blocking(move || job.run(work)).await
    }
}

/// A texture run's work, handed to its blocking thread.
struct TextureJob {
    folder: PathBuf,
    prepared: Prepared,
    backups: Backups,
    journal: StoreJournal,
    run: i64,
    cancel: Arc<AtomicBool>,
    /// The open changes of the folder when the run started.
    open: u32,
}

impl TextureJob {
    /// Every failure ends in the run's outcome, never in an error. Blocking.
    fn run(mut self, work: Work) -> Finished {
        let began = Instant::now();
        let writes = !matches!(work, Work::Plan(..));
        let mut finished = Finished::default();
        if let Err(problem) = self.steps(work, &mut finished) {
            finished.fail(problem);
        }
        if self.cancel.load(Ordering::Relaxed) {
            finished.cancelled();
        }
        finished.summary.elapsed_ms = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
        finished.summary.open_changes = if writes {
            let folder = self.prepared.folder.clone();
            self.journal
                .open(&folder)
                .map_or(self.open, |records| count(records.len()))
        } else {
            self.open
        };
        finished
    }

    fn steps(&mut self, work: Work, finished: &mut Finished) -> Result<(), String> {
        let folder = ServerFolder::open(&self.folder)
            .map_err(|error| error.to_string())?
            .with_refused(self.prepared.refused.clone());
        let (asked, max_side, confirmed) = match work {
            Work::Undo(selection) => {
                let report = fix::undo(
                    &mut self.journal,
                    &folder,
                    &self.backups,
                    &selection,
                    self.run,
                    &self.cancel,
                )
                .map_err(|error| error.to_string())?;
                finished.took(&report);
                finished.summary.files_restored = count(written(&report.files).len());
                finished.undone = report.files;
                return Ok(());
            }
            Work::Plan(asked, max_side) => (asked, max_side, None),
            Work::Fix(staged, confirmed) => (written_by(&staged), staged.max_side, Some((staged, confirmed))),
        };
        let index = ServerIndex::resources_only(
            &self.folder,
            self.prepared.edition,
            &self.prepared.starts,
            &self.cancel,
        )
        .map_err(|error| match error {
            resources::Error::Cancelled => "the run was cancelled".to_owned(),
            error @ resources::Error::Folder { .. } => error.to_string(),
        })?
        .with_refused(self.prepared.refused.clone());
        let gain = if confirmed.is_some() {
            Gain::Trusted
        } else {
            Gain::Measured
        };
        let plan = textures::plan(&index, &folder, &asked, max_side, gain, &self.cancel);
        let digest = plan_digest(&plan.edits);
        let Some((staged, confirmed)) = confirmed else {
            counted(finished, &plan.report, &plan.edits);
            finished.plan = Some(digest);
            finished.textures = Some(plan.report);
            return Ok(());
        };
        if confirmed != digest {
            // The report stays the one the owner reviewed: this run made none to review.
            finished.plan_changed = true;
            finished.summary.problem =
                Some("the files changed since the plan was staged: nothing was written".to_owned());
            return Ok(());
        }
        counted(finished, &staged, &plan.edits);
        finished.plan = Some(digest);
        self.journal
            .learn_textures(plan.report.files.iter().flat_map(|file| {
                file.textures.iter().map(|texture| {
                    (
                        observer_clothing::textures::texture_hash(&texture.name),
                        texture.name.clone(),
                    )
                })
            }));
        let report = fix::apply(
            &plan.edits,
            &index,
            &mut self.journal,
            &folder,
            &self.backups,
            self.run,
            &self.cancel,
        )
        .map_err(|error| error.to_string())?;
        finished.took(&report);
        let written_paths: Vec<&str> = report
            .files
            .iter()
            .filter(|file| matches!(file.outcome, Outcome::Written { .. }))
            .map(|file| file.path.as_str())
            .collect();
        finished.summary.files_changed = count(written_paths.len());
        finished.summary.removals = count(
            plan.edits
                .iter()
                .filter(|edit| written_paths.contains(&edit.path.as_str()))
                .map(|edit| edit.removals.len())
                .sum(),
        );
        finished.summary.fixed = finished.summary.removals;
        finished.textures = Some(staged);
        finished.applied = report.files;
        Ok(())
    }
}

/// The files a report writes, asked for again.
fn written_by(report: &TextureReport) -> Vec<TextureAsked> {
    report
        .files
        .iter()
        .filter(|file| file.left.is_none())
        .map(|file| TextureAsked {
            resource: file.resource.clone(),
            file: file.file.clone(),
        })
        .collect()
}

/// A plan's counts: the files planned, the textures it halves and the files it leaves.
fn counted(finished: &mut Finished, report: &TextureReport, edits: &[Edit]) {
    finished.summary.groups = count(report.files.len());
    finished.summary.fixable = count(edits.iter().map(|edit| edit.removals.len()).sum());
    finished.summary.left = count(report.files.iter().filter(|file| file.left.is_some()).count());
}

/// Refuses a side not offered, no file or too many, and names FXServer could not have printed.
fn check_request(request: &TexturePlanRequest) -> Result<(), Error> {
    let named = |name: &str| !name.is_empty() && name.len() <= MAX_NAME && !name.contains(['/', '\\']);
    let fits = TEXTURE_SIDES.contains(&request.max_side)
        && !request.files.is_empty()
        && request.files.len() <= MAX_TEXTURE_FILES
        && request
            .files
            .iter()
            .all(|asked| named(&asked.resource) && named(&asked.file));
    if fits {
        Ok(())
    } else {
        Err(ErrorCode::InvalidRequest.into())
    }
}

fn refuse_enhanced(edition: Edition) -> Result<(), Error> {
    if edition == Edition::FivemEnhanced {
        return Err(ApiError::new(ErrorCode::TexturesNotMeasured)
            .with("edition", serde_json::to_value(edition).unwrap_or_default())
            .into());
    }
    Ok(())
}

fn plural(value: u32, one: &str, other: &str) -> String {
    format!("{value} {}", if value == 1 { one } else { other })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(files: &[(&str, &str)], max_side: u32) -> TexturePlanRequest {
        TexturePlanRequest {
            files: files
                .iter()
                .map(|(resource, file)| TextureAsked {
                    resource: (*resource).to_owned(),
                    file: (*file).to_owned(),
                })
                .collect(),
            max_side,
        }
    }

    #[test]
    fn a_plan_asks_for_a_side_offered_and_files_named_as_fxserver_names_them() {
        assert!(check_request(&request(&[("maps", "pier.ytd")], 1024)).is_ok());
        assert!(check_request(&request(&[("maps", "pier.ytd")], 1000)).is_err());
        assert!(check_request(&request(&[], 1024)).is_err());
        assert!(check_request(&request(&[("maps", "../pier.ytd")], 1024)).is_err());
        assert!(check_request(&request(&[("", "pier.ytd")], 1024)).is_err());
        let many = vec![("maps", "pier.ytd"); MAX_TEXTURE_FILES + 1];
        assert!(check_request(&request(&many, 1024)).is_err());
    }

    #[test]
    fn enhanced_is_refused_until_its_textures_are_measured() {
        assert!(refuse_enhanced(Edition::FivemLegacy).is_ok());
        assert!(refuse_enhanced(Edition::FivemEnhanced).is_err());
    }
}
