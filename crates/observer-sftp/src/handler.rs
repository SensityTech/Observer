use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use observer_app::{FileChangeKind, Files, FolderChange, Grant, LiveSession, Rate, Site};
use observer_domain::audit::{AuditAction, Outcome};
use observer_domain::files::{self, CaseRules, Decision, Executed, FileSettings, Right, Rule, RuleSet};
use observer_fxserver::cfg::ExecutedCache;
use observer_platform::{ConfinedTree, Entry, EntryKind, Folder, RelativePath, TemporaryFile, TreeError};
use russh_sftp::protocol::{
    Attrs, Data, File as Listed, FileAttributes, Handle, Name, OpenFlags, Packet, Status, StatusCode, Version,
};
use serde_json::json;
use tokio::sync::watch;
use tokio_util::sync::DropGuard;
use tokio_util::task::task_tracker::TaskTrackerToken;

/// The largest file any rule allows.
const CEILING: u64 = 2 * 1024 * 1024 * 1024;
/// The most a read answers at once.
const MAX_READ: u32 = 256 * 1024;
const MAX_HANDLES: usize = 32;
/// Entries per directory read, as OpenSSH's server sends them: a whole large folder in one packet
/// would pass the size clients accept.
const LISTING_BATCH: usize = 100;
/// The most entries a folder move walks below the folder, under the gate every commit waits on.
const MAX_MOVED: usize = 10_000;
/// Uploaded bytes counted against the daily budget at once, at most: an upload passes its budget
/// by no more before it fails.
const BUDGET_STEP: u64 = 4 * 1024 * 1024;
/// Bytes written between two looks at the volume's free space.
const DISK_STEP: u64 = 8 * 1024 * 1024;

/// A server folder a session reaches: its tree, under the rules of the groups the access holds on
/// that server.
#[derive(Clone)]
pub(crate) struct Reached {
    pub(crate) site: Site,
    pub(crate) tree: Arc<ConfinedTree>,
    /// Observer's own folders and files, and the other servers' folders, that lie inside the
    /// server folder, as paths below its root.
    pub(crate) refused: Vec<Vec<String>>,
    /// The cfg chains of this server and of every other one, each read again once one of its files
    /// changes: another server's chain may run a file in this folder, which they may share.
    pub(crate) chains: Arc<Vec<Mutex<ExecutedCache>>>,
    /// What those chains run in this folder, as the request being answered found it.
    pub(crate) executed: Executed,
}

impl Reached {
    fn rules(&self) -> Vec<(i64, &[Rule])> {
        self.site
            .groups
            .iter()
            .map(|(id, rules)| (*id, rules.as_slice()))
            .collect()
    }

    fn built_in(&self, path: &[String]) -> bool {
        files::built_in_refusal(path, &self.refused, &self.executed)
    }

    fn shows(&self, path: &[String], folder: bool) -> bool {
        let groups = self.rules();
        !self.built_in(path) && rule_set(&groups).shows(path, folder)
    }

    fn may_open_folder(&self, path: &[String]) -> bool {
        let groups = self.rules();
        let rules = rule_set(&groups);
        path.is_empty() || !self.built_in(path) && (rules.may_list(path) || rules.on_the_way(path))
    }

    /// A refusal that says nothing about an entry the access cannot see.
    fn refused(&self, path: &[String]) -> StatusCode {
        if self.shows(path, false) || self.shows(path, true) {
            StatusCode::PermissionDenied
        } else {
            StatusCode::NoSuchFile
        }
    }

    /// Checks `right` on `path`, the built-in refusals first; the largest size a write may leave.
    fn allow(&self, path: &[String], right: Right) -> Result<Option<u64>, StatusCode> {
        if path.is_empty() || self.built_in(path) {
            return Err(StatusCode::NoSuchFile);
        }
        let groups = self.rules();
        match rule_set(&groups).decide(path, right) {
            Decision::Allowed { max_file_size, .. } => Ok(max_file_size),
            Decision::Denied { .. } | Decision::NoRule => Err(self.refused(path)),
        }
    }

    /// Checks that the entry at `source` may move to `target`: renamed where it is and made where
    /// it goes, taken out from under no deny rule nor put under one, and gaining no right.
    fn may_move(&self, source: &[String], target: &[String], folder: bool) -> Result<(), StatusCode> {
        self.allow(source, Right::Rename)?;
        self.allow(target, if folder { Right::MakeFolder } else { Right::Create })?;
        let groups = self.rules();
        let rules = rule_set(&groups);
        if rules.any_deny(source).is_some() || rules.any_deny(target).is_some() {
            return Err(StatusCode::PermissionDenied);
        }
        let gains = Right::ALL.into_iter().any(|right| {
            rules.decide(target, right).is_allowed() && !rules.decide(source, right).is_allowed()
        });
        if gains {
            return Err(StatusCode::PermissionDenied);
        }
        Ok(())
    }
}

/// One session's SFTP requests, answered from the folders it reaches under its access's rules.
/// One folder is the session's root; several are each a folder of the root, named after their
/// server's id.
pub(crate) struct Sftp {
    files: Files,
    grant: Grant,
    ip: String,
    reached: Vec<Reached>,
    handles: HashMap<String, Open>,
    next: u64,
    /// Ends the session's revocation watch when the session ends.
    _watch: DropGuard,
    /// Counts the session among those the server waits for when it stops.
    session: TaskTrackerToken,
    /// Lists the session as live, with what it moved, and its access's rate.
    live: LiveSession,
    /// The cap every upload shares.
    upload_rate: Arc<Rate>,
    settings: watch::Receiver<FileSettings>,
}

