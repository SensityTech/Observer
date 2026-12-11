//! The drop folder: a folder of the server, which SFTP reaches, whose files go into a project once
//! they stopped changing. Loose files are imported together, each zip on its own; what came in
//! moves to `imported/<time>/`, what did not to `refused/<time>/` with a `reason.txt`.
//!
//! FXServer may run as an account of its own that writes the server folder while Observer runs as
//! the system: every step goes through a [`ConfinedTree`] of the server folder, which follows no
//! link nor junction, so that nothing planted there leads Observer anywhere else.
//!
//! A batch is written down in the store before its import: when Observer stops before the files
//! are filed away, the next pass files away a batch whose version is written, and imports again
//! only one whose version is not.

use std::io::Read as _;
use std::path::Path;
use std::time::{Duration, SystemTime};

use observer_clothing::store::Store;
use observer_domain::clothing::{DropFolder, ImportApply, VersionCause};
use observer_domain::files::UPLOAD_PREFIX;
use observer_platform::{ConfinedTree, EntryKind, RelativePath, TreeError};
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use super::{BY_OBSERVER, Clothing, new_id, store_error, uploads};
use crate::Error;

/// How long a file must stay unchanged before it is taken: an SFTP upload still writing it changes it.
const SETTLED: Duration = Duration::from_secs(30);
const IMPORTED: &str = "imported";
const REFUSED: &str = "refused";
/// The batch under way, in the store's folder.
const TAKING: &str = "drop-taking.json";

/// A batch written down before its import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Taking {
    folder: String,
    project: String,
    stamp: String,
    /// The files, by their path below the drop folder.
    files: Vec<String>,
    /// The project's latest version before the import.
    latest: u32,
}

fn taking_path(store: &Store) -> std::path::PathBuf {
    store.root().join(TAKING)
}

fn read_taking(store: &Store) -> Option<Taking> {
    serde_json::from_slice(&std::fs::read(taking_path(store)).ok()?).ok()
}

fn forget_taking(store: &Store) {
    if let Err(error) = std::fs::remove_file(taking_path(store))
        && error.kind() != std::io::ErrorKind::NotFound
    {
        warn!(%error, "the drop folder's batch could not be forgotten");
    }
}

/// Whether the project holds a version of the drop folder's import made after `latest`.
fn imported_since(store: &Store, project: &str, latest: u32) -> bool {
    store.versions(project).is_ok_and(|versions| {
        versions.iter().any(|version| {
            version.number > latest
                && version.by.as_deref() == Some(BY_OBSERVER)
                && matches!(version.cause, VersionCause::Imported { .. })
        })
    })
}

/// A file of the drop folder: its path below the folder, and below the server folder.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Dropped {
    relative: String,
    path: RelativePath,
}

/// The drop folder's path below the server folder.
fn drop_path(drop: &DropFolder) -> Option<RelativePath> {
    RelativePath::new(drop.path.split('/')).ok()
}

/// Whether the drop folder holds anything, or is not a plain folder in its place: a link, a
/// junction or a file there. A folder not there yet holds nothing.
pub(super) fn holds_anything(server: &Path, drop: &DropFolder) -> bool {
    let (Some(root), Ok(tree)) = (drop_path(drop), ConfinedTree::open(server)) else {
        return true;
    };
    match tree.open_folder(&root) {
        Ok(folder) => tree.list(&folder).map_or(true, |entries| !entries.is_empty()),
        Err(TreeError::NotFound) => false,
        Err(_) => true,
    }
}

/// SFTP's upload under way, which takes its name by a rename once whole.
fn uploading(name: &str) -> bool {
    name.starts_with(UPLOAD_PREFIX)
}

