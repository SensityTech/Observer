//! A new server made from nothing: a cfg with the lines FXServer needs to start under Observer, and
//! Observer's example resource as its first resource. Observer writes them in an empty folder, or
//! in one it makes in an existing parent, and nowhere else. Nothing is downloaded: FXServer itself
//! comes from the builds. The cfg has no licence key: the setup's cfg step writes the one the owner
//! gives ([`cfg_edit::with_licence_key`](crate::cfg_edit::with_licence_key)), as in any cfg without one.

use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Component, Path, PathBuf};

use observer_domain::edition::Edition;
use observer_domain::launch::{self, Platform};
use observer_domain::server_data::{NewFolderProblem, NewServerReport, PortProblem};

use crate::{cfg, contract, folders};

/// The cfg a new server starts from, at the root of its folder.
pub const CFG_FILE: &str = "server.cfg";
/// Where the example resource goes: a category, which FXServer walks as it walks `resources/`.
const EXAMPLE_CATEGORY: &str = "resources/[local]";
/// The port of Cfx.re's example cfg.
pub const DEFAULT_PORT: u16 = 30120;
/// The players of Cfx.re's example cfg.
pub const DEFAULT_MAX_CLIENTS: u16 = 48;

#[derive(Debug, thiserror::Error)]
pub enum CreateError {
    #[error("the folder cannot take a new server: {0:?}")]
    Refused(NewFolderProblem),
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Checks `path` as the folder of a new server and `port` as the one its players connect on.
/// `own` are Observer's own folders, `panel` where the panel listens. With `probe`, the system's
/// tables say who listens on the port now.
pub fn check(
    path: &str,
    port: u16,
    own: &[PathBuf],
    panel: Option<SocketAddr>,
    probe: bool,
) -> NewServerReport {
    let path_problem = launch::folder_problem(path, Platform::host());
    let folder = match path_problem {
        Some(_) => Err(NewFolderProblem::InvalidPath),
        None => folder(Path::new(path), own),
    };
    NewServerReport {
        problem: folder.err(),
        path_problem,
        exists: folder.unwrap_or(false),
        port_problem: port_problem(port, panel),
        port_holder: if probe { folders::holder(port, &[]) } else { None },
    }
}

/// Whether players can connect on `port` beside the panel and a txAdmin of the same host.
pub fn port_problem(port: u16, panel: Option<SocketAddr>) -> Option<PortProblem> {
    let endpoint = SocketAddr::from((Ipv4Addr::UNSPECIFIED, port));
    if port == 0 {
        Some(PortProblem::Invalid)
    } else if panel.is_some_and(|panel| cfg::overlaps(endpoint, panel)) {
        Some(PortProblem::Panel)
    } else if cfg::TXADMIN_PORTS.contains(&port) {
        Some(PortProblem::Reserved)
    } else {
        None
    }
}

/// Whether a new server may have `count` players, as FXServer reads `sv_maxclients`.
pub fn max_clients_allowed(count: u16) -> bool {
    cfg::MAX_PLAYERS.contains(&u32::from(count))
}

/// Whether the folder is there and empty, or missing in a folder that is. Links are refused, and
/// so are `.` and `..`: the files go where the path says.
fn folder(folder: &Path, own: &[PathBuf]) -> Result<bool, NewFolderProblem> {
    if folder
        .components()
        .any(|component| matches!(component, Component::CurDir | Component::ParentDir))
    {
        return Err(NewFolderProblem::InvalidPath);
    }
    let (exists, resolved) = match fs::symlink_metadata(folder) {
        Ok(metadata) if metadata.file_type().is_symlink() => return Err(NewFolderProblem::Link),
        Ok(metadata) if !metadata.is_dir() => return Err(NewFolderProblem::NotAFolder),
        Ok(_) => {
            let mut entries = fs::read_dir(folder).map_err(|_| NewFolderProblem::Unreadable)?;
            if entries.next().is_some() {
                return Err(NewFolderProblem::NotEmpty);
            }
            let resolved = fs::canonicalize(folder).map_err(|_| NewFolderProblem::Unreadable)?;
            (true, resolved)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let (Some(parent), Some(name)) = (folder.parent(), folder.file_name()) else {
                return Err(NewFolderProblem::ParentMissing);
            };
            let parent = match fs::metadata(parent) {
                Ok(metadata) if metadata.is_dir() => {
                    fs::canonicalize(parent).map_err(|_| NewFolderProblem::Unreadable)?
                }
                Ok(_) => return Err(NewFolderProblem::ParentMissing),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    return Err(NewFolderProblem::ParentMissing);
                }
                Err(_) => return Err(NewFolderProblem::Unreadable),
            };
            (false, parent.join(name))
        }
        Err(_) => return Err(NewFolderProblem::Unreadable),
    };
    let inside_own = own
        .iter()
        .filter_map(|own| fs::canonicalize(own).ok())
        .any(|own| resolved.starts_with(own));
    if inside_own {
        return Err(NewFolderProblem::InsideObserver);
    }
    Ok(exists)
}