enum Open {
    Read(File),
    Write(Box<Upload>),
    Listing(Vec<Listed>),
}

/// A file being written: a temporary file beside its target, committed by one rename on close.
struct Upload {
    /// The folder it is written in, among those the session reaches.
    at: usize,
    folder: Folder,
    temporary: TemporaryFile,
    target: String,
    path: Vec<String>,
    /// Whether the target existed at the open, so the commit replaces it.
    replace: bool,
    /// Whether the target's bytes were copied in at the open (an open without truncation).
    kept: bool,
    append: bool,
    limit: u64,
    size: u64,
    record: i64,
    state: Progress,
    /// Written but not counted against the daily budget yet.
    unspent: u64,
    /// Written since the last look at the free space.
    unchecked: u64,
}

/// What an upload came to so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Progress {
    /// Nothing written or resized since the open.
    Untouched,
    Written,
    /// A write was refused or failed: the upload is never committed.
    Failed,
}

/// Where a path of the session leads: above the server folders, when there are several, or into
/// one of them, with the path below its root.
enum Located {
    Above,
    In(usize, Vec<String>),
}

impl Sftp {
    pub(crate) fn new(
        files: Files,
        grant: Grant,
        ip: String,
        reached: Vec<Reached>,
        watch: DropGuard,
        session: TaskTrackerToken,
        live: LiveSession,
    ) -> Self {
        let upload_rate = files.upload_rate();
        let settings = files.settings_watch();
        Self {
            files,
            grant,
            ip,
            reached,
            handles: HashMap::new(),
            next: 0,
            _watch: watch,
            session,
            live,
            upload_rate,
            settings,
        }
    }

    /// Whether the volume of folder `at` keeps more free space than the floor once `more` bytes
    /// land; yes when the host does not say.
    async fn disk_has_room(&self, at: usize, more: u64) -> bool {
        let root = PathBuf::from(&self.reached[at].site.root);
        let floor = self.settings.borrow().disk_floor.saturating_add(more);
        tokio::task::spawn_blocking(move || observer_platform::available_space(&root))
            .await
            .ok()
            .and_then(Result::ok)
            .is_none_or(|free| free > floor)
    }

    /// Refuses an upload, audited, when the access spent its budget for the day or the volume is
    /// down to its floor.
    async fn room_to_upload(&self, at: usize, path: &[String]) -> Result<(), StatusCode> {
        let reason = match self.files.budget_left(self.grant.access_id).await {
            Err(_) => return Err(StatusCode::Failure),
            Ok(false) => Some("budget"),
            Ok(true) if !self.disk_has_room(at, 0).await => Some("diskFloor"),
            Ok(true) => None,
        };
        let Some(reason) = reason else {
            return Ok(());
        };
        self.audit(
            at,
            AuditAction::FileRefused,
            Outcome::Denied,
            path,
            json!({ "operation": "write", "reason": reason }),
        )
        .await;
        Err(StatusCode::Failure)
    }

    /// Counts what `upload` wrote since the last count against its access's budget; whether the
    /// day stays within it.
    async fn spend(&self, upload: &mut Upload) -> bool {
        let bytes = std::mem::take(&mut upload.unspent);
        if bytes == 0 {
            return true;
        }
        match self.files.spend(self.grant.access_id, bytes).await {
            Ok(within) => within,
            Err(error) => {
                tracing::warn!(%error, "an SFTP upload's bytes could not be counted against its budget");
                true
            }
        }
    }

    fn locate(&self, path: &str) -> Result<Located, StatusCode> {
        let path = files::normalise(path).map_err(|_| StatusCode::NoSuchFile)?;
        if let [_] = self.reached.as_slice() {
            return Ok(Located::In(0, path));
        }
        let Some((server, below)) = path.split_first() else {
            return Ok(Located::Above);
        };
        self.reached
            .iter()
            .position(|reached| &reached.site.server == server)
            .map(|at| Located::In(at, below.to_vec()))
            .ok_or(StatusCode::NoSuchFile)
    }

    /// The folder `path` leads into; above the folders, nothing is.
    fn inside(&self, path: &str) -> Result<(usize, Vec<String>), StatusCode> {
        match self.locate(path)? {
            Located::In(at, path) => Ok((at, path)),
            Located::Above => Err(StatusCode::NoSuchFile),
        }
    }

    fn handle(&mut self, open: Open) -> String {
        self.next += 1;
        let handle = self.next.to_string();
        self.handles.insert(handle.clone(), open);
        handle
    }

    /// Reads which files the cfg chains run in this folder, again only when one of their files
    /// changed, before a request's rights are checked. Unread, every `.cfg` is refused, as it is
    /// while any chain is not known whole.
    async fn fresh(&mut self, at: usize) {
        let chains = Arc::clone(&self.reached[at].chains);
        let root = PathBuf::from(&self.reached[at].site.root);
        let read = tokio::task::spawn_blocking(move || {
            let mut paths = Vec::new();
            let mut whole = true;
            for chain in chains.iter() {
                let executed = chain
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .current(&root);
                whole &= executed.is_whole();
                paths.extend_from_slice(executed.paths());
            }
            Executed::new(paths, whole)
        })
        .await;
        self.reached[at].executed = read.unwrap_or_else(|_| Executed::unknown());
    }

    async fn audit(
        &self,
        at: usize,
        action: AuditAction,
        outcome: Outcome,
        path: &[String],
        details: serde_json::Value,
    ) {
        self.recorder(at).record(action, outcome, path, details).await;
    }

    fn recorder(&self, at: usize) -> Recorder {
        Recorder {
            files: self.files.clone(),
            grant: self.grant.clone(),
            ip: self.ip.clone(),
            server: self.reached[at].site.server.clone(),
        }
    }

