//! The drop folder: a folder of the server, which SFTP reaches, whose files go into a project once
//! they stopped changing. Loose files are imported together, each zip on its own; what came in
//! moves to `imported/<time>/`, what did not to `refused/<time>/` with a `reason.txt`.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use observer_domain::clothing::{DropFolder, ImportApply};
use tracing::{info, warn};

use super::{Clothing, new_id, uploads};
use crate::Error;

/// How long a file must stay unchanged before it is taken: an SFTP upload still writing it changes it.
const SETTLED: Duration = Duration::from_secs(30);
const IMPORTED: &str = "imported";
const REFUSED: &str = "refused";

/// The files of the folder that stopped changing, by their paths below it, outside `imported/`
/// and `refused/`. A link or a junction is never followed nor taken: it could name any file of
/// the host.
fn settled(folder: &Path, now: SystemTime) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(current) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(relative) = path.strip_prefix(folder) else {
                continue;
            };
            let relative = relative.to_string_lossy().replace('\\', "/");
            if relative == IMPORTED || relative == REFUSED {
                continue;
            }
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if metadata.is_dir() {
                pending.push(path);
            } else if metadata.is_file()
                && metadata
                    .modified()
                    .is_ok_and(|modified| now.duration_since(modified).is_ok_and(|age| age >= SETTLED))
            {
                found.push((relative, path));
            }
        }
    }
    found.sort();
    found
}

/// Moves files below `to`, keeping their paths below the folder.
fn file_away(folder: &Path, to: &Path, files: &[(String, PathBuf)], reason: Option<&str>) {
    for (relative, path) in files {
        let target = to.join(relative);
        if let Some(parent) = target.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(error) = std::fs::rename(path, &target) {
            warn!(%error, file = %relative, "a dropped clothing file could not be moved");
        }
    }
    if let Some(reason) = reason {
        let _ = std::fs::create_dir_all(to);
        let _ = std::fs::write(to.join("reason.txt"), reason);
    }
    // Empty folders the files left behind go, the folder itself stays.
    for (relative, _) in files {
        let mut parent = Path::new(relative).parent();
        while let Some(part) = parent.filter(|part| !part.as_os_str().is_empty()) {
            let _ = std::fs::remove_dir(folder.join(part));
            parent = part.parent();
        }
    }
}

fn is_zip(relative: &str) -> bool {
    Path::new(relative)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
}

impl Clothing {
    /// Imports what the drop folder of the settings holds, when there is one.
    pub(super) async fn take_drops(&self) {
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
        if own || !folder.is_dir() {
            return;
        }
        let files = settled(&folder, SystemTime::now());
        if files.is_empty() {
            return;
        }
        let stamp = self.inner.clock.now().strftime("%Y%m%d-%H%M%S").to_string();
        let (zips, loose): (Vec<_>, Vec<_>) = files.into_iter().partition(|(relative, _)| is_zip(relative));
        if !loose.is_empty() {
            self.take_batch(&drop, &folder, &stamp, loose, false).await;
        }
        for zip in zips {
            self.take_batch(&drop, &folder, &stamp, vec![zip], true).await;
        }
    }

    async fn take_batch(
        &self,
        drop: &DropFolder,
        folder: &Path,
        stamp: &str,
        files: Vec<(String, PathBuf)>,
        zip: bool,
    ) {
        let outcome = self.import_drop(drop, &files, zip).await;
        let (to, reason) = match &outcome {
            Ok(()) => {
                info!(files = files.len(), "clothing: dropped files imported");
                (folder.join(IMPORTED).join(stamp), None)
            }
            Err(error) => {
                warn!(%error, files = files.len(), "clothing: dropped files refused");
                (folder.join(REFUSED).join(stamp), Some(error.to_string()))
            }
        };
        let folder = folder.to_path_buf();
        let _ = tokio::task::spawn_blocking(move || file_away(&folder, &to, &files, reason.as_deref())).await;
    }

    /// The files as one upload, imported into the drop folder's project.
    async fn import_drop(
        &self,
        drop: &DropFolder,
        files: &[(String, PathBuf)],
        zip: bool,
    ) -> Result<(), Error> {
        let upload = new_id()?;
        let id = upload.clone();
        let files = files.to_vec();
        self.blocking(move |store| {
            let uploads = uploads::Uploads::of(store);
            uploads.create(&id).map_err(uploads::to_error)?;
            for (relative, path) in &files {
                let bytes = std::fs::read(path)?;
                if zip {
                    uploads.add_part(&id, 0, &bytes).map_err(uploads::to_error)?;
                    uploads.open_archive(&id).map_err(uploads::to_error)?;
                } else {
                    uploads
                        .add_file(&id, relative, &bytes)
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
                .blocking(move |store| uploads::Uploads::of(store).remove(&id).map_err(uploads::to_error))
                .await;
        }
        imported.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_that_stopped_changing_are_taken_and_filed_folders_are_left_alone() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(folder.path().join("imported/old")).unwrap();
        std::fs::write(folder.path().join("imported/old/x.ydd"), b"old").unwrap();
        std::fs::create_dir_all(folder.path().join("male")).unwrap();
        std::fs::write(folder.path().join("male/jbib_000_u.ydd"), b"model").unwrap();
        let later = SystemTime::now() + Duration::from_secs(60);
        let found: Vec<String> = settled(folder.path(), later)
            .into_iter()
            .map(|(relative, _)| relative)
            .collect();
        assert_eq!(found, ["male/jbib_000_u.ydd"]);
        assert_eq!(
            settled(folder.path(), SystemTime::now()).len(),
            0,
            "a file just written waits"
        );
    }

    #[test]
    fn a_link_in_the_folder_is_never_taken() {
        let folder = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        std::fs::write(elsewhere.path().join("server.cfg"), b"sv_licenseKey secret").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(
            elsewhere.path().join("server.cfg"),
            folder.path().join("jbib_000_u.ydd"),
        )
        .unwrap();
        // A junction asks for no privilege, unlike a symbolic link.
        #[cfg(windows)]
        assert!(
            std::process::Command::new("cmd")
                .arg("/C")
                .arg("mklink")
                .arg("/J")
                .arg(folder.path().join("male"))
                .arg(elsewhere.path())
                .output()
                .unwrap()
                .status
                .success()
        );

        let later = SystemTime::now() + Duration::from_secs(60);

        assert_eq!(settled(folder.path(), later), []);
    }
}
