//! A build put in place of the server's resource. The next resource is prepared beside the server's
//! folder while FXServer runs: the files the deployed resource already holds are hard-linked from
//! it, the others copied from the build. Before the next start, two renames swap it in, and the
//! resource it replaced is kept whole, to go back to if FXServer does not start the new one.
//!
//! A file of the resource is never one of the build's, which are hard links to the store's: an
//! editor, `cp` or an SFTP server that writes a deployed file in place changes the resource alone,
//! never a version of the project.
//!
//! Every folder here lies under `.observer/clothing/<project>/` of the server folder, on the same
//! volume as `resources/`, so that a swap is two renames and never a copy. That folder is outside
//! `resources/`, where FXServer looks for resources.
//!
//! Every step goes through a [`ConfinedTree`] of the server folder: FXServer, which may run as an
//! account of its own, can change that folder, and a link or a junction it planted is never
//! followed, so that nothing is moved, written or deleted outside it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use observer_platform::{ConfinedTree, Entry, EntryKind, Folder, RelativePath, TreeError};

use crate::build::Manifest;

#[derive(Debug, thiserror::Error)]
pub enum DeployError {
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{path}: {source}")]
    Tree { path: String, source: TreeError },
    #[error("cancelled")]
    Cancelled,
    #[error("nothing is prepared")]
    NothingPrepared,
    #[error("no earlier resource is kept")]
    NothingKept,
}

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> DeployError + '_ {
    move |source| DeployError::Io {
        path: path.to_path_buf(),
        source,
    }
}

fn tree_error(path: &RelativePath) -> impl FnOnce(TreeError) -> DeployError + '_ {
    move |source| DeployError::Tree {
        path: path.to_string(),
        source,
    }
}

/// The shortest full path, in characters, FXServer on Windows cannot open: it leaves each file of a
/// resource whose path is this long or longer out of what it streams, without a word, so the game
/// never gets it. Measured on a resource of 39,337 files: every path of 257 characters or less
/// streamed, none of 260 or more.
pub const PATH_TOO_LONG: usize = 260;

/// How many files of `manifest` lie at a path FXServer on Windows cannot open once in `resource`,
/// and the longest of those paths, counted as Windows counts it, in UTF-16 units.
pub fn too_long_paths(resource: &Path, manifest: &Manifest) -> (usize, usize) {
    manifest
        .files
        .keys()
        .map(|relative| {
            let path = relative
                .split('/')
                .fold(resource.to_path_buf(), |path, part| path.join(part));
            path.to_string_lossy().encode_utf16().count()
        })
        .filter(|length| *length >= PATH_TOO_LONG)
        .fold((0, 0), |(count, longest), length| {
            (count + 1, longest.max(length))
        })
}

/// Where a project's resource and its copies lie in the server folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    /// The server's data folder, the root of every step.
    pub server: PathBuf,
    /// The resource FXServer loads, `resources/<category>/<resource>`.
    pub resource: PathBuf,
    /// The next resource, prepared.
    pub prepared: PathBuf,
    /// The resource the latest deployment replaced.
    pub previous: PathBuf,
    /// A resource FXServer did not start, set aside when the previous one came back.
    pub failed: PathBuf,
}

impl Places {
    /// `server` is the server's data folder; `category` the folders under `resources/`, `/`
    /// separated, already checked.
    pub fn new(server: &Path, category: &str, resource: &str, project: &str) -> Self {
        let mut target = server.join("resources");
        for part in category.split('/').filter(|part| !part.is_empty()) {
            target.push(part);
        }
        target.push(resource);
        let work = server.join(".observer").join("clothing").join(project);
        Self {
            server: server.to_path_buf(),
            resource: target,
            prepared: work.join("prepared"),
            previous: work.join("previous"),
            failed: work.join("failed"),
        }
    }

    /// The record of the build prepared, beside its folder.
    pub fn record(&self) -> PathBuf {
        self.prepared.with_extension("json")
    }

    /// `path`, one of the places, below the server folder.
    fn relative(&self, path: &Path) -> Result<RelativePath, DeployError> {
        crate::resource::below(&self.server, path).ok_or_else(|| DeployError::Tree {
            path: path.display().to_string(),
            source: TreeError::Escaped,
        })
    }
}

/// How a prepared resource was made; the files the prepared folder held already are left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Prepared {
    /// Files linked from the deployed resource.
    pub linked: u32,
    /// Files copied from the build.
    pub copied: u32,
}

/// Where one file of a prepared resource came from.
enum Taken {
    Held,
    Linked,
    Copied,
}

fn open(places: &Places) -> Result<ConfinedTree, DeployError> {
    ConfinedTree::open(&places.server).map_err(io_error(&places.server))
}