    fn changed(&self, at: usize, kind: FileChangeKind, path: &[String], to: Option<&[String]>) {
        self.recorder(at).changed(kind, path, to);
    }

    async fn blocking<T: Send + 'static>(
        &self,
        at: usize,
        work: impl FnOnce(&ConfinedTree) -> Result<T, TreeError> + Send + 'static,
    ) -> Result<T, StatusCode> {
        let tree = Arc::clone(&self.reached[at].tree);
        tokio::task::spawn_blocking(move || work(&tree))
            .await
            .map_err(|_| StatusCode::Failure)?
            .map_err(|error| status(&error))
    }

    async fn existing(&self, at: usize, path: &[String]) -> Result<Option<Entry>, StatusCode> {
        let relative = relative(path)?;
        self.blocking(at, move |tree| match tree.entry(&relative) {
            Ok(entry) => Ok(Some(entry)),
            Err(TreeError::NotFound) => Ok(None),
            Err(error) => Err(error),
        })
        .await
    }

    async fn open_write(
        &mut self,
        at: usize,
        path: Vec<String>,
        flags: OpenFlags,
    ) -> Result<String, StatusCode> {
        if self.handles.len() >= MAX_HANDLES {
            return Err(StatusCode::Failure);
        }
        let reached = &self.reached[at];
        // The rights first: whether the entry exists is never told to an access that may not
        // write it either way.
        if reached.allow(&path, Right::Create).is_err() && reached.allow(&path, Right::Modify).is_err() {
            return Err(reached.refused(&path));
        }
        let existing = self.existing(at, &path).await?;
        let replace = match &existing {
            Some(entry) if entry.kind != EntryKind::File => return Err(StatusCode::Failure),
            Some(_) if flags.contains(OpenFlags::EXCLUDE) => return Err(StatusCode::Failure),
            Some(_) => true,
            None if !flags.contains(OpenFlags::CREATE) => return Err(StatusCode::NoSuchFile),
            None => false,
        };
        let name = path.last().cloned().ok_or(StatusCode::NoSuchFile)?;
        if !replace && !files::creatable(&name) {
            return Err(StatusCode::PermissionDenied);
        }
        let limit = self.reached[at]
            .allow(&path, if replace { Right::Modify } else { Right::Create })?
            .unwrap_or(CEILING)
            .min(CEILING);
        let kept = replace && !flags.contains(OpenFlags::TRUNCATE);
        if kept && existing.as_ref().is_some_and(|entry| entry.size > limit) {
            return Err(StatusCode::Failure);
        }
        self.room_to_upload(at, &path).await?;
        let relative = relative(&path)?;
        let (parent, _) = relative.split_last().ok_or(StatusCode::NoSuchFile)?;
        let temporary_name = upload_name()?;
        let record = self
            .files
            .record_upload(&self.reached[at].site, parent.to_string(), temporary_name.clone())
            .await
            .map_err(|_| StatusCode::Failure)?;
        let opened = self
            .blocking(at, move |tree| {
                let folder = tree.open_folder(&parent)?;
                let mut temporary = tree.create_temporary(&folder, &temporary_name)?;
                let mut size = 0;
                if kept {
                    let mut original = tree.open_file(&relative)?;
                    size = std::io::copy(&mut original, temporary.file()).map_err(TreeError::Io)?;
                }
                Ok((folder, temporary, size))
            })
            .await;
        let (folder, temporary, size) = match opened {
            Ok(opened) => opened,
            Err(error) => {
                let _ = self.files.forget_upload(record).await;
                return Err(error);
            }
        };
        Ok(self.handle(Open::Write(Box::new(Upload {
            at,
            folder,
            temporary,
            target: name,
            path,
            replace,
            kept,
            append: flags.contains(OpenFlags::APPEND),
            limit,
            size,
            record,
            state: Progress::Untouched,
            unspent: 0,
            unchecked: 0,
        }))))
    }

    /// Ends an upload on close: committed when it changed something and nothing failed,
    /// otherwise removed.
    async fn finish(&mut self, upload: Upload) -> Result<(), StatusCode> {
        let at = upload.at;
        let failed = upload.state == Progress::Failed;
        let unchanged = upload.kept && upload.state == Progress::Untouched;
        if failed || unchanged {
            let path = self.abandon(upload).await;
            if failed {
                self.audit(
                    at,
                    AuditAction::FileRefused,
                    Outcome::Denied,
                    &path,
                    json!({ "operation": "write" }),
                )
                .await;
                return Err(StatusCode::Failure);
            }
            return Ok(());
        }
        // The chain may run the target since the open: its files are never written.
        self.fresh(at).await;
        if self.reached[at].built_in(&upload.path) {
            let path = self.abandon(upload).await;
            self.audit(
                at,
                AuditAction::FileRefused,
                Outcome::Denied,
                &path,
                json!({ "operation": "write" }),
            )
            .await;
            return Err(StatusCode::PermissionDenied);
        }
        // A target gone since the open is created, which takes the right to create.
        let mut replace = upload.replace;
        if replace && self.existing(at, &upload.path).await?.is_none() {
            if let Err(code) = self.reached[at].allow(&upload.path, Right::Create) {
                self.abandon(upload).await;
                return Err(code);
            }
            replace = false;
        }
        let Upload {
            folder,
            temporary,
            target,
            path,
            size,
            record,
            ..
        } = upload;
        // Shared with other commits, exclusive of the server tools' writes.
        let gate = self.files.commit_gate().shared().await;
        let committed = self
            .blocking(at, move |tree| tree.commit(&folder, temporary, &target, replace))
            .await;
        drop(gate);
        let _ = self.files.forget_upload(record).await;
        match committed {
            Ok(()) => {
                self.audit(
                    at,
                    AuditAction::FileWritten,
                    Outcome::Success,
                    &path,
                    json!({ "size": size, "replaced": replace }),
                )
                .await;
                self.changed(at, FileChangeKind::Written, &path, None);
                Ok(())
            }
            Err(code) => {
                self.audit(
                    at,
                    AuditAction::FileRefused,
                    Outcome::Denied,
                    &path,
                    json!({ "operation": "write" }),
                )
                .await;
                Err(code)
            }
        }
    }

    /// Removes an upload's temporary file and forgets it; the path it was for.
    async fn abandon(&self, upload: Upload) -> Vec<String> {
        let Upload {
            at,
            folder,
            temporary,
            record,
            path,
            ..
        } = upload;
        let _ = self
            .blocking(at, move |tree| tree.discard(&folder, temporary))
            .await;
        let _ = self.files.forget_upload(record).await;
        path
    }

    /// A rename or a move within one server folder. It never takes an entry out from under a deny
    /// rule, never gains a right, and replaces only a file, with the right to modify it. A folder
    /// moves with everything in it once every entry below passed the same checks.
    async fn move_entry(&mut self, from: &str, to: &str, replace: bool) -> Result<(), StatusCode> {
        let (at, source) = self.inside(from)?;
        let (to_at, target) = self.inside(to)?;
        if to_at != at {
            return Err(StatusCode::OpUnsupported);
        }
        self.fresh(at).await;
        let reached = &self.reached[at];
        reached.allow(&source, Right::Rename)?;
        // The rights first: whether the entry exists is never told to an access that may not move
        // it either way.
        if reached.allow(&target, Right::Create).is_err()
            && reached.allow(&target, Right::MakeFolder).is_err()
        {
            return Err(reached.refused(&target));
        }
        let target_name = target.last().cloned().ok_or(StatusCode::NoSuchFile)?;
        if !files::creatable(&target_name) {
            return Err(StatusCode::PermissionDenied);
        }
        match self.existing(at, &source).await? {
            Some(entry) if entry.kind == EntryKind::File => self.move_file(at, source, target, replace).await,
            Some(entry) if entry.kind == EntryKind::Folder => self.move_folder(at, source, target).await,
            Some(_) => Err(StatusCode::PermissionDenied),
            None => Err(StatusCode::NoSuchFile),
        }
    }

    async fn move_file(
        &mut self,
        at: usize,
        source: Vec<String>,
        target: Vec<String>,
        replace: bool,
    ) -> Result<(), StatusCode> {
        self.reached[at].may_move(&source, &target, false)?;
        let replace = replace && self.existing(at, &target).await?.is_some();
        if replace {
            self.reached[at].allow(&target, Right::Modify)?;
        }
        let (from_folder, name) = parent(&source)?;
        let (to_folder, new_name) = parent(&target)?;
        let gate = self.files.commit_gate().shared().await;
        self.blocking(at, move |tree| {
            let from = tree.open_folder(&from_folder)?;
            let to = tree.open_folder(&to_folder)?;
            tree.rename(&from, &name, &to, &new_name, replace)
        })
        .await?;
        drop(gate);
        self.audit(
            at,
            AuditAction::FileRenamed,
            Outcome::Success,
            &source,
            json!({ "to": display(&target) }),
        )
        .await;
        self.changed(at, FileChangeKind::Renamed, &source, Some(&target));
        Ok(())
    }

    /// Moves a folder and everything in it while the commit gate is held alone, so that nothing
    /// lands in it between the walk and the move: every entry below it is listed, a link refusing
    /// the move, and checked at its path before and after; then one rename moves the folder. A
    /// folder is never moved into itself nor over another entry.
    async fn move_folder(
        &mut self,
        at: usize,
        source: Vec<String>,
        target: Vec<String>,
    ) -> Result<(), StatusCode> {
        self.reached[at].may_move(&source, &target, true)?;
        // Names compare as the host's file system does: without case on Windows only.
        let same = |a: &String, b: &String| {
            if cfg!(windows) {
                a.to_lowercase() == b.to_lowercase()
            } else {
                a == b
            }
        };
        let within = target.len() > source.len() && source.iter().zip(&target).all(|(a, b)| same(a, b));
        if within {
            return Err(StatusCode::Failure);
        }
        let gate = self.files.commit_gate();
        let reached = self.reached[at].clone();
        let recorder = self.recorder(at);
        let session = self.session.clone();
        // A task of its own, which the server waits for when it stops: a session that ends mid-move
        // neither lets go of the gate before the move is over nor leaves it out of the audit log.
        let moving = tokio::spawn(async move {
            let held = gate.exclusive().await;
            let (from, to) = (source.clone(), target.clone());
            let moved = tokio::task::spawn_blocking(move || move_whole(&reached, &from, &to))
                .await
                .map_err(|_| StatusCode::Failure)
                .and_then(|moved| moved);
            drop(held);
            if let Ok(entries) = moved {
                let details = json!({ "to": display(&target), "entries": entries });
                recorder
                    .record(AuditAction::FolderRenamed, Outcome::Success, &source, details)
                    .await;
                recorder.changed(FileChangeKind::FolderMoved, &source, Some(&target));
            }
            drop(session);
            moved
        });
        moving.await.map_err(|_| StatusCode::Failure)?.map(drop)
    }
}

