//! FXServer's own account, when it runs apart from Observer's: its right to change each server's
//! folder, given once a server's launch settings name the folder and taken back once no server
//! names it. Never on one of Observer's folders, on a folder inside one, or on one that holds one:
//! the account could reach Observer's data, or move it aside.
//!
//! The folders given are kept in the data folder, which the account cannot read, so that the next
//! start and `observer service uninstall` take back what an earlier run gave.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Context;
use observer_app::{Features, Servers};
use observer_domain::features::Feature;
use observer_domain::server::ServerState;
use observer_platform::acl::{self, FolderRight};
use observer_platform::inside;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

use crate::server_run::ServerLine;

#[cfg(windows)]
pub type Grantee = acl::Sid;
#[cfg(target_os = "linux")]
pub type Grantee = acl::Uid;

/// The account as the platform's functions take it: a SID by reference, a user id by value.
#[cfg(windows)]
fn grantee(account: &Grantee) -> &Grantee {
    account
}
#[cfg(target_os = "linux")]
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "the same call reads a SID by reference on Windows"
)]
fn grantee(account: &Grantee) -> Grantee {
    *account
}

/// A right someone took away by hand is given again within this, and a folder made after its
/// launch settings were saved is reached.
const EVERY: Duration = Duration::from_mins(1);

/// A server's folder, given to the account for that server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Given {
    pub server: String,
    pub folder: PathBuf,
}

/// What one pass changes.
#[derive(Debug, Default, PartialEq, Eq)]
struct Changes {
    grant: Vec<Given>,
    /// Folders no server names any longer, whose server still runs from them: taken back once it
    /// stops.
    keep: Vec<Given>,
    revoke: Vec<PathBuf>,
    refused: Vec<PathBuf>,
}

/// From each server's folder, the folders given before, Observer's own paths and the servers
/// whose FXServer runs.
fn changes(wanted: &[Given], granted: &[Given], own: &[PathBuf], running: &[String]) -> Changes {
    let mut changes = Changes::default();
    for given in wanted {
        if overlaps(&given.folder, own) {
            if !changes.refused.iter().any(|listed| same(listed, &given.folder)) {
                changes.refused.push(given.folder.clone());
            }
        } else if !changes
            .grant
            .iter()
            .any(|listed| same(&listed.folder, &given.folder))
        {
            changes.grant.push(given.clone());
        }
    }
    for given in granted {
        if changes.grant.iter().any(|kept| same(&kept.folder, &given.folder)) {
            continue;
        }
        if running.contains(&given.server) {
            changes.keep.push(given.clone());
        } else if !changes.revoke.iter().any(|listed| same(listed, &given.folder)) {
            changes.revoke.push(given.folder.clone());
        }
    }
    changes
        .revoke
        .retain(|folder| !changes.keep.iter().any(|kept| same(&kept.folder, folder)));
    changes
}

/// Whether `folder` is one of `own`, lies inside one, or holds one.
pub fn overlaps(folder: &Path, own: &[PathBuf]) -> bool {
    own.iter()
        .any(|path| inside(folder, path) || inside(path, folder))
}

/// Whether two paths lead to the same folder on this host.
pub fn same(one: &Path, other: &Path) -> bool {
    inside(one, other) && inside(other, one)
}

/// The folder each server's launch settings name: every server's, or the default one's alone
/// when several servers are off.
pub async fn server_folders(servers: &Servers, all: bool) -> anyhow::Result<Vec<Given>> {
    let mut folders = Vec::new();
    for server in servers
        .list(all)
        .await
        .context("cannot list the servers")?
        .servers
    {
        let Some(stored) = servers
            .launch_settings(&server.id)
            .await
            .context("cannot read the launch settings")?
        else {
            continue;
        };
        let folder = std::path::absolute(&stored.settings.data_path)
            .with_context(|| format!("cannot resolve {}", stored.settings.data_path))?;
        folders.push(Given {
            server: server.id,
            folder,
        });
    }
    Ok(folders)
}

