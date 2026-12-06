//! A build put in place of the server's resource. The next resource is prepared beside the server's
//! folder while FXServer runs: the files the deployed resource already holds are hard-linked from
//! it, the others copied from the build. Before the next start, two renames swap it in, and the
//! resource it replaced is kept whole, to go back to if FXServer does not start the new one.
//!
//! Every folder here lies under `.observer/clothing/<project>/` of the server folder, on the same
//! volume as `resources/`, so that a swap is two renames and never a copy. That folder is outside
//! `resources/`, where FXServer looks for resources.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::build::Manifest;

#[derive(Debug, thiserror::Error)]
pub enum DeployError {
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: io::Error },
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

/// Where a project's resource and its copies lie in the server folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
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
            resource: target,
            prepared: work.join("prepared"),
            previous: work.join("previous"),
            failed: work.join("failed"),
        }
    }
}

/// How a prepared resource was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Prepared {
    /// Files taken from the deployed resource.
    pub linked: u32,
    /// Files copied from the build.
    pub copied: u32,
}

/// Prepares the next resource from `build`: a file the deployed resource holds with the same
/// digest is hard-linked from it, the others come from the build.
pub fn prepare(
    places: &Places,
    build: &Path,
    manifest: &Manifest,
    deployed: Option<&Manifest>,
    cancel: &AtomicBool,
) -> Result<Prepared, DeployError> {
    if places.prepared.exists() {
        fs::remove_dir_all(&places.prepared).map_err(io_error(&places.prepared))?;
    }
    let mut prepared = Prepared::default();
    for (relative, (digest, _)) in &manifest.files {
        if cancel.load(Ordering::Relaxed) {
            return Err(DeployError::Cancelled);
        }
        let to = places.prepared.join(relative);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(io_error(parent))?;
        }
        let same = deployed
            .and_then(|known| known.files.get(relative))
            .is_some_and(|(known, _)| known == digest);
        let current = places.resource.join(relative);
        if same && current.is_file() && fs::hard_link(&current, &to).is_ok() {
            prepared.linked += 1;
            continue;
        }
        let from = build.join(relative);
        if fs::hard_link(&from, &to).is_err() {
            fs::copy(&from, &to).map_err(io_error(&to))?;
        }
        prepared.copied += 1;
    }
    Ok(prepared)
}

/// Swaps the prepared resource in, the deployed one kept as the previous. If the second rename
/// fails, the deployed resource goes back.
pub fn swap(places: &Places) -> Result<(), DeployError> {
    if !places.prepared.is_dir() {
        return Err(DeployError::NothingPrepared);
    }
    if places.previous.exists() {
        fs::remove_dir_all(&places.previous).map_err(io_error(&places.previous))?;
    }
    let had = places.resource.exists();
    if had {
        fs::rename(&places.resource, &places.previous).map_err(io_error(&places.resource))?;
    } else if let Some(parent) = places.resource.parent() {
        fs::create_dir_all(parent).map_err(io_error(parent))?;
    }
    if let Err(source) = fs::rename(&places.prepared, &places.resource) {
        if had {
            let _ = fs::rename(&places.previous, &places.resource);
        }
        return Err(DeployError::Io {
            path: places.resource.clone(),
            source,
        });
    }
    Ok(())
}

/// Puts the previous resource back, the one FXServer did not start set aside.
pub fn roll_back(places: &Places) -> Result<(), DeployError> {
    if !places.previous.is_dir() {
        return Err(DeployError::NothingKept);
    }
    if places.failed.exists() {
        fs::remove_dir_all(&places.failed).map_err(io_error(&places.failed))?;
    }
    if places.resource.exists() {
        fs::rename(&places.resource, &places.failed).map_err(io_error(&places.resource))?;
    }
    fs::rename(&places.previous, &places.resource).map_err(io_error(&places.resource))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(files: &[(&str, &str)]) -> Manifest {
        Manifest {
            files: files
                .iter()
                .map(|(path, digest)| ((*path).to_owned(), ((*digest).to_owned(), 1)))
                .collect(),
        }
    }

    #[test]
    fn a_deployment_keeps_what_did_not_change_and_can_go_back() {
        let server = tempfile::tempdir().expect("a folder");
        let build = tempfile::tempdir().expect("a folder");
        let places = Places::new(server.path(), "[clothes]", "pack", "p1");
        fs::create_dir_all(places.resource.join("stream")).expect("made");
        fs::write(places.resource.join("stream/a.ydd"), "old a").expect("written");
        fs::write(places.resource.join("fxmanifest.lua"), "old").expect("written");
        fs::create_dir_all(build.path().join("stream")).expect("made");
        fs::write(build.path().join("stream/a.ydd"), "old a").expect("written");
        fs::write(build.path().join("fxmanifest.lua"), "new").expect("written");

        let deployed = manifest(&[("stream/a.ydd", "da"), ("fxmanifest.lua", "m1")]);
        let next = manifest(&[("stream/a.ydd", "da"), ("fxmanifest.lua", "m2")]);
        let cancel = AtomicBool::new(false);
        let prepared = prepare(&places, build.path(), &next, Some(&deployed), &cancel).expect("prepared");
        assert_eq!(prepared, Prepared { linked: 1, copied: 1 });

        swap(&places).expect("swapped");
        assert_eq!(
            fs::read_to_string(places.resource.join("fxmanifest.lua")).expect("read"),
            "new"
        );
        assert_eq!(
            fs::read_to_string(places.previous.join("fxmanifest.lua")).expect("read"),
            "old"
        );

        roll_back(&places).expect("rolled back");
        assert_eq!(
            fs::read_to_string(places.resource.join("fxmanifest.lua")).expect("read"),
            "old"
        );
        assert!(places.failed.join("fxmanifest.lua").is_file());
    }
}