/// What writes a session's audit entries in one server's folder, apart from the session.
struct Recorder {
    files: Files,
    grant: Grant,
    ip: String,
    server: String,
}

impl Recorder {
    async fn record(
        &self,
        action: AuditAction,
        outcome: Outcome,
        path: &[String],
        details: serde_json::Value,
    ) {
        if let Err(error) = self
            .files
            .record_session(
                &self.grant,
                Some(self.server.as_str()),
                self.ip.clone(),
                action,
                outcome,
                display(path),
                details,
            )
            .await
        {
            tracing::error!(%error, "an SFTP audit entry could not be written");
        }
    }

    /// Tells the server's resources, a few seconds later, of a change committed under its folder.
    fn changed(&self, kind: FileChangeKind, path: &[String], to: Option<&[String]>) {
        self.files.file_changed(
            &self.server,
            &self.grant.login,
            FolderChange {
                kind,
                path: path.to_vec(),
                to: to.map(<[String]>::to_vec),
            },
        );
    }
}

/// A folder move's walk and rename, done together under the gate: how many entries moved with the
/// folder, or the refusal of the first that may not move.
fn move_whole(reached: &Reached, source: &[String], target: &[String]) -> Result<usize, StatusCode> {
    let tree = &reached.tree;
    let mut folders: Vec<Vec<String>> = vec![Vec::new()];
    let mut moved = 0;
    while let Some(below) = folders.pop() {
        let at = joined(source, &below)?;
        let entries = tree
            .open_folder(&at)
            .and_then(|folder| tree.list_all(&folder))
            .map_err(|error| walked(&error))?;
        for entry in entries {
            moved += 1;
            if moved > MAX_MOVED {
                return Err(StatusCode::Failure);
            }
            let folder = match entry.kind {
                EntryKind::Folder => true,
                EntryKind::File => false,
                EntryKind::ReparsePoint => return Err(StatusCode::PermissionDenied),
            };
            let mut inner = below.clone();
            inner.push(entry.name);
            let from: Vec<String> = source.iter().chain(&inner).cloned().collect();
            let to: Vec<String> = target.iter().chain(&inner).cloned().collect();
            reached
                .may_move(&from, &to, folder)
                .map_err(|_| StatusCode::PermissionDenied)?;
            if folder {
                folders.push(inner);
            }
        }
    }
    let (from_folder, name) = parent(source)?;
    let (to_folder, new_name) = parent(target)?;
    let from = tree.open_folder(&from_folder).map_err(|error| status(&error))?;
    let to = tree.open_folder(&to_folder).map_err(|error| status(&error))?;
    tree.rename(&from, &name, &to, &new_name, false)
        .map_err(|error| status(&error))?;
    Ok(moved)
}