/// The files of the folder that stopped changing, outside `imported/` and `refused/`. A link or a
/// junction is never followed nor taken: it could name any file of the host.
fn settled(tree: &ConfinedTree, root: &RelativePath, now: SystemTime) -> Vec<Dropped> {
    let mut found = Vec::new();
    let mut pending = vec![root.clone()];
    while let Some(current) = pending.pop() {
        let Ok(folder) = tree.open_folder(&current) else {
            continue;
        };
        let Ok(entries) = tree.list(&folder) else {
            continue;
        };
        for entry in entries {
            let Ok(path) = current.join(&entry.name) else {
                continue;
            };
            let relative = path.components()[root.components().len()..].join("/");
            if relative == IMPORTED || relative == REFUSED {
                continue;
            }
            let old = entry
                .modified
                .is_some_and(|modified| now.duration_since(modified).is_ok_and(|age| age >= SETTLED));
            match entry.kind {
                EntryKind::Folder => pending.push(path),
                EntryKind::File if old && !uploading(&entry.name) => found.push(Dropped { relative, path }),
                EntryKind::File | EntryKind::ReparsePoint => {}
            }
        }
    }
    found.sort_by(|a, b| a.relative.cmp(&b.relative));
    found
}

/// The folder `name` in `parent`, made when it is not there; a link in its place is refused.
fn folder_in(tree: &ConfinedTree, parent: &RelativePath, name: &str) -> Result<RelativePath, TreeError> {
    let path = parent
        .join(name)
        .map_err(|error| TreeError::Io(std::io::Error::other(error.to_string())))?;
    match tree.make_folder(&tree.open_folder(parent)?, name) {
        Ok(()) | Err(TreeError::Exists) => {}
        Err(error) => return Err(error),
    }
    tree.open_folder(&path)?;
    Ok(path)
}

/// Moves the files below `root/<to>/<stamp>/`, keeping their paths below the folder.
fn file_away(
    tree: &ConfinedTree,
    root: &RelativePath,
    to: &str,
    stamp: &str,
    files: &[Dropped],
    reason: Option<&str>,
) -> Result<(), TreeError> {
    let destination = folder_in(tree, &folder_in(tree, root, to)?, stamp)?;
    for file in files {
        let Some((from, name)) = file.path.split_last() else {
            continue;
        };
        let relative = RelativePath::new(file.relative.split('/'))
            .map_err(|error| TreeError::Io(std::io::Error::other(error.to_string())))?;
        let mut target = destination.clone();
        if let Some((parents, _)) = relative.split_last() {
            for part in parents.components() {
                target = folder_in(tree, &target, part)?;
            }
        }
        let moved = tree.open_folder(&from).and_then(|source| {
            let target = tree.open_folder(&target)?;
            tree.rename(&source, name, &target, name, false)
        });
        if let Err(error) = moved {
            warn!(%error, file = %file.relative, "a dropped clothing file could not be moved");
        }
    }
    if let Some(reason) = reason {
        let folder = tree.open_folder(&destination)?;
        let mut temporary = tree.create_temporary(&folder, ".reason.txt.part")?;
        std::io::Write::write_all(temporary.file(), reason.as_bytes()).map_err(TreeError::Io)?;
        tree.commit(&folder, temporary, "reason.txt", true)?;
    }
    // Empty folders the files left behind go, the folder itself stays.
    for file in files {
        let mut current = file.path.split_last().map(|(parent, _)| parent);
        while let Some(folder) = current.filter(|folder| folder.components().len() > root.components().len())
        {
            let Some((parent, name)) = folder.split_last() else {
                break;
            };
            let removed = tree
                .open_folder(&parent)
                .and_then(|parent| tree.remove_folder(&parent, name));
            if removed.is_err() {
                break;
            }
            current = Some(parent);
        }
    }
    Ok(())
}

/// A file of the tree, read whole, `limit` bytes at most.
fn read(tree: &ConfinedTree, path: &RelativePath, limit: u64) -> Result<Vec<u8>, Error> {
    let file = tree
        .open_file(path)
        .map_err(|error| Error::Io(std::io::Error::other(error.to_string())))?;
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > limit {
        return Err(uploads::to_error(uploads::UploadError::Refused(
            uploads::UploadRefusal::TooLarge,
        )));
    }
    Ok(bytes)
}