/// The folders an earlier run gave, one per line after the server they were given for and a tab;
/// a line of a folder alone was given by the install.
pub fn read_record(record: &Path) -> io::Result<Vec<Given>> {
    match std::fs::read_to_string(record) {
        Ok(text) => Ok(text
            .lines()
            .filter(|line| !line.is_empty())
            .map(|line| match line.split_once('\t') {
                Some((server, folder)) => Given {
                    server: server.to_owned(),
                    folder: PathBuf::from(folder),
                },
                None => Given {
                    server: String::new(),
                    folder: PathBuf::from(line),
                },
            })
            .collect()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// Keeps `given` as the folders given, replacing the record whole; none removes it.
pub fn write_record(record: &Path, given: &[Given]) -> io::Result<()> {
    if given.is_empty() {
        return match std::fs::remove_file(record) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    let mut text = String::new();
    for given in given {
        text.push_str(&given.server);
        text.push('\t');
        text.push_str(&given.folder.to_string_lossy());
        text.push('\n');
    }
    let partial = record.with_extension("partial");
    std::fs::write(&partial, text)?;
    std::fs::rename(&partial, record)
}

/// Linux: the local account FXServer runs as, which only root may switch to, and never root.
#[cfg(target_os = "linux")]
pub fn account(name: &str) -> anyhow::Result<observer_platform::RunAs> {
    if !rustix::process::geteuid().is_root() {
        anyhow::bail!(
            "running FXServer as {name} needs Observer to run as root: `observer service print-unit --fxserver-account` prints the unit that does it"
        );
    }
    let account = acl::Account::local(name)
        .context("cannot read /etc/passwd")?
        .with_context(|| {
            format!(
                "no local account {name}: create it with `sudo useradd --system --user-group --create-home --home-dir /var/lib/{name} --shell /usr/sbin/nologin {name}`"
            )
        })?;
    if account.uid == 0 || account.gid == 0 {
        anyhow::bail!("{name} is root, or in root's group: FXServer would not run apart from Observer");
    }
    info!(account = name, "FXServer runs as its own account");
    Ok(account)
}

/// Linux: who other than root may change `path`: its owner, or anyone its mode lets write.
#[cfg(target_os = "linux")]
fn changed_by_others(path: &Path) -> anyhow::Result<Option<String>> {
    use std::os::unix::fs::MetadataExt;
    let metadata = std::fs::metadata(path).with_context(|| format!("cannot read {}", path.display()))?;
    if metadata.uid() != 0 {
        return Ok(Some(format!("its owner, user {}", metadata.uid())));
    }
    if metadata.mode() & 0o002 != 0 {
        return Ok(Some("everyone".to_owned()));
    }
    if metadata.mode() & 0o020 != 0 && metadata.gid() != 0 {
        return Ok(Some(format!("group {}", metadata.gid())));
    }
    Ok(None)
}

/// Keeps the account's rights on the servers' folders in step with the servers.
#[derive(Clone)]
pub struct FolderRights {
    pub grantee: Grantee,
    pub account: String,
    pub record: PathBuf,
    pub own: Vec<PathBuf>,
    pub servers: Servers,
    pub features: Features,
    /// The servers Observer runs, whose FXServer keeps the folder it started from until it stops.
    pub running: Option<watch::Receiver<Vec<ServerLine>>>,
}

impl FolderRights {
    /// One pass: each server's folder given, the ones no server names any longer taken back.
    pub async fn follow(&self) -> anyhow::Result<()> {
        let wanted = server_folders(&self.servers, self.features.runs(Feature::Servers)).await?;
        let running: Vec<String> = self.running.as_ref().map_or_else(Vec::new, |lines| {
            lines
                .borrow()
                .iter()
                .filter(|line| line.status.borrow().state != ServerState::Stopped)
                .map(|line| line.id.clone())
                .collect()
        });
        let rights = self.clone();
        tokio::task::spawn_blocking(move || rights.apply(&wanted, &running))
            .await
            .context("the pass over the server folders' rights failed")?
    }

    fn apply(&self, wanted: &[Given], running: &[String]) -> anyhow::Result<()> {
        let granted =
            read_record(&self.record).with_context(|| format!("cannot read {}", self.record.display()))?;
        let changes = changes(wanted, &granted, &self.own, running);
        let account = &self.account;
        for folder in &changes.refused {
            warn!(
                folder = %folder.display(),
                "{account} is not given this server folder: it is one of Observer's folders, lies inside one or holds one; keep them apart"
            );
        }
        let mut kept = changes.keep.clone();
        for folder in &changes.revoke {
            if !folder.exists() {
                continue;
            }
            match acl::revoke(folder, grantee(&self.grantee)) {
                Ok(()) => {
                    info!(folder = %folder.display(), "{account} no longer changes this folder: no server names it");
                }
                Err(error) => {
                    warn!(folder = %folder.display(), %error, "cannot take back {account}'s rights");
                    kept.push(Given {
                        server: String::new(),
                        folder: folder.clone(),
                    });
                }
            }
        }
        for given in &changes.grant {
            let folder = &given.folder;
            if !folder.is_dir() {
                continue;
            }
            #[cfg(target_os = "linux")]
            self.pass_to(folder);
            let given_now =
                acl::holds(folder, grantee(&self.grantee), FolderRight::Modify).and_then(|held| {
                    if !held {
                        acl::grant(folder, grantee(&self.grantee), FolderRight::Modify)?;
                        info!(folder = %folder.display(), "{account} may change this server folder");
                    }
                    Ok(())
                });
            match given_now {
                Ok(()) => kept.push(given.clone()),
                Err(error) => {
                    warn!(folder = %folder.display(), %error, "cannot give {account} this server folder");
                }
            }
        }
        write_record(&self.record, &kept).with_context(|| format!("cannot write {}", self.record.display()))
    }

    /// Linux: lets the account pass through each folder above `folder` that would keep it out,
    /// as Windows lets every account pass through a folder it may not read.
    #[cfg(target_os = "linux")]
    fn pass_to(&self, folder: &Path) {
        let account = &self.account;
        let mut above: Vec<&Path> = folder.ancestors().skip(1).collect();
        above.reverse();
        for dir in above {
            match acl::passes(dir, self.grantee) {
                Ok(true) => {}
                Ok(false) => match acl::grant(dir, self.grantee, FolderRight::Traverse) {
                    Ok(()) => {
                        info!(folder = %dir.display(), "{account} may pass through this folder, and nothing else");
                    }
                    Err(error) => warn!(folder = %dir.display(), %error, "cannot let {account} pass through"),
                },
                Err(error) => {
                    warn!(folder = %dir.display(), %error, "cannot tell whether {account} passes through");
                }
            }
        }
    }

    /// Linux: what keeps the account out of Observer's files, set at each start: nothing on the
    /// data folder, the configuration, the executable and a build archive kept elsewhere, but
    /// passage through to the builds' folder, which it may change, since FXServer writes beside
    /// its build. Refuses an executable another account than root may change, which root runs.
    #[cfg(target_os = "linux")]
    pub fn keep_out(&self, own: &[PathBuf], artifacts: &Path) -> anyhow::Result<()> {
        let executable = std::env::current_exe().context("cannot tell where this executable is")?;
        let program_folder = executable.parent().map(Path::to_path_buf);
        for path in [Some(executable.as_path()), program_folder.as_deref()]
            .into_iter()
            .flatten()
        {
            if let Some(writer) = changed_by_others(path)? {
                anyhow::bail!(
                    "{} can be changed by {writer}, and Observer runs it as root: keep Observer where only root can change it, such as /opt/observer",
                    path.display()
                );
            }
        }
        let denied: Vec<PathBuf> = own
            .iter()
            .map(|path| {
                if program_folder.as_deref().is_some_and(|folder| same(folder, path)) {
                    executable.clone()
                } else {
                    path.clone()
                }
            })
            .collect();
        let account = &self.account;
        for path in &denied {
            if path.exists() {
                acl::grant(path, self.grantee, FolderRight::Deny)
                    .with_context(|| format!("cannot keep {account} out of {}", path.display()))?;
            }
        }
        std::fs::create_dir_all(artifacts)
            .with_context(|| format!("cannot create {}", artifacts.display()))?;
        self.pass_to(artifacts);
        // The account may change what lies there: what it put there never keeps Observer from
        // starting, and the next start tries again.
        match acl::grant(artifacts, self.grantee, FolderRight::Modify) {
            Ok(()) => info!("{account} is kept out of Observer's files, and may change the builds' folder"),
            Err(error) => warn!(
                folder = %artifacts.display(),
                %error,
                "{account} is kept out of Observer's files, but not all of the builds' folder is open to it"
            ),
        }
        Ok(())
    }

    /// Follows the servers, their launch settings and the switch of several servers until `stop`.
    pub fn watch(self, stop: CancellationToken) -> JoinHandle<()> {
        let mut registry = self.servers.registry_changes();
        let mut launches = self.servers.launch_changes();
        let mut switches = self.features.running();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    () = stop.cancelled() => return,
                    Ok(()) = registry.changed() => {}
                    Ok(()) = launches.changed() => {}
                    Ok(()) = switches.changed() => {}
                    () = tokio::time::sleep(EVERY) => {}
                }
                if let Err(error) = self.follow().await {
                    warn!("cannot keep FXServer's account's rights on the server folders: {error:#}");
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    #[cfg(windows)]
    const OWN: [&str; 3] = [
        r"C:\Observer\data",
        r"C:\Program Files\Observer",
        r"C:\Observer\observer.toml",
    ];
    #[cfg(unix)]
    const OWN: [&str; 3] = [
        "/srv/observer/data",
        "/opt/observer",
        "/srv/observer/observer.toml",
    ];

    #[cfg(windows)]
    const SERVERS: [&str; 3] = [r"D:\FXServer\main", r"D:\FXServer\test", r"D:\FXServer\old"];
    #[cfg(unix)]
    const SERVERS: [&str; 3] = ["/srv/fivem/main", "/srv/fivem/test", "/srv/fivem/old"];

    fn given(server: &str, folder: &str) -> Given {
        Given {
            server: server.to_owned(),
            folder: PathBuf::from(folder),
        }
    }

    #[test]
    fn each_server_folder_is_given_once_and_one_no_server_names_is_taken_back() {
        let [main, test, old] = SERVERS;
        let wanted = [given("default", main), given("test", test), given("copy", main)];
        let changes = changes(
            &wanted,
            &[given("default", main), given("gone", old)],
            &paths(&OWN),
            &[],
        );

        assert_eq!(
            changes,
            Changes {
                grant: vec![given("default", main), given("test", test)],
                keep: Vec::new(),
                revoke: paths(&[old]),
                refused: Vec::new(),
            }
        );
    }

    #[test]
    fn a_folder_no_server_names_stays_given_while_its_server_still_runs_from_it() {
        let [main, _, old] = SERVERS;
        let wanted = [given("default", main)];
        let granted = [given("default", old)];

        let running = changes(&wanted, &granted, &paths(&OWN), &["default".to_owned()]);
        assert_eq!(running.keep, vec![given("default", old)]);
        assert_eq!(running.revoke, Vec::<PathBuf>::new());

        let stopped = changes(&wanted, &granted, &paths(&OWN), &[]);
        assert_eq!(stopped.keep, Vec::new());
        assert_eq!(stopped.revoke, paths(&[old]));
    }

    #[test]
    fn a_server_folder_that_is_inside_or_holds_one_of_observer_s_is_refused_and_taken_back() {
        let [data, program, config] = OWN;
        let inside_data = Path::new(data).join("server").to_string_lossy().into_owned();
        let holding = Path::new(config).parent().unwrap().to_string_lossy().into_owned();
        let wanted: Vec<Given> = [data, inside_data.as_str(), holding.as_str(), program, SERVERS[0]]
            .iter()
            .map(|folder| given("default", folder))
            .collect();

        let changes = changes(&wanted, &[given("", &holding)], &paths(&OWN), &[]);

        assert_eq!(changes.grant, vec![given("default", SERVERS[0])]);
        assert_eq!(changes.refused, paths(&[data, &inside_data, &holding, program]));
        assert_eq!(changes.revoke, paths(&[&holding]));
    }

    #[cfg(windows)]
    #[test]
    fn folders_compare_as_windows_does_letter_case_aside() {
        assert!(inside(
            Path::new(r"c:\observer\DATA\x"),
            Path::new(r"C:\Observer\data")
        ));
        assert!(!inside(
            Path::new(r"C:\Observer\database"),
            Path::new(r"C:\Observer\data")
        ));
        let changes = changes(
            &[given("default", r"d:\fxserver\MAIN")],
            &[given("default", r"D:\FXServer\main")],
            &[],
            &[],
        );
        assert_eq!(changes.revoke, Vec::<PathBuf>::new());
    }

    #[test]
    fn the_record_keeps_the_folders_given_and_goes_once_none_is() {
        let folder = tempfile::tempdir().unwrap();
        let record = folder.path().join("fxserver-folders.txt");
        assert_eq!(read_record(&record).unwrap(), Vec::new());

        let given_now = [given("default", SERVERS[0]), given("test", SERVERS[1])];
        write_record(&record, &given_now).unwrap();
        assert_eq!(read_record(&record).unwrap(), given_now);
        std::fs::write(&record, format!("{}\n", SERVERS[2])).unwrap();
        assert_eq!(read_record(&record).unwrap(), [given("", SERVERS[2])]);

        write_record(&record, &[]).unwrap();
        assert!(!record.exists());
    }
}