/// The path of a folder the walk lists, below the folder moved.
fn joined(source: &[String], below: &[String]) -> Result<RelativePath, StatusCode> {
    RelativePath::new(source.iter().chain(below).cloned()).map_err(|_| StatusCode::PermissionDenied)
}

/// How a walk's refusal reads: what it found below the folder refuses the move; only a failure
/// reads otherwise.
fn walked(error: &TreeError) -> StatusCode {
    match error {
        TreeError::NotFound => StatusCode::NoSuchFile,
        TreeError::Io(_) | TreeError::InUse => StatusCode::Failure,
        _ => StatusCode::PermissionDenied,
    }
}

/// A session that drops with uploads open removes their temporary files, before the server it
/// belongs to counts it as ended.
impl Drop for Sftp {
    fn drop(&mut self) {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        for (_, open) in self.handles.drain() {
            if let Open::Write(upload) = open {
                let tree = Arc::clone(&self.reached[upload.at].tree);
                let files = self.files.clone();
                let session = self.session.clone();
                let Upload {
                    folder,
                    temporary,
                    record,
                    ..
                } = *upload;
                runtime.spawn(async move {
                    let discarded =
                        tokio::task::spawn_blocking(move || tree.discard(&folder, temporary)).await;
                    if matches!(discarded, Ok(Ok(()))) {
                        let _ = files.forget_upload(record).await;
                    }
                    drop(session);
                });
            }
        }
        let files = self.files.clone();
        let grant = self.grant.clone();
        let ip = self.ip.clone();
        let session = self.session.clone();
        let only = match self.reached.as_slice() {
            [one] => Some(one.site.server.clone()),
            _ => None,
        };
        let details = json!({
            "servers": self.live.opened.servers,
            "openedAt": self.live.opened.opened_at,
            "read": self.live.counts.read_so_far(),
            "written": self.live.counts.written_so_far(),
        });
        runtime.spawn(async move {
            if let Err(error) = files
                .record_session(
                    &grant,
                    only.as_deref(),
                    ip,
                    AuditAction::FileSessionClosed,
                    Outcome::Success,
                    grant.login.clone(),
                    details,
                )
                .await
            {
                tracing::error!(%error, "an SFTP audit entry could not be written");
            }
            drop(session);
        });
    }
}

// The trait's methods are async; the ones that need no I/O answer at once.
#[allow(clippy::unused_async_trait_impl)]
impl russh_sftp::server::Handler for Sftp {
    type Error = StatusCode;

    fn unimplemented(&self) -> StatusCode {
        StatusCode::OpUnsupported
    }

    async fn init(
        &mut self,
        _version: u32,
        _extensions: HashMap<String, String>,
    ) -> Result<Version, StatusCode> {
        let mut version = Version::new();
        version
            .extensions
            .insert("posix-rename@openssh.com".to_owned(), "1".to_owned());
        Ok(version)
    }

    async fn realpath(&mut self, id: u32, path: String) -> Result<Name, StatusCode> {
        let path = files::normalise(&path).map_err(|_| StatusCode::NoSuchFile)?;
        Ok(Name {
            id,
            files: vec![Listed::dummy(display(&path))],
        })
    }