fn is_zip(relative: &str) -> bool {
    Path::new(relative)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
}

impl Clothing {
    /// Imports what the drop folder of the settings holds, when there is one.
    pub(super) async fn take_drops(&self) {
        self.drops(true).await;
    }

    /// [`Self::take_drops`] as Observer stopping between an import and the filing away of its
    /// files does it.
    #[cfg(test)]
    pub(super) async fn take_drops_and_stop_before_filing(&self) {
        self.drops(false).await;
    }

    async fn drops(&self, file_away_batches: bool) {
        let settings = self.inner.store.settings();
        let Some(drop) = settings.drop_folder else {
            return;
        };
        let Ok(server) = self.server_folder().await else {
            return;
        };
        let folder = server.join(&drop.path);
        let own = self
            .inner
            .own_paths
            .paths()
            .iter()
            .any(|path| folder.starts_with(path) || path.starts_with(&folder));
        let Some(root) = drop_path(&drop) else {
            return;
        };
        if own {
            return;
        }
        self.resume(&drop, &server, &root).await;
        let stamp = self.inner.clock.now().strftime("%Y%m%d-%H%M%S").to_string();
        let found = {
            let (server, root) = (server.clone(), root.clone());
            self.work(move |_| -> Result<Option<Vec<Dropped>>, Error> {
                let Ok(tree) = ConfinedTree::open(&server) else {
                    return Ok(None);
                };
                if tree.open_folder(&root).is_err() {
                    return Ok(None);
                }
                let files = settled(&tree, &root, SystemTime::now());
                // Where the files go must be plain folders before any is taken.
                for to in [IMPORTED, REFUSED].into_iter().filter(|_| !files.is_empty()) {
                    if let Err(error) = folder_in(&tree, &root, to) {
                        warn!(%error, "the drop folder's {to}/ is not a folder Observer may write");
                        return Ok(None);
                    }
                }
                Ok(Some(files))
            })
            .await
            .ok()
            .flatten()
        };
        let Some(files) = found.filter(|files| !files.is_empty()) else {
            return;
        };
        let (zips, loose): (Vec<_>, Vec<_>) = files.into_iter().partition(|file| is_zip(&file.relative));
        let batches = std::iter::once((loose, false))
            .filter(|(loose, _)| !loose.is_empty())
            .chain(zips.into_iter().map(|zip| (vec![zip], true)));
        for (files, zip) in batches {
            let Some(outcome) = self.import_batch(&drop, &server, &stamp, &files, zip).await else {
                continue;
            };
            if file_away_batches {
                self.file_batch(&server, &root, &stamp, files, outcome).await;
            }
        }
    }

    /// The batch a stop left behind: filed away as imported when its version is written, else
    /// forgotten, its files taken again as any others.
    async fn resume(&self, drop: &DropFolder, server: &Path, root: &RelativePath) {
        let (folder, project) = (drop.path.clone(), drop.project_id.clone());
        let left = self
            .work(move |store| {
                let Some(taking) = read_taking(store) else {
                    return Ok(None);
                };
                let ours = taking.folder == folder && taking.project == project;
                if ours && imported_since(store, &taking.project, taking.latest) {
                    // Forgotten once its files are filed away, should Observer stop again first.
                    return Ok(Some(taking));
                }
                forget_taking(store);
                Ok(None)
            })
            .await
            .ok()
            .flatten();
        let Some(taking) = left else {
            return;
        };
        let files: Vec<Dropped> = taking
            .files
            .iter()
            .filter_map(|relative| {
                let path = relative
                    .split('/')
                    .try_fold(root.clone(), |path, part| path.join(part))
                    .ok()?;
                Some(Dropped {
                    relative: relative.clone(),
                    path,
                })
            })
            .collect();
        info!(
            files = files.len(),
            "clothing: dropped files imported before a stop filed away"
        );
        self.file_batch(server, root, &taking.stamp, files, Ok(())).await;
    }