/// What lies at `path`: nothing, a file or a folder. A link, a junction or a reparse point is an
/// error, never followed.
fn kind(tree: &ConfinedTree, path: &RelativePath) -> Result<Option<EntryKind>, DeployError> {
    match tree.entry(path) {
        Ok(entry) => Ok(Some(entry.kind)),
        Err(TreeError::NotFound) => Ok(None),
        Err(source) => Err(tree_error(path)(source)),
    }
}

/// The folder at `path`, made with every folder on the way where missing.
fn folder_made(tree: &ConfinedTree, path: &RelativePath) -> Result<Folder, DeployError> {
    let mut at = RelativePath::root();
    for name in path.components() {
        let parent = tree.open_folder(&at).map_err(tree_error(&at))?;
        match tree.make_folder(&parent, name) {
            Ok(()) | Err(TreeError::Exists) => {}
            Err(source) => return Err(tree_error(&at)(source)),
        }
        at = at.join(name).map_err(|_| tree_error(&at)(TreeError::Escaped))?;
    }
    tree.open_folder(path).map_err(tree_error(path))
}

/// The folder holding `path`, and the entry's name in it.
fn parent_of(tree: &ConfinedTree, path: &RelativePath) -> Result<(Folder, String), DeployError> {
    let (parent, name) = path
        .split_last()
        .ok_or_else(|| tree_error(path)(TreeError::Escaped))?;
    let folder = tree.open_folder(&parent).map_err(tree_error(&parent))?;
    Ok((folder, name.to_owned()))
}

/// Takes away what lies at `path`, a folder with everything in it. A link, a junction or a reparse
/// point met on the way stops everything: none is followed, and none is removed either.
fn remove_all(tree: &ConfinedTree, path: &RelativePath) -> Result<(), DeployError> {
    let Some(found) = kind(tree, path)? else {
        return Ok(());
    };
    if found == EntryKind::Folder {
        let folder = tree.open_folder(path).map_err(tree_error(path))?;
        let entries = tree.list(&folder).map_err(tree_error(path))?;
        if entries.iter().any(|entry| entry.kind == EntryKind::ReparsePoint) {
            return Err(tree_error(path)(TreeError::ReparsePoint));
        }
        let files: Vec<&str> = entries
            .iter()
            .filter(|entry| entry.kind == EntryKind::File)
            .map(|entry| entry.name.as_str())
            .collect();
        for removed in crate::work::each(&files, |name| tree.remove_link(&folder, name)) {
            removed.map_err(tree_error(path))?;
        }
        for entry in entries.iter().filter(|entry| entry.kind == EntryKind::Folder) {
            let inner = path
                .join(&entry.name)
                .map_err(|_| tree_error(path)(TreeError::Escaped))?;
            remove_all(tree, &inner)?;
        }
    }
    let (parent, name) = parent_of(tree, path)?;
    // A link the listing left out keeps the folder from being empty: it stays, and so does this.
    let removed = if found == EntryKind::Folder {
        tree.remove_folder(&parent, &name)
    } else {
        tree.remove_link(&parent, &name)
    };
    removed.map_err(tree_error(path))
}

/// Moves what lies at `from` to `to`, which must be free.
fn rename(tree: &ConfinedTree, from: &RelativePath, to: &RelativePath) -> Result<(), DeployError> {
    let (source, name) = parent_of(tree, from)?;
    let (target, new_name) = parent_of(tree, to)?;
    tree.rename(&source, &name, &target, &new_name, false)
        .map_err(tree_error(from))
}

/// A manifest's path, `stream/jbib_000_u.ydd`, as its folder and its name.
fn split(relative: &str) -> Option<(Vec<String>, String)> {
    let mut parts: Vec<String> = relative
        .split('/')
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect();
    let name = parts.pop()?;
    Some((parts, name))
}

fn below(root: &RelativePath, parts: &[String]) -> Result<RelativePath, DeployError> {
    let mut path = root.clone();
    for part in parts {
        path = path
            .join(part)
            .map_err(|_| tree_error(root)(TreeError::Escaped))?;
    }
    Ok(path)
}

/// Copies a file of the build into the folder under `name`, through a temporary file renamed once
/// whole.
fn copy_in(tree: &ConfinedTree, source: &Path, folder: &Folder, name: &str) -> Result<(), DeployError> {
    let temporary_name = format!(".observer-deploy-{name}");
    match tree.remove_link(folder, &temporary_name) {
        Ok(()) | Err(TreeError::NotFound) => {}
        Err(error) => return Err(tree_error(folder.path())(error)),
    }
    let mut temporary = tree
        .create_temporary(folder, &temporary_name)
        .map_err(tree_error(folder.path()))?;
    let mut from = fs::File::open(source).map_err(io_error(source))?;
    if let Err(error) = io::copy(&mut from, temporary.file()) {
        let _ = tree.discard(folder, temporary);
        return Err(io_error(source)(error));
    }
    tree.commit(folder, temporary, name, false)
        .map_err(tree_error(folder.path()))
}