    async fn stat(&mut self, id: u32, path: String) -> Result<Attrs, StatusCode> {
        self.lstat(id, path).await
    }

    async fn lstat(&mut self, id: u32, path: String) -> Result<Attrs, StatusCode> {
        let (at, path) = match self.locate(&path)? {
            Located::Above => {
                return Ok(Attrs {
                    id,
                    attrs: folder_attributes(),
                });
            }
            Located::In(at, path) => (at, path),
        };
        self.fresh(at).await;
        let reached = &self.reached[at];
        if !path.is_empty() && !reached.shows(&path, true) && !reached.shows(&path, false) {
            return Err(StatusCode::NoSuchFile);
        }
        let relative = relative(&path)?;
        let entry = self.blocking(at, move |tree| tree.entry(&relative)).await?;
        Ok(Attrs {
            id,
            attrs: attributes(&entry),
        })
    }

    async fn fstat(&mut self, id: u32, handle: String) -> Result<Attrs, StatusCode> {
        match self.handles.get(&handle) {
            Some(Open::Read(file)) => {
                let metadata = file.metadata().map_err(|_| StatusCode::Failure)?;
                Ok(Attrs {
                    id,
                    attrs: FileAttributes::from(&metadata),
                })
            }
            Some(Open::Write(upload)) => {
                let mut attrs = FileAttributes::empty();
                attrs.size = Some(upload.size);
                attrs.set_regular(true);
                Ok(Attrs { id, attrs })
            }
            _ => Err(StatusCode::Failure),
        }
    }

    async fn setstat(&mut self, id: u32, path: String, attrs: FileAttributes) -> Result<Status, StatusCode> {
        // Modes and times are ignored with success; a size change goes through an open handle.
        if let Located::In(at, path) = self.locate(&path)? {
            self.fresh(at).await;
            let reached = &self.reached[at];
            if !path.is_empty() && !reached.shows(&path, true) && !reached.shows(&path, false) {
                return Err(StatusCode::NoSuchFile);
            }
        }
        if attrs.size.is_some() {
            return Err(StatusCode::OpUnsupported);
        }
        Ok(ok(id))
    }

    async fn fsetstat(
        &mut self,
        id: u32,
        handle: String,
        attrs: FileAttributes,
    ) -> Result<Status, StatusCode> {
        let Some(size) = attrs.size else {
            return if self.handles.contains_key(&handle) {
                Ok(ok(id))
            } else {
                Err(StatusCode::Failure)
            };
        };
        let Some(Open::Write(mut upload)) = self.handles.remove(&handle) else {
            return Err(StatusCode::OpUnsupported);
        };
        let growth = size.saturating_sub(upload.size);
        // A file grown in one request takes its whole size on the disk at once.
        if size > upload.limit
            || upload.state == Progress::Failed
            || growth > 0 && !self.disk_has_room(upload.at, growth).await
        {
            upload.state = Progress::Failed;
            self.handles.insert(handle, Open::Write(upload));
            return Err(StatusCode::Failure);
        }
        let changed = tokio::task::spawn_blocking(move || {
            let changed = upload.temporary.file().set_len(size);
            (upload, changed)
        })
        .await
        .map_err(|_| StatusCode::Failure)?;
        let (mut upload, changed) = changed;
        upload.state = if changed.is_ok() {
            Progress::Written
        } else {
            Progress::Failed
        };
        if changed.is_ok() {
            upload.size = size;
        }
        self.handles.insert(handle, Open::Write(upload));
        changed.map(|()| ok(id)).map_err(|_| StatusCode::Failure)
    }

    async fn opendir(&mut self, id: u32, path: String) -> Result<Handle, StatusCode> {
        let located = self.locate(&path)?;
        if self.handles.len() >= MAX_HANDLES {
            return Err(StatusCode::Failure);
        }
        let (at, path) = match located {
            Located::Above => {
                let listed = self
                    .reached
                    .iter()
                    .map(|reached| Listed::new(reached.site.server.clone(), folder_attributes()))
                    .collect();
                let handle = self.handle(Open::Listing(listed));
                return Ok(Handle { id, handle });
            }
            Located::In(at, path) => (at, path),
        };
        self.fresh(at).await;
        if !self.reached[at].may_open_folder(&path) {
            return Err(StatusCode::NoSuchFile);
        }
        let relative = relative(&path)?;
        let entries = self
            .blocking(at, move |tree| {
                let folder = tree.open_folder(&relative)?;
                tree.list(&folder)
            })
            .await?;
        let reached = &self.reached[at];
        let listed = entries
            .into_iter()
            .filter(|entry| {
                let mut child = path.clone();
                child.push(entry.name.clone());
                reached.shows(&child, entry.kind == EntryKind::Folder)
            })
            .map(|entry| Listed::new(entry.name.clone(), attributes(&entry)))
            .collect();
        let handle = self.handle(Open::Listing(listed));
        Ok(Handle { id, handle })
    }

    async fn readdir(&mut self, id: u32, handle: String) -> Result<Name, StatusCode> {
        match self.handles.get_mut(&handle) {
            Some(Open::Listing(listed)) if listed.is_empty() => Err(StatusCode::Eof),
            Some(Open::Listing(listed)) => {
                let batch = listed.drain(..listed.len().min(LISTING_BATCH)).collect();
                Ok(Name { id, files: batch })
            }
            _ => Err(StatusCode::Failure),
        }
    }