/// What Observer writes for a new server, each file named from its folder with `/`: the example
/// resource, then the cfg.
pub fn files(edition: Edition, port: u16, max_clients: u16) -> Vec<(String, Vec<u8>)> {
    contract::EXAMPLE
        .iter()
        .map(|(name, text)| (format!("{EXAMPLE_CATEGORY}/{name}"), text.as_bytes().to_vec()))
        .chain([(
            CFG_FILE.to_owned(),
            cfg_text(edition, port, max_clients).into_bytes(),
        )])
        .collect()
}

/// The cfg of a new server. OneSync is left out: Observer sets it at each start, from the launch
/// settings. RedM's game is Cfx.re's `set gamename rdr3`; GTA V is FXServer's default.
pub fn cfg_text(edition: Edition, port: u16, max_clients: u16) -> String {
    let program = edition.program().name();
    let game = match edition {
        Edition::Redm => "set gamename rdr3\n\n",
        Edition::FivemLegacy | Edition::FivemEnhanced => "",
    };
    format!(
        "# A new server, written by Observer. {program} runs this file at each start.\n\
         # Observer sets OneSync at each start, from its launch settings: it is not set here.\n\
         # The commands: https://docs.fivem.net/docs/server-manual/server-commands/\n\
         \n\
         {game}\
         endpoint_add_tcp \"0.0.0.0:{port}\"\n\
         endpoint_add_udp \"0.0.0.0:{port}\"\n\
         \n\
         sv_maxclients {max_clients}\n\
         \n\
         # chat comes with {program}'s builds. observer_example prints the events Observer raises:\n\
         # copy what fits into your own resources, then remove it.\n\
         ensure chat\n\
         ensure observer_example\n"
    )
}

/// Writes `files` in the folder `path`, made when missing. Every file and folder is new: nothing
/// that was there is replaced. The folder is checked again first, and on a failure what was
/// written is removed, the folder too when Observer made it.
pub fn create(path: &str, own: &[PathBuf], files: &[(String, Vec<u8>)]) -> Result<(), CreateError> {
    if launch::folder_problem(path, Platform::host()).is_some() {
        return Err(CreateError::Refused(NewFolderProblem::InvalidPath));
    }
    let root = Path::new(path);
    let exists = folder(root, own).map_err(CreateError::Refused)?;
    let mut made = Made::default();
    if !exists {
        fs::create_dir(root).map_err(|error| match error.kind() {
            io::ErrorKind::AlreadyExists => CreateError::Refused(NewFolderProblem::NotEmpty),
            io::ErrorKind::NotFound => CreateError::Refused(NewFolderProblem::ParentMissing),
            _ => CreateError::Io(error),
        })?;
        made.folders.push(root.to_path_buf());
    }
    for (name, bytes) in files {
        if let Err(error) = made.write(root, name, bytes) {
            made.undo();
            return Err(error.into());
        }
    }
    Ok(())
}

