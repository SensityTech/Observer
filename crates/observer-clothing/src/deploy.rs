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

/// A file taken away, whether or not it was there.
fn unlink(path: &Path) -> Result<(), DeployError> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(io_error(path)(error)),
        _ => Ok(()),
    }
}

/// Prepares the next resource from `build`: a file the deployed resource holds with the same
/// digest is hard-linked from it, the others come from the build. `held`, what the prepared folder
/// holds from the build prepared before, keeps the files whose digest did not change.
pub fn prepare(
    places: &Places,
    build: &Path,
    manifest: &Manifest,
    deployed: Option<&Manifest>,
    held: Option<&Manifest>,
    cancel: &AtomicBool,
) -> Result<Prepared, DeployError> {
    let held = held.filter(|_| places.prepared.is_dir());
    if held.is_none() && places.prepared.exists() {
        fs::remove_dir_all(&places.prepared).map_err(io_error(&places.prepared))?;
    }
    if let Some(held) = held {
        for relative in held
            .files
            .keys()
            .filter(|relative| !manifest.files.contains_key(*relative))
        {
            unlink(&places.prepared.join(relative))?;
        }
    }
    let files: Vec<(&String, &String)> = manifest
        .files
        .iter()
        .map(|(relative, (digest, _))| (relative, digest))
        .filter(|(relative, digest)| {
            held.and_then(|held| held.files.get(*relative))
                .is_none_or(|(kept, _)| kept != *digest)
        })
        .collect();
    let mut folders: Vec<PathBuf> = files
        .iter()
        .filter_map(|(relative, _)| places.prepared.join(relative).parent().map(Path::to_path_buf))
        .collect();
    folders.sort();
    folders.dedup();
    for folder in &folders {
        fs::create_dir_all(folder).map_err(io_error(folder))?;
    }
    let linked = crate::work::each(&files, |(relative, digest)| {
        if cancel.load(Ordering::Relaxed) {
            return Err(DeployError::Cancelled);
        }
        let to = places.prepared.join(relative);
        unlink(&to)?;
        let same = deployed
            .and_then(|known| known.files.get(*relative))
            .is_some_and(|(known, _)| known == *digest);
        let current = places.resource.join(relative);
        if same && current.is_file() && fs::hard_link(&current, &to).is_ok() {
            return Ok(true);
        }
        let from = build.join(relative);
        if fs::hard_link(&from, &to).is_err() {
            fs::copy(&from, &to).map_err(io_error(&to))?;
        }
        Ok(false)
    });
    let mut prepared = Prepared::default();
    for linked in linked {
        if linked? {
            prepared.linked += 1;
        } else {
            prepared.copied += 1;
        }
    }
    Ok(prepared)
}

/// Swaps the prepared resource in, the deployed one kept as the previous. If the second rename
/// fails, the deployed resource goes back.
pub fn swap(places: &Places) -> Result<(), DeployError> {
    if !places.prepared.is_dir() {
        return Err(DeployError::NothingPrepared);
    }
    let had = places.resource.exists();
    // Without a resource, the previous is the one a swap stopped between its renames set aside.
    if had && places.previous.exists() {
        fs::remove_dir_all(&places.previous).map_err(io_error(&places.previous))?;
    }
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
    #[test]
    fn the_files_of_a_resource_at_a_path_too_long_for_fxserver_on_windows_are_counted() {
        let resource = Path::new(r"C:\servers\deep\server-data\resources\[clothes]\clothes");
        let mut manifest = Manifest::default();
        let short = "stream/mp_m_freemode_01_mp_m_clothes^jbib_000_u.ydd".to_owned();
        let long = format!(
            "stream/{}/jbib/mp_m_freemode_01_mp_m_clothes^jbib_000_u.ydd",
            "x".repeat(200)
        );
        let longer = format!(
            "stream/{}/jbib/mp_m_freemode_01_mp_m_clothes^jbib_diff_000_a_uni.ytd",
            "x".repeat(200)
        );
        for file in [&short, &long, &longer] {
            manifest.files.insert(file.clone(), (String::new(), 0));
        }

        let (count, longest) = too_long_paths(resource, &manifest);

        assert_eq!(count, 2);
        let joined = longer
            .split('/')
            .fold(resource.to_path_buf(), |path, part| path.join(part));
        assert_eq!(longest, joined.as_os_str().len());
        assert!(longest >= PATH_TOO_LONG);
        let only_short = Manifest {
            files: [(short, (String::new(), 0))].into(),
        };
        assert_eq!(too_long_paths(Path::new(r"C:\s"), &only_short), (0, 0));
    }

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
        let prepared =
            prepare(&places, build.path(), &next, Some(&deployed), None, &cancel).expect("prepared");
        assert_eq!(prepared, Prepared { linked: 1, copied: 1 });

        // Prepared again over itself: what did not change stays, a file gone goes, a change comes.
        fs::write(build.path().join("fxmanifest.lua"), "newer").expect("written");
        fs::write(places.prepared.join("stream/gone.ydd"), "gone").expect("written");
        let held = manifest(&[
            ("stream/a.ydd", "da"),
            ("fxmanifest.lua", "m2"),
            ("stream/gone.ydd", "dg"),
        ]);
        let newer = manifest(&[("stream/a.ydd", "da"), ("fxmanifest.lua", "m3")]);
        let again = prepare(
            &places,
            build.path(),
            &newer,
            Some(&deployed),
            Some(&held),
            &cancel,
        )
        .expect("prepared");
        assert_eq!(again, Prepared { linked: 0, copied: 1 }, "only the change");
        assert!(!places.prepared.join("stream/gone.ydd").exists());
        assert_eq!(
            fs::read_to_string(places.prepared.join("fxmanifest.lua")).expect("read"),
            "newer"
        );
        assert_eq!(
            fs::read_to_string(places.prepared.join("stream/a.ydd")).expect("read"),
            "old a"
        );

        swap(&places).expect("swapped");
        assert_eq!(
            fs::read_to_string(places.resource.join("fxmanifest.lua")).expect("read"),
            "newer"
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

    #[test]
    fn a_swap_stopped_between_its_renames_keeps_the_resource_it_set_aside_to_go_back_to() {
        let server = tempfile::tempdir().expect("a folder");
        let places = Places::new(server.path(), "[clothes]", "pack", "p1");
        fs::create_dir_all(&places.previous).expect("made");
        fs::write(places.previous.join("fxmanifest.lua"), "started").expect("written");
        fs::create_dir_all(&places.prepared).expect("made");
        fs::write(places.prepared.join("fxmanifest.lua"), "next").expect("written");

        swap(&places).expect("swapped");

        assert_eq!(
            fs::read_to_string(places.resource.join("fxmanifest.lua")).expect("read"),
            "next"
        );
        roll_back(&places).expect("the resource FXServer last started is still kept");
        assert_eq!(
            fs::read_to_string(places.resource.join("fxmanifest.lua")).expect("read"),
            "started"
        );
    }
}
