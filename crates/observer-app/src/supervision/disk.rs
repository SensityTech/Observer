//! The server's resources read from its folder, for the Resources page while FXServer is stopped.
//! The server tools' index reads them: the `[category]` folders and resource folders the way
//! `ServerResourceList::ScanResources` walks `resources/`, each one's `fxmanifest.lua` or
//! `__resource.lua`, and what the cfg starts replayed as `ServerResources.cpp` runs it. Nothing runs,
//! so none of them is running; the build's `system_resources` are left to FXServer's own list.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use observer_domain::resources::{DiskCfg, DiskProblem, DiskResource, DiskResources, DiskStart};
use observer_domain::tools::ToolNoteKind;
use observer_fxserver::layout::{Flavour, Layout};
use observer_tools::resources::{self as index, CfgStarts, ServerIndex, Starts, Status};

use super::{Supervision, read_launch};
use crate::Error;
use crate::artifacts::builds_root;

/// As many as the running server's list gives.
const MAX_LISTED: usize = 5000;

fn refused(problem: DiskProblem) -> DiskResources {
    DiskResources {
        problem: Some(problem),
        resources: Vec::new(),
        truncated: false,
        cfg: DiskCfg::Read,
        missing: Vec::new(),
    }
}

impl Supervision {
    /// The server folder's resources and what its cfg starts, as FXServer would find them at its
    /// next start.
    pub async fn resources_on_disk(&self) -> Result<DiskResources, Error> {
        let (stored, state) = read_launch(&self.inner.db, &self.inner.server).await?;
        let Some(stored) = stored else {
            return Ok(refused(DiskProblem::LaunchNotConfigured));
        };
        let program = stored.settings.edition.program();
        let system = state.selected.and_then(|build| {
            let folder = builds_root(&self.inner.artifacts, program).join(build.to_string());
            Some(Layout::of(folder, Flavour::HOST, program)?.system_resources())
        });
        let folder = PathBuf::from(&stored.settings.data_path);
        let (cfg, edition) = (stored.settings.cfg_file, stored.settings.edition);
        tokio::task::spawn_blocking(move || read(&folder, &cfg, edition, system.as_deref()))
            .await
            .map_err(std::io::Error::other)
            .map_err(Error::from)
    }
}