/// What a creation wrote, in order, for it to be taken back.
#[derive(Default)]
struct Made {
    folders: Vec<PathBuf>,
    files: Vec<PathBuf>,
}

impl Made {
    fn write(&mut self, root: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
        let mut path = root.to_path_buf();
        let mut parts = name.split('/').peekable();
        while let Some(part) = parts.next() {
            path.push(part);
            if parts.peek().is_none() {
                break;
            }
            match fs::create_dir(&path) {
                Ok(()) => self.folders.push(path.clone()),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists && path.is_dir() => {}
                Err(error) => return Err(error),
            }
        }
        let mut file = OpenOptions::new().write(true).create_new(true).open(&path)?;
        self.files.push(path);
        file.write_all(bytes)?;
        file.sync_all()
    }

    /// Removes the files, then the folders it made, the deepest first. A folder something else
    /// was put in stays.
    fn undo(self) {
        for file in self.files.iter().rev() {
            let _ = fs::remove_file(file);
        }
        for folder in self.folders.iter().rev() {
            let _ = fs::remove_dir(folder);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use observer_domain::launch::OneSync;
    use observer_domain::server_data::{FindingKind, Game, LicenceState};

    use super::*;
    use crate::server_data;

    /// A test fixture, not a real key, as the setup's cfg step would write it.
    const KEY: &str = "cfxk_ObserverLabFixture_k3y";

    fn path(path: &Path) -> &str {
        path.to_str().unwrap()
    }

    fn written(root: &Path) -> BTreeSet<String> {
        fn walk(root: &Path, folder: &Path, found: &mut BTreeSet<String>) {
            for entry in fs::read_dir(folder).unwrap() {
                let entry = entry.unwrap();
                let relative = entry
                    .path()
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                if entry.file_type().unwrap().is_dir() {
                    found.insert(format!("{relative}/"));
                    walk(root, &entry.path(), found);
                } else {
                    found.insert(relative);
                }
            }
        }
        let mut found = BTreeSet::new();
        walk(root, root, &mut found);
        found
    }

    fn create_in(folder: &Path, edition: Edition) -> Result<(), CreateError> {
        create(
            path(folder),
            &[],
            &files(edition, DEFAULT_PORT, DEFAULT_MAX_CLIENTS),
        )
    }

    #[test]
    fn an_empty_folder_takes_the_cfg_and_the_example_resource_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("server-data");
        fs::create_dir(&folder).unwrap();

        create_in(&folder, Edition::FivemLegacy).unwrap();

        assert_eq!(
            written(&folder),
            BTreeSet::from(
                [
                    "resources/",
                    "resources/[local]/",
                    "resources/[local]/observer_example/",
                    "resources/[local]/observer_example/fxmanifest.lua",
                    "resources/[local]/observer_example/server.lua",
                    "server.cfg",
                ]
                .map(str::to_owned)
            )
        );
        assert_eq!(
            fs::read_to_string(folder.join("resources/[local]/observer_example/server.lua")).unwrap(),
            contract::EXAMPLE[1].1
        );
        let report = server_data::check_folder(path(&folder), &dir.path().join("observer-data"));
        assert_eq!(report.problem, None);
        assert_eq!(report.detected_cfg.as_deref(), Some(CFG_FILE));
        assert_eq!(report.resources.unwrap().resources, 1);
    }

    #[test]
    fn a_missing_folder_is_made_in_its_parent_but_never_a_missing_parent() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("server-data");

        create_in(&folder, Edition::FivemLegacy).unwrap();
        assert!(folder.join(CFG_FILE).is_file());

        let deeper = dir.path().join("servers").join("live");
        assert_eq!(
            check(path(&deeper), DEFAULT_PORT, &[], None, false).problem,
            Some(NewFolderProblem::ParentMissing)
        );
        assert!(matches!(
            create_in(&deeper, Edition::FivemLegacy),
            Err(CreateError::Refused(NewFolderProblem::ParentMissing))
        ));
        assert!(!dir.path().join("servers").exists());
    }