/// Prepares the next resource from `build`: a file the deployed resource holds with the same
/// digest is hard-linked from it, the others are copied from the build. `held`, what the prepared
/// folder holds from the build prepared before, keeps the files whose digest did not change. A file
/// that is the build's own, as a deployment before copies were made left it, is copied again.
pub fn prepare(
    places: &Places,
    build: &Path,
    manifest: &Manifest,
    deployed: Option<&Manifest>,
    held: Option<&Manifest>,
    cancel: &AtomicBool,
) -> Result<Prepared, DeployError> {
    let tree = open(places)?;
    let prepared = places.relative(&places.prepared)?;
    let resource = places.relative(&places.resource)?;
    let kept = kind(&tree, &prepared)? == Some(EntryKind::Folder);
    let held = held.filter(|_| kept);
    if held.is_none() {
        remove_all(&tree, &prepared)?;
    }
    folder_made(&tree, &prepared)?;
    if let Some(held) = held {
        for relative in held
            .files
            .keys()
            .filter(|relative| !manifest.files.contains_key(*relative))
        {
            let Some((parts, name)) = split(relative) else {
                continue;
            };
            let at = below(&prepared, &parts)?;
            match tree.open_folder(&at) {
                Ok(folder) => match tree.remove_link(&folder, &name) {
                    Ok(()) | Err(TreeError::NotFound) => {}
                    Err(source) => return Err(tree_error(&at)(source)),
                },
                Err(TreeError::NotFound) => {}
                Err(source) => return Err(tree_error(&at)(source)),
            }
        }
    }
    let files: Vec<(Vec<String>, String, &String, &String)> = manifest
        .files
        .iter()
        .filter_map(|(relative, (digest, _))| {
            let (parts, name) = split(relative)?;
            Some((parts, name, relative, digest))
        })
        .collect();
    let mut targets = BTreeMap::new();
    let mut sources = BTreeMap::new();
    for parts in files.iter().map(|(parts, ..)| parts).collect::<BTreeSet<_>>() {
        targets.insert(parts.clone(), folder_made(&tree, &below(&prepared, parts)?)?);
        // The deployed resource's folder, where it has one: a link there is never followed.
        if let Ok(source) = tree.open_folder(&below(&resource, parts)?) {
            sources.insert(parts.clone(), source);
        }
    }
    let outcomes = crate::work::each(&files, |(parts, name, relative, digest)| {
        if cancel.load(Ordering::Relaxed) {
            return Err(DeployError::Cancelled);
        }
        let target = &targets[parts];
        let from = build.join(relative);
        let unchanged = |known: Option<&Manifest>| {
            known
                .and_then(|known| known.files.get(*relative))
                .is_some_and(|(known, _)| known == *digest)
        };
        if unchanged(held) && matches!(tree.same_file(target, name, &from), Ok(false)) {
            return Ok(Taken::Held);
        }
        // A folder prepared afresh holds nothing to take away first.
        if held.is_some() {
            match tree.remove_link(target, name) {
                Ok(()) | Err(TreeError::NotFound) => {}
                Err(source) => return Err(tree_error(target.path())(source)),
            }
        }
        if unchanged(deployed)
            && let Some(source) = sources.get(parts)
            && matches!(tree.same_file(source, name, &from), Ok(false))
            && tree.hard_link(source, name, target, name).is_ok()
        {
            return Ok(Taken::Linked);
        }
        copy_in(&tree, &from, target, name)?;
        Ok(Taken::Copied)
    });
    let mut done = Prepared::default();
    for taken in outcomes {
        match taken? {
            Taken::Held => {}
            Taken::Linked => done.linked += 1,
            Taken::Copied => done.copied += 1,
        }
    }
    Ok(done)
}

/// Swaps the prepared resource in, the deployed one kept as the previous. If the second rename
/// fails, the deployed resource goes back.
pub fn swap(places: &Places) -> Result<(), DeployError> {
    let tree = open(places)?;
    let resource = places.relative(&places.resource)?;
    let prepared = places.relative(&places.prepared)?;
    let previous = places.relative(&places.previous)?;
    if kind(&tree, &prepared)? != Some(EntryKind::Folder) {
        return Err(DeployError::NothingPrepared);
    }
    let had = kind(&tree, &resource)?.is_some();
    // Without a resource, the previous is the one a swap stopped between its renames set aside.
    if had {
        remove_all(&tree, &previous)?;
        rename(&tree, &resource, &previous)?;
    } else if let Some((parent, _)) = resource.split_last() {
        folder_made(&tree, &parent)?;
    }
    if let Err(error) = rename(&tree, &prepared, &resource) {
        if had {
            let _ = rename(&tree, &previous, &resource);
        }
        return Err(error);
    }
    Ok(())
}