    async fn open(
        &mut self,
        id: u32,
        filename: String,
        flags: OpenFlags,
        _attrs: FileAttributes,
    ) -> Result<Handle, StatusCode> {
        let (at, path) = self.inside(&filename)?;
        self.fresh(at).await;
        let writing =
            flags.intersects(OpenFlags::WRITE | OpenFlags::APPEND | OpenFlags::CREATE | OpenFlags::TRUNCATE);
        let handle = if writing {
            self.open_write(at, path, flags).await?
        } else {
            if self.handles.len() >= MAX_HANDLES {
                return Err(StatusCode::Failure);
            }
            self.reached[at].allow(&path, Right::Read)?;
            let relative = relative(&path)?;
            let file = self.blocking(at, move |tree| tree.open_file(&relative)).await?;
            self.live.counts.opened_to_read();
            self.handle(Open::Read(file))
        };
        Ok(Handle { id, handle })
    }

    async fn read(&mut self, id: u32, handle: String, offset: u64, len: u32) -> Result<Data, StatusCode> {
        let open = match self.handles.remove(&handle) {
            Some(open @ (Open::Read(_) | Open::Write(_))) => open,
            Some(other) => {
                self.handles.insert(handle, other);
                return Err(StatusCode::Failure);
            }
            None => return Err(StatusCode::Failure),
        };
        let read = tokio::task::spawn_blocking(move || {
            let mut open = open;
            let file = match &mut open {
                Open::Read(file) => file,
                // A file opened for reading and writing reads what was written to it.
                Open::Write(upload) => upload.temporary.file(),
                Open::Listing(_) => unreachable!("listings are put back above"),
            };
            let mut data = vec![0; len.min(MAX_READ) as usize];
            let read = file
                .seek(SeekFrom::Start(offset))
                .and_then(|_| file.read(&mut data));
            (open, data, read)
        })
        .await
        .map_err(|_| StatusCode::Failure)?;
        let (open, mut data, read) = read;
        self.handles.insert(handle, open);
        match read {
            Ok(0) => Err(StatusCode::Eof),
            Ok(count) => {
                data.truncate(count);
                self.live.counts.read(count as u64);
                if !self.live.rate.take(count as u64, &self.live.end).await {
                    return Err(StatusCode::Failure);
                }
                Ok(Data { id, data })
            }
            Err(_) => Err(StatusCode::Failure),
        }
    }

    async fn write(
        &mut self,
        id: u32,
        handle: String,
        offset: u64,
        data: Vec<u8>,
    ) -> Result<Status, StatusCode> {
        let mut upload = match self.handles.remove(&handle) {
            Some(Open::Write(upload)) => upload,
            Some(other) => {
                self.handles.insert(handle, other);
                return Err(StatusCode::Failure);
            }
            None => return Err(StatusCode::Failure),
        };
        let offset = if upload.append { upload.size } else { offset };
        let bytes = data.len() as u64;
        let end = offset.saturating_add(bytes);
        if upload.state == Progress::Failed || end > upload.limit {
            upload.state = Progress::Failed;
            self.handles.insert(handle, Open::Write(upload));
            return Err(StatusCode::Failure);
        }
        if !self.upload_rate.take(bytes, &self.live.end).await
            || !self.live.rate.take(bytes, &self.live.end).await
        {
            upload.state = Progress::Failed;
            self.handles.insert(handle, Open::Write(upload));
            return Err(StatusCode::Failure);
        }
        let written = tokio::task::spawn_blocking(move || {
            let file = upload.temporary.file();
            let written = file
                .seek(SeekFrom::Start(offset))
                .and_then(|_| file.write_all(&data));
            (upload, written)
        })
        .await
        .map_err(|_| StatusCode::Failure)?;
        let (mut upload, written) = written;
        upload.state = if written.is_ok() {
            Progress::Written
        } else {
            Progress::Failed
        };
        if written.is_ok() {
            upload.size = upload.size.max(end);
            upload.unspent += bytes;
            upload.unchecked += bytes;
            self.live.counts.wrote(bytes);
        }
        if upload.unspent >= BUDGET_STEP && !self.spend(&mut upload).await {
            upload.state = Progress::Failed;
        }
        if upload.unchecked >= DISK_STEP {
            upload.unchecked = 0;
            if !self.disk_has_room(upload.at, 0).await {
                upload.state = Progress::Failed;
            }
        }
        let failed = upload.state == Progress::Failed;
        self.handles.insert(handle, Open::Write(upload));
        match written {
            Ok(()) if !failed => Ok(ok(id)),
            _ => Err(StatusCode::Failure),
        }
    }

    async fn close(&mut self, id: u32, handle: String) -> Result<Status, StatusCode> {
        match self.handles.remove(&handle) {
            Some(Open::Write(mut upload)) => {
                if !self.spend(&mut upload).await {
                    upload.state = Progress::Failed;
                }
                let changed = upload.state == Progress::Written;
                let finished = self.finish(*upload).await;
                if finished.is_ok() && changed {
                    self.live.counts.committed();
                }
                finished.map(|()| ok(id))
            }
            Some(_) => Ok(ok(id)),
            None => Err(StatusCode::Failure),
        }
    }

    async fn remove(&mut self, id: u32, filename: String) -> Result<Status, StatusCode> {
        let (at, path) = self.inside(&filename)?;
        self.fresh(at).await;
        self.reached[at].allow(&path, Right::Delete)?;
        let (folder, name) = parent(&path)?;
        let gate = self.files.commit_gate().shared().await;
        self.blocking(at, move |tree| {
            tree.remove_file(&tree.open_folder(&folder)?, &name)
        })
        .await?;
        drop(gate);
        self.audit(at, AuditAction::FileDeleted, Outcome::Success, &path, json!({}))
            .await;
        self.changed(at, FileChangeKind::Deleted, &path, None);
        Ok(ok(id))
    }