fn read(
    folder: &Path,
    cfg_file: &str,
    edition: observer_domain::edition::Edition,
    system: Option<&Path>,
) -> DiskResources {
    let known_system = system.is_some();
    let (starts, cfg) = match index::scan_cfg(folder, cfg_file, edition, system.map(Path::to_path_buf)) {
        Ok(scan) => {
            let cfg = if scan.resource_commands_complete {
                DiskCfg::Read
            } else {
                DiskCfg::Incomplete
            };
            (Starts::from_scan(&scan, system), cfg)
        }
        Err(_) => (Starts::Cfg(CfgStarts::default()), DiskCfg::Unreadable),
    };
    let Ok(index) = ServerIndex::resources_only(folder, edition, &starts, &AtomicBool::new(false)) else {
        return refused(DiskProblem::FolderUnreadable);
    };
    if !index.supported() {
        return refused(DiskProblem::UnsupportedGame);
    }
    let notes = index.notes().0;
    // The cfg starts these, and FXServer refuses their manifest as it does.
    let refused_starts: HashSet<&str> = notes
        .iter()
        .filter(|note| note.kind == ToolNoteKind::ManifestRefused)
        .filter_map(|note| note.resource.as_deref())
        .collect();
    let mut resources: Vec<DiskResource> = index
        .resources()
        .iter()
        .map(|resource| DiskResource {
            name: resource.name.clone(),
            folder: resource.categories.join("/"),
            version: resource
                .manifest
                .manifest()
                .and_then(|manifest| manifest.version.as_ref())
                .map(|version| version.value.clone()),
            start: match resource.status {
                Status::Started => DiskStart::Starts,
                Status::Stopped if refused_starts.contains(resource.name.as_str()) => DiskStart::Refused,
                Status::Stopped => DiskStart::NotStarted,
                Status::Refused => DiskStart::Refused,
                Status::NoManifest => DiskStart::NoManifest,
                Status::Duplicate => DiskStart::Duplicate,
            },
        })
        .collect();
    resources.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.folder.cmp(&b.folder))
    });
    let truncated = resources.len() > MAX_LISTED;
    resources.truncate(MAX_LISTED);
    // Without the build, a name only it holds would read as missing.
    let mut missing: Vec<String> = if known_system && cfg != DiskCfg::Unreadable {
        notes
            .iter()
            .filter(|note| note.kind == ToolNoteKind::MissingResource)
            .filter_map(|note| note.detail.clone())
            .collect()
    } else {
        Vec::new()
    };
    missing.sort_unstable();
    missing.dedup();
    DiskResources {
        problem: None,
        resources,
        truncated,
        cfg,
        missing,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use observer_domain::edition::Edition;

    use super::*;

    fn resource(folder: &Path, path: &str, manifest: Option<&str>) {
        let dir = folder.join("resources").join(path);
        fs::create_dir_all(&dir).unwrap();
        if let Some(manifest) = manifest {
            fs::write(dir.join("fxmanifest.lua"), manifest).unwrap();
        }
    }

    const MANIFEST: &str = "fx_version 'cerulean'\ngame 'gta5'\nversion '1.4.2'\n";

    #[test]
    fn the_folder_reads_as_fxserver_would_find_it_with_what_the_cfg_starts() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        resource(folder, "[core]/[ox]/ox_lib", Some(MANIFEST));
        resource(
            folder,
            "[core]/es_extended",
            Some("fx_version 'cerulean'\ngame 'gta5'\n"),
        );
        resource(
            folder,
            "garage",
            Some("fx_version 'cerulean'\ngame 'gta5'\ndependency 'ox_lib'\n"),
        );
        resource(folder, "old_map", Some("fx_version 'cerulean'\ngame 'gta5'\n"));
        resource(folder, "notes", None);
        resource(folder, "[maps]/garage", Some(MANIFEST));
        resource(folder, "future", Some("fx_version 'zephyr'\ngame 'gta5'\n"));
        fs::write(
            folder.join("server.cfg"),
            "ensure [core]\nensure garage\nensure future\nensure gone\n",
        )
        .unwrap();

        let read = read(folder, "server.cfg", Edition::FivemLegacy, None);

        assert_eq!(read.problem, None);
        assert_eq!(read.cfg, DiskCfg::Read);
        let found: Vec<(&str, &str, Option<&str>, DiskStart)> = read
            .resources
            .iter()
            .map(|resource| {
                (
                    resource.name.as_str(),
                    resource.folder.as_str(),
                    resource.version.as_deref(),
                    resource.start,
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                ("es_extended", "[core]", None, DiskStart::Starts),
                ("future", "", None, DiskStart::Refused),
                ("garage", "", None, DiskStart::Starts),
                ("garage", "[maps]", None, DiskStart::Duplicate),
                ("notes", "", None, DiskStart::NoManifest),
                ("old_map", "", None, DiskStart::NotStarted),
                ("ox_lib", "[core]/[ox]", Some("1.4.2"), DiskStart::Starts),
            ]
        );
        assert!(
            read.missing.is_empty(),
            "the build is not known: nothing is called missing"
        );
    }

    #[test]
    fn a_cfg_that_cannot_be_read_starts_nothing_and_says_so() {
        let dir = tempfile::tempdir().unwrap();
        resource(dir.path(), "ox_lib", Some(MANIFEST));

        let read = read(dir.path(), "missing.cfg", Edition::FivemLegacy, None);

        assert_eq!(read.cfg, DiskCfg::Unreadable);
        assert_eq!(read.resources[0].start, DiskStart::NotStarted);
    }

    #[test]
    fn with_the_build_known_a_name_no_folder_holds_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let system = dir.path().join("system_resources");
        fs::create_dir_all(system.join("chat")).unwrap();
        resource(dir.path(), "ox_lib", Some(MANIFEST));
        fs::write(
            dir.path().join("server.cfg"),
            "ensure chat\nensure ox_lib\nensure gone\n",
        )
        .unwrap();

        let read = read(dir.path(), "server.cfg", Edition::FivemLegacy, Some(&system));

        assert_eq!(read.missing, ["gone"]);
        assert_eq!(read.resources[0].start, DiskStart::Starts);
    }

    #[test]
    fn a_folder_that_cannot_be_read_is_said() {
        let dir = tempfile::tempdir().unwrap();

        let read = read(
            &dir.path().join("nowhere"),
            "server.cfg",
            Edition::FivemLegacy,
            None,
        );

        assert_eq!(read.problem, Some(DiskProblem::FolderUnreadable));
    }
}