    /// Writes the batch down, then imports it; `None` when it could not be written down, and the
    /// batch waits for the next pass.
    async fn import_batch(
        &self,
        drop: &DropFolder,
        server: &Path,
        stamp: &str,
        files: &[Dropped],
        zip: bool,
    ) -> Option<Result<(), String>> {
        let taking = Taking {
            folder: drop.path.clone(),
            project: drop.project_id.clone(),
            stamp: stamp.to_owned(),
            files: files.iter().map(|file| file.relative.clone()).collect(),
            latest: 0,
        };
        let noted = self
            .work(move |store| {
                // A project gone takes the batch all the same: its import refuses it, with its reason.
                let latest = store.record(&taking.project).map_or(0, |record| record.latest);
                let bytes = serde_json::to_vec(&Taking { latest, ..taking }).unwrap_or_default();
                observer_clothing::store::write_atomic(&taking_path(store), &bytes).map_err(store_error)
            })
            .await;
        if let Err(error) = noted {
            warn!(%error, "clothing: dropped files left for the next pass");
            return None;
        }
        let outcome = self.import_drop(drop, server, files, zip).await;
        Some(match outcome {
            Ok(()) => {
                info!(files = files.len(), "clothing: dropped files imported");
                Ok(())
            }
            Err(error) => {
                warn!(%error, files = files.len(), "clothing: dropped files refused");
                Err(error.to_string())
            }
        })
    }

    /// Files the batch away under `imported/` or `refused/`, then forgets it.
    async fn file_batch(
        &self,
        server: &Path,
        root: &RelativePath,
        stamp: &str,
        files: Vec<Dropped>,
        outcome: Result<(), String>,
    ) {
        let (to, reason) = match outcome {
            Ok(()) => (IMPORTED, None),
            Err(reason) => (REFUSED, Some(reason)),
        };
        let (server, root, stamp) = (server.to_path_buf(), root.clone(), stamp.to_owned());
        let moved = self
            .work(move |_| {
                let tree = ConfinedTree::open(&server)?;
                file_away(&tree, &root, to, &stamp, &files, reason.as_deref())
                    .map_err(|error| Error::Io(std::io::Error::other(error.to_string())))
            })
            .await;
        if let Err(error) = moved {
            warn!(%error, "dropped clothing files could not be filed away");
        }
        let _ = self
            .work(|store| {
                forget_taking(store);
                Ok(())
            })
            .await;
    }