    #[test]
    fn a_folder_that_holds_anything_or_is_no_folder_is_refused_and_left_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("live");
        fs::create_dir_all(folder.join("resources")).unwrap();
        fs::write(folder.join("server.cfg"), "ensure chat\n").unwrap();
        let file = dir.path().join("notes.txt");
        fs::write(&file, "").unwrap();
        let hidden = dir.path().join("hidden");
        fs::create_dir(&hidden).unwrap();
        fs::write(hidden.join(".gitkeep"), "").unwrap();

        for (target, problem) in [
            (&folder, NewFolderProblem::NotEmpty),
            (&hidden, NewFolderProblem::NotEmpty),
            (&file, NewFolderProblem::NotAFolder),
        ] {
            assert_eq!(
                check(path(target), DEFAULT_PORT, &[], None, false).problem,
                Some(problem)
            );
            assert!(matches!(
                create_in(target, Edition::FivemLegacy),
                Err(CreateError::Refused(refused)) if refused == problem
            ));
        }
        assert_eq!(
            fs::read_to_string(folder.join("server.cfg")).unwrap(),
            "ensure chat\n"
        );
        assert_eq!(
            written(&folder),
            BTreeSet::from(["resources/".to_owned(), "server.cfg".to_owned()])
        );
        assert_eq!(written(&hidden), BTreeSet::from([".gitkeep".to_owned()]));
    }

    #[test]
    fn observer_s_own_folders_and_paths_with_dots_or_relative_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("observer-data");
        fs::create_dir(&data).unwrap();
        let own = [data.clone()];
        let empty = data.join("artifacts");
        fs::create_dir(&empty).unwrap();

        for target in [data.join("server-data"), empty.clone()] {
            assert_eq!(
                check(path(&target), DEFAULT_PORT, &own, None, false).problem,
                Some(NewFolderProblem::InsideObserver)
            );
            assert!(matches!(
                create(path(&target), &own, &files(Edition::FivemLegacy, 30120, 48)),
                Err(CreateError::Refused(NewFolderProblem::InsideObserver))
            ));
        }
        assert!(!data.join("server-data").exists());
        assert_eq!(written(&empty), BTreeSet::new());

        let dotted = format!(
            "{}{}..{}server-data",
            path(&empty),
            std::path::MAIN_SEPARATOR,
            std::path::MAIN_SEPARATOR
        );
        let report = check(&dotted, DEFAULT_PORT, &own, None, false);
        assert_eq!(report.problem, Some(NewFolderProblem::InvalidPath));
        assert_eq!(report.path_problem, None);

        let relative = check("server-data", DEFAULT_PORT, &own, None, false);
        assert_eq!(relative.problem, Some(NewFolderProblem::InvalidPath));
        assert!(relative.path_problem.is_some());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_an_empty_folder_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("elsewhere");
        fs::create_dir(&target).unwrap();
        let link = dir.path().join("server-data");
        std::os::unix::fs::symlink(&target, &link).unwrap();

        assert_eq!(
            check(path(&link), DEFAULT_PORT, &[], None, false).problem,
            Some(NewFolderProblem::Link)
        );
        assert_eq!(written(&target), BTreeSet::new());
    }

    #[test]
    fn a_failed_write_takes_back_what_it_wrote_and_the_folder_it_made() {
        let dir = tempfile::tempdir().unwrap();
        let made = dir.path().join("made");
        let kept = dir.path().join("kept");
        fs::create_dir(&kept).unwrap();
        let mut twice = files(Edition::FivemLegacy, DEFAULT_PORT, DEFAULT_MAX_CLIENTS);
        twice.push(twice[0].clone());

        for folder in [&made, &kept] {
            assert!(matches!(
                create(path(folder), &[], &twice),
                Err(CreateError::Io(_))
            ));
        }

        assert!(!made.exists());
        assert_eq!(written(&kept), BTreeSet::new());
    }

    #[test]
    fn the_cfg_sets_the_port_and_the_players_and_leaves_onesync_and_the_key_to_the_setup() {
        let legacy = cfg_text(Edition::FivemLegacy, 30125, 64);

        for line in [
            "endpoint_add_tcp \"0.0.0.0:30125\"",
            "endpoint_add_udp \"0.0.0.0:30125\"",
            "sv_maxclients 64",
            "ensure chat",
            "ensure observer_example",
        ] {
            assert!(
                legacy.lines().any(|written| written == line),
                "{line} in\n{legacy}"
            );
        }
        let commands: Vec<&str> = legacy
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .collect();
        assert_eq!(commands.len(), 5, "{legacy}");
        assert!(!legacy.contains("gamename"));
        assert!(!legacy.contains("sv_licenseKey"));
        assert!(
            !commands
                .iter()
                .any(|line| line.to_ascii_lowercase().contains("onesync"))
        );
        assert!(cfg_text(Edition::FivemEnhanced, 30125, 64).contains("cfx-server runs this file"));
        let redm = cfg_text(Edition::Redm, 30125, 64);
        assert!(redm.lines().any(|line| line == "set gamename rdr3"), "{redm}");
    }

    #[test]
    fn the_cfg_of_each_edition_wants_only_its_key_and_once_the_setup_writes_it_passes_without_a_finding() {
        let dir = tempfile::tempdir().unwrap();
        // A build's system resources, as Cfx.re's archives of both programs hold `chat`.
        let system = dir.path().join("build/system_resources");
        fs::create_dir_all(system.join("chat")).unwrap();
        let observer = dir.path().join("observer-data");

        for edition in Edition::ALL {
            let folder = dir.path().join(edition.as_str());
            create(path(&folder), &[], &files(edition, 30125, DEFAULT_MAX_CLIENTS)).unwrap();
            let context = cfg::Context {
                edition,
                panel: Some(SocketAddr::from(([127, 0, 0, 1], 40125))),
                others: Vec::new(),
                onesync: OneSync::On,
                probe_ports: false,
                system_resources: Some(system.clone()),
                follow_outside: false,
                convars: None,
                arguments: Vec::new(),
            };

            let kinds = |report: &observer_domain::server_data::CfgReport| -> Vec<FindingKind> {
                report.findings.iter().map(|finding| finding.kind).collect()
            };

            let keyless = server_data::check_cfg(path(&folder), CFG_FILE, &observer, &context);
            let text = fs::read_to_string(folder.join(CFG_FILE)).unwrap();
            fs::write(
                folder.join(CFG_FILE),
                crate::cfg_edit::with_licence_key(&text, KEY),
            )
            .unwrap();
            let report = server_data::check_cfg(path(&folder), CFG_FILE, &observer, &context);

            assert_eq!((keyless.folder, keyless.problem), (None, None), "{edition:?}");
            assert_eq!(kinds(&keyless), [FindingKind::LicenceMissing], "{edition:?}");
            assert_eq!(kinds(&report), [], "{edition:?}");
            let facts = report.facts.unwrap();
            assert_eq!(facts.licence, LicenceState::Set);
            assert_eq!(facts.max_clients, Some(u32::from(DEFAULT_MAX_CLIENTS)));
            let game = if edition == Edition::Redm {
                Some(Game::Rdr3)
            } else {
                None
            };
            assert_eq!(facts.game, game, "{edition:?}");
        }
    }

    #[test]
    fn a_port_is_refused_at_zero_on_the_panel_s_and_among_txadmin_s() {
        let panel = Some(SocketAddr::from(([127, 0, 0, 1], 40125)));

        assert_eq!(port_problem(0, panel), Some(PortProblem::Invalid));
        assert_eq!(port_problem(40125, panel), Some(PortProblem::Panel));
        assert_eq!(port_problem(40120, panel), Some(PortProblem::Reserved));
        assert_eq!(port_problem(40150, None), Some(PortProblem::Reserved));
        assert_eq!(port_problem(30120, panel), None);
        assert!(max_clients_allowed(1) && max_clients_allowed(2048));
        assert!(!max_clients_allowed(0) && !max_clients_allowed(2049));
    }
}