    async fn mkdir(&mut self, id: u32, path: String, _attrs: FileAttributes) -> Result<Status, StatusCode> {
        let (at, path) = self.inside(&path)?;
        self.fresh(at).await;
        self.reached[at].allow(&path, Right::MakeFolder)?;
        let (folder, name) = parent(&path)?;
        if !files::creatable(&name) {
            return Err(StatusCode::PermissionDenied);
        }
        // Shared with commits: a folder move holds it alone while it walks.
        let gate = self.files.commit_gate().shared().await;
        self.blocking(at, move |tree| {
            tree.make_folder(&tree.open_folder(&folder)?, &name)
        })
        .await?;
        drop(gate);
        self.audit(at, AuditAction::FolderCreated, Outcome::Success, &path, json!({}))
            .await;
        self.changed(at, FileChangeKind::FolderCreated, &path, None);
        Ok(ok(id))
    }

    async fn rmdir(&mut self, id: u32, path: String) -> Result<Status, StatusCode> {
        let (at, path) = self.inside(&path)?;
        self.fresh(at).await;
        self.reached[at].allow(&path, Right::RemoveFolder)?;
        let (folder, name) = parent(&path)?;
        let gate = self.files.commit_gate().shared().await;
        self.blocking(at, move |tree| {
            tree.remove_folder(&tree.open_folder(&folder)?, &name)
        })
        .await?;
        drop(gate);
        self.audit(at, AuditAction::FolderRemoved, Outcome::Success, &path, json!({}))
            .await;
        self.changed(at, FileChangeKind::FolderRemoved, &path, None);
        Ok(ok(id))
    }

    async fn rename(&mut self, id: u32, from: String, to: String) -> Result<Status, StatusCode> {
        self.move_entry(&from, &to, false).await.map(|()| ok(id))
    }

    async fn extended(&mut self, id: u32, request: String, data: Vec<u8>) -> Result<Packet, StatusCode> {
        match request.as_str() {
            "posix-rename@openssh.com" => {
                let (from, rest) = ssh_string(&data).ok_or(StatusCode::BadMessage)?;
                let (to, _) = ssh_string(rest).ok_or(StatusCode::BadMessage)?;
                self.move_entry(from, to, true).await?;
                Ok(Packet::Status(ok(id)))
            }
            _ => Err(StatusCode::OpUnsupported),
        }
    }
}

fn rule_set<'a>(groups: &'a [(i64, &'a [Rule])]) -> RuleSet<'a> {
    RuleSet {
        groups,
        case: CaseRules::host(),
    }
}

fn relative(path: &[String]) -> Result<RelativePath, StatusCode> {
    RelativePath::new(path.iter().cloned()).map_err(|_| StatusCode::NoSuchFile)
}

fn parent(path: &[String]) -> Result<(RelativePath, String), StatusCode> {
    let relative = relative(path)?;
    let (folder, name) = relative.split_last().ok_or(StatusCode::NoSuchFile)?;
    Ok((folder, name.to_owned()))
}

fn display(path: &[String]) -> String {
    format!("/{}", path.join("/"))
}

fn ok(id: u32) -> Status {
    Status {
        id,
        status_code: StatusCode::Ok,
        error_message: "Ok".to_owned(),
        language_tag: "en-US".to_owned(),
    }
}

/// How a refusal of the tree reads to an SFTP client: nothing outside the access's reach is
/// confirmed, so a link or an escape reads as a missing file.
fn status(error: &TreeError) -> StatusCode {
    match error {
        TreeError::NotFound | TreeError::Link | TreeError::Escaped => StatusCode::NoSuchFile,
        TreeError::HardLink | TreeError::ReparsePoint | TreeError::NotRegular | TreeError::ReadOnly => {
            StatusCode::PermissionDenied
        }
        _ => StatusCode::Failure,
    }
}

/// A server's folder as the level above the folders shows it.
fn folder_attributes() -> FileAttributes {
    let mut attrs = FileAttributes::empty();
    attrs.set_dir(true);
    attrs.permissions = Some(0o040_755);
    attrs
}

fn attributes(entry: &Entry) -> FileAttributes {
    let mut attrs = FileAttributes::empty();
    attrs.size = Some(entry.size);
    if entry.kind == EntryKind::Folder {
        attrs.set_dir(true);
        attrs.permissions = Some(0o040_755);
    } else {
        attrs.set_regular(true);
        attrs.permissions = Some(if entry.read_only { 0o100_444 } else { 0o100_644 });
    }
    attrs.mtime = entry
        .modified
        .and_then(|at| at.duration_since(std::time::SystemTime::UNIX_EPOCH).ok())
        .and_then(|since| u32::try_from(since.as_secs()).ok());
    attrs
}

/// `.observer-upload-` and 26 base32 characters (130 random bits).
fn upload_name() -> Result<String, StatusCode> {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut bytes = [0u8; 26];
    getrandom::fill(&mut bytes).map_err(|_| StatusCode::Failure)?;
    let suffix: String = bytes
        .iter()
        .map(|byte| char::from(ALPHABET[usize::from(byte & 31)]))
        .collect();
    Ok(format!("{}{suffix}", files::UPLOAD_PREFIX))
}

fn ssh_string(data: &[u8]) -> Option<(&str, &[u8])> {
    let length = usize::try_from(u32::from_be_bytes(data.get(..4)?.try_into().ok()?)).ok()?;
    let text = std::str::from_utf8(data.get(4..4 + length)?).ok()?;
    Some((text, &data[4 + length..]))
}