    /// The files as one upload, imported into the drop folder's project.
    async fn import_drop(
        &self,
        drop: &DropFolder,
        server: &Path,
        files: &[Dropped],
        zip: bool,
    ) -> Result<(), Error> {
        let upload = new_id()?;
        let id = upload.clone();
        let (server, files) = (server.to_path_buf(), files.to_vec());
        self.work(move |store| {
            let tree = ConfinedTree::open(&server)?;
            let uploads = uploads::Uploads::of(store);
            uploads.create(&id).map_err(uploads::to_error)?;
            for file in &files {
                if zip {
                    let bytes = read(&tree, &file.path, uploads::MAX_PART)?;
                    uploads.add_part(&id, 0, &bytes).map_err(uploads::to_error)?;
                    uploads.open_archive(&id).map_err(uploads::to_error)?;
                } else {
                    let bytes = read(&tree, &file.path, uploads::MAX_FILE)?;
                    uploads
                        .add_file(&id, &file.relative, &bytes)
                        .map_err(uploads::to_error)?;
                }
            }
            Ok(())
        })
        .await?;
        let apply = ImportApply {
            pack_id: drop.pack_id.clone(),
            ..ImportApply::default()
        };
        let imported = self.import_upload(None, &drop.project_id, &upload, apply).await;
        if imported.is_err() {
            let id = upload.clone();
            let _ = self
                .work(move |store| uploads::Uploads::of(store).remove(&id).map_err(uploads::to_error))
                .await;
        }
        imported.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree_of(folder: &Path) -> (ConfinedTree, RelativePath) {
        let tree = ConfinedTree::open(folder.parent().unwrap()).unwrap();
        let root = RelativePath::new([folder.file_name().unwrap().to_string_lossy().into_owned()]).unwrap();
        (tree, root)
    }

    fn found(folder: &Path, now: SystemTime) -> Vec<String> {
        let (tree, root) = tree_of(folder);
        settled(&tree, &root, now)
            .into_iter()
            .map(|file| file.relative)
            .collect()
    }

    /// A link to a folder any account may make: a symbolic link on Unix, a junction on Windows.
    fn link_folder(target: &Path, link: &Path) {
        #[cfg(unix)]
        std::os::unix::fs::symlink(target, link).unwrap();
        #[cfg(windows)]
        assert!(
            std::process::Command::new("cmd")
                .arg("/C")
                .arg("mklink")
                .arg("/J")
                .arg(link)
                .arg(target)
                .output()
                .unwrap()
                .status
                .success()
        );
    }

    #[test]
    fn only_files_that_stopped_changing_are_taken_and_filed_folders_are_left_alone() {
        let server = tempfile::tempdir().unwrap();
        let folder = server.path().join("drop");
        std::fs::create_dir_all(folder.join("imported/old")).unwrap();
        std::fs::write(folder.join("imported/old/x.ydd"), b"old").unwrap();
        std::fs::create_dir_all(folder.join("male")).unwrap();
        std::fs::write(folder.join("male/jbib_000_u.ydd"), b"model").unwrap();
        let later = SystemTime::now() + Duration::from_secs(60);

        assert_eq!(found(&folder, later), ["male/jbib_000_u.ydd"]);
        assert_eq!(
            found(&folder, SystemTime::now()).len(),
            0,
            "a file just written waits"
        );
    }

    #[test]
    fn an_sftp_upload_still_open_is_left_to_sftp_however_long_it_waits() {
        let server = tempfile::tempdir().unwrap();
        let folder = server.path().join("drop");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(".observer-upload-ABCDEFGH"), b"half a model").unwrap();
        std::fs::write(folder.join("jbib_000_u.ydd"), b"model").unwrap();

        let later = SystemTime::now() + Duration::from_secs(600);

        assert_eq!(found(&folder, later), ["jbib_000_u.ydd"]);
    }

    #[test]
    fn a_link_in_the_folder_is_never_taken() {
        let server = tempfile::tempdir().unwrap();
        let folder = server.path().join("drop");
        std::fs::create_dir_all(&folder).unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        std::fs::write(elsewhere.path().join("server.cfg"), b"sv_licenseKey secret").unwrap();
        link_folder(elsewhere.path(), &folder.join("male"));

        let later = SystemTime::now() + Duration::from_secs(60);

        assert_eq!(found(&folder, later), Vec::<String>::new());
    }

    #[test]
    fn files_are_never_filed_through_a_link() {
        let server = tempfile::tempdir().unwrap();
        let folder = server.path().join("drop");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("jbib_000_u.ydd"), b"model").unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        link_folder(elsewhere.path(), &folder.join("imported"));
        let (tree, root) = tree_of(&folder);
        let files = settled(&tree, &root, SystemTime::now() + Duration::from_secs(60));

        assert!(file_away(&tree, &root, IMPORTED, "20261207-120000", &files, None).is_err());
        assert!(folder.join("jbib_000_u.ydd").is_file());
        assert_eq!(std::fs::read_dir(elsewhere.path()).unwrap().count(), 0);
    }
}