/// Puts the previous resource back, the one FXServer did not start set aside.
pub fn roll_back(places: &Places) -> Result<(), DeployError> {
    let tree = open(places)?;
    let resource = places.relative(&places.resource)?;
    let previous = places.relative(&places.previous)?;
    let failed = places.relative(&places.failed)?;
    if kind(&tree, &previous)? != Some(EntryKind::Folder) {
        return Err(DeployError::NothingKept);
    }
    remove_all(&tree, &failed)?;
    if kind(&tree, &resource)?.is_some() {
        rename(&tree, &resource, &failed)?;
    }
    rename(&tree, &previous, &resource)
}

/// Whether a prepared resource waits beside the server's.
pub fn is_prepared(places: &Places) -> bool {
    folder_at(places, &places.prepared)
}

/// Whether a resource from before the latest deployment is kept to go back to.
pub fn kept(places: &Places) -> bool {
    folder_at(places, &places.previous)
}

fn folder_at(places: &Places, path: &Path) -> bool {
    let Ok(tree) = open(places) else {
        return false;
    };
    places
        .relative(path)
        .and_then(|path| kind(&tree, &path))
        .is_ok_and(|found| found == Some(EntryKind::Folder))
}

/// Whether anything lies at the resource's place, a link or a junction included.
pub fn occupied(places: &Places) -> bool {
    let Ok(tree) = open(places) else {
        return true;
    };
    places.relative(&places.resource).map_or(true, |path| {
        !matches!(tree.entry(&path), Err(TreeError::NotFound))
    })
}

/// Whether the server's resource holds every file of `manifest` at its size, as a swap leaves it.
pub fn landed(places: &Places, manifest: &Manifest) -> bool {
    let Ok(tree) = open(places) else {
        return false;
    };
    let Ok(resource) = places.relative(&places.resource) else {
        return false;
    };
    // Each folder is listed rather than each file looked up: a file a swap put in place is often a
    // hard link to the deployed one, which a lookup on Unix refuses.
    let mut listed: BTreeMap<Vec<String>, Vec<Entry>> = BTreeMap::new();
    manifest.files.iter().all(|(relative, (_, size))| {
        let Some((parts, name)) = split(relative) else {
            return false;
        };
        let entries = listed.entry(parts).or_insert_with_key(|parts| {
            below(&resource, parts)
                .ok()
                .and_then(|folder| tree.open_folder(&folder).ok())
                .and_then(|folder| tree.list(&folder).ok())
                .unwrap_or_default()
        });
        entries
            .iter()
            .any(|entry| entry.name == name && entry.kind == EntryKind::File && entry.size == *size)
    })
}

/// The record of the build prepared, as written.
pub fn read_record(places: &Places) -> Option<Vec<u8>> {
    use std::io::Read as _;
    let tree = open(places).ok()?;
    let path = places.relative(&places.record()).ok()?;
    let mut bytes = Vec::new();
    tree.open_file(&path).ok()?.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// Writes the record of the build prepared, in place of the one before.
pub fn write_record(places: &Places, bytes: &[u8]) -> Result<(), DeployError> {
    use std::io::Write as _;
    let tree = open(places)?;
    let path = places.relative(&places.record())?;
    let (parent, name) = path
        .split_last()
        .ok_or_else(|| tree_error(&path)(TreeError::Escaped))?;
    let folder = folder_made(&tree, &parent)?;
    let temporary_name = format!(".observer-{name}");
    match tree.remove_link(&folder, &temporary_name) {
        Ok(()) | Err(TreeError::NotFound) => {}
        Err(source) => return Err(tree_error(&path)(source)),
    }
    let mut temporary = tree
        .create_temporary(&folder, &temporary_name)
        .map_err(tree_error(&path))?;
    if let Err(error) = temporary
        .file()
        .write_all(bytes)
        .and_then(|()| temporary.file().sync_all())
    {
        let _ = tree.discard(&folder, temporary);
        return Err(DeployError::Tree {
            path: path.to_string(),
            source: TreeError::Io(error),
        });
    }
    tree.commit(&folder, temporary, name, true)
        .map_err(tree_error(&path))
}

/// Takes the record of the build prepared away, when there is one.
pub fn remove_record(places: &Places) -> Result<(), DeployError> {
    let tree = open(places)?;
    let path = places.relative(&places.record())?;
    let (folder, name) = match parent_of(&tree, &path) {
        Ok(found) => found,
        Err(DeployError::Tree {
            source: TreeError::NotFound,
            ..
        }) => return Ok(()),
        Err(error) => return Err(error),
    };
    match tree.remove_link(&folder, &name) {
        Ok(()) | Err(TreeError::NotFound) => Ok(()),
        Err(source) => Err(tree_error(&path)(source)),
    }
}

#[cfg(test)]
mod tests;
