//! Windows: Observer as a service of the service control manager, as systemd runs it on Linux.
//! `observer service install` creates it to run as `NT SERVICE\Observer`, an account Windows
//! manages, with no password and only the folders it is given; the manager starts it with Windows
//! as `observer service run`, which reports Observer's state and takes the manager's stop.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow, bail};
use observer_app::{Clock, Servers};
use observer_platform::account;
use observer_platform::acl::{self, FolderRight, Sid};
use observer_platform::{
    EventKind, InstalledService, Service, ServiceAccount, ServiceControls, ServiceDefinition, ServiceError,
    ServiceState, ServiceStatus, StartType,
};
use observer_store::Database;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tracing::{error, info};

use crate::config::{Config, DataPaths};
use crate::fxserver_rights::{self, Given, overlaps, same};
use crate::server_run::ServerLine;
use crate::shutdown::{EXTEND_BY, EXTEND_EVERY, StopTime, holding};
use crate::{lock, run, update};
use observer_platform::inside;

pub const NAME: &str = "Observer";
/// The account FXServer runs as, apart from Observer, unless the install names another.
const DEFAULT_ACCOUNT: &str = "observer-fxserver";
/// What an account Observer made says of itself, which is how Observer knows it may delete it.
const ACCOUNT_COMMENT: &str = "FXServer, run by Observer's Windows service";
/// What Observer keeps of the system's privileges when FXServer runs as an account of its own:
/// those to start it as that account, and those every process has.
const SYSTEM_PRIVILEGES: [&str; 7] = [
    "SeAssignPrimaryTokenPrivilege",
    "SeIncreaseQuotaPrivilege",
    "SeBackupPrivilege",
    "SeRestorePrivilege",
    "SeChangeNotifyPrivilege",
    "SeCreateGlobalPrivilege",
    "SeImpersonatePrivilege",
];
/// Who may change what a `LocalSystem` service runs: the system, the administrators, and
/// `TrustedInstaller`.
const TRUSTED: [&str; 3] = [
    "S-1-5-18",
    "S-1-5-32-544",
    "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464",
];
/// Everyone, the anonymous, authenticated and interactive users, Users, Guests and Power Users:
/// whoever is in one of these could take the system through the service.
const BROAD: [&str; 7] = [
    "S-1-1-0",
    "S-1-5-7",
    "S-1-5-11",
    "S-1-5-4",
    "S-1-5-32-545",
    "S-1-5-32-546",
    "S-1-5-32-547",
];
const DESCRIPTION: &str = "Runs FXServer and keeps it up, and serves Observer's panel.";
/// How long Windows waits for FXServer to stop as it shuts down.
const PRESHUTDOWN: Duration = Duration::from_mins(2);
/// After a failure, and after Observer installed a release, the manager starts it again.
const RESTART_AFTER: Duration = Duration::from_secs(5);
/// While Observer starts, it tells the manager this often that it moves on.
const STARTING_EVERY: Duration = Duration::from_secs(5);
const STARTING_WAIT: Duration = Duration::from_secs(30);
/// What a stop no resource holds takes, as the systemd unit's `TimeoutStopSec`.
const STOP_WAIT: Duration = Duration::from_secs(45);
/// How long the command line waits for the service to start, and to stop: the longest stop a
/// resource may hold, and what comes after it.
const START_LIMIT: Duration = Duration::from_mins(3);
const STOP_LIMIT: Duration = Duration::from_mins(12);
const POLL: Duration = Duration::from_millis(500);

static ACTIVE: AtomicBool = AtomicBool::new(false);

/// Whether this process is the service, which no one follows on a terminal.
pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

#[derive(Debug, clap::Args)]
pub struct InstallArgs {
    /// Print what the install would do, and change nothing. Needs no administrator.
    #[arg(long)]
    dry_run: bool,
    /// Install the service without starting it: it starts with Windows next time.
    #[arg(long)]
    no_start: bool,
    /// Run FXServer as a local account of its own, apart from Observer, which then runs as the
    /// system: a resource can no longer read Observer's data. Observer creates the account, with a
    /// password nobody types. Without a name, `observer-fxserver`.
    #[arg(long, value_name = "NAME", num_args = 0..=1, default_missing_value = DEFAULT_ACCOUNT)]
    fxserver_account: Option<String>,
}

#[derive(Debug, clap::Args)]
pub struct UninstallArgs {
    /// Print what the removal would do, and change nothing. Needs no administrator.
    #[arg(long)]
    dry_run: bool,
}

#[derive(Debug, Default, clap::Args)]
pub struct ServiceArgs {
    /// The account FXServer runs as, which the install created.
    #[arg(long, value_name = "NAME")]
    fxserver_account: Option<String>,
}

/// What `observer run` gets from the manager: its stops, where Observer reports its state, and the
/// account FXServer runs as.
#[derive(Debug)]
pub struct Managed {
    pub stops: Option<ServiceStops>,
    pub report: ServiceReport,
    pub fxserver_account: Option<String>,
}

#[derive(Debug)]
pub struct ServiceStops {
    pub controls: ServiceControls,
    /// Set once the manager asks for the stop: an error past it must not read as a failure, which
    /// would start the service again.
    pub asked: Arc<AtomicBool>,
}

#[derive(Debug)]
pub struct ServiceReport {
    status: ServiceStatus,
    /// Cancelled once Observer runs, which ends the reports that it is starting.
    started: CancellationToken,
}

/// The service, as the command line installs it from a configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Plan {
    program: PathBuf,
    config: PathBuf,
    data_dir: PathBuf,
    logs: PathBuf,
    args: Vec<OsString>,
    /// FXServer's own account; without one FXServer runs as Observer's.
    fxserver: Option<String>,
    /// The rights of the account that needs them: Observer's when FXServer runs as it; FXServer's
    /// own otherwise, since Observer then runs as the system.
    grants: Vec<Grant>,
    /// Each server's folder, as its launch settings name it: none before the panel's setup.
    servers: Vec<PathBuf>,
    /// The folders launch settings name that are not there: left out, so that the install does
    /// not stop halfway once the installed service is gone.
    missing: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Grant {
    folder: PathBuf,
    right: FolderRight,
}

impl Plan {
    async fn for_config(config: &Config, fxserver: Option<&str>) -> anyhow::Result<Self> {
        let program = std::env::current_exe().context("cannot tell where this executable is")?;
        let (servers, missing) = present(server_folders(config).await?);
        let mut plan = Self::new(&program, config, &servers, fxserver)?;
        plan.missing = missing;
        Ok(plan)
    }

    fn new(
        program: &Path,
        config: &Config,
        servers: &[PathBuf],
        fxserver: Option<&str>,
    ) -> anyhow::Result<Self> {
        let absolute = |path: &Path| {
            std::path::absolute(path).with_context(|| format!("cannot resolve {}", path.display()))
        };
        let program = absolute(program)?;
        let config_file = absolute(&config.path)?;
        let data_dir = absolute(&config.data_dir)?;
        let servers = servers
            .iter()
            .map(|server| absolute(server))
            .collect::<anyhow::Result<Vec<_>>>()?;
        let program_dir = program.parent().unwrap_or(&program).to_path_buf();
        let config_dir = config_file.parent().unwrap_or(&config_file).to_path_buf();
        let paths = DataPaths::new(data_dir.clone());

        let mut args: Vec<OsString> = [
            "--config".into(),
            config_file.clone().into(),
            "service".into(),
            "run".into(),
        ]
        .to_vec();
        let grants = match fxserver {
            None => {
                let mut modify = vec![program_dir, data_dir.clone()];
                modify.extend(servers.iter().cloned());
                grants(&modify, &[config_dir], &[])
            }
            Some(name) => {
                args.extend(["--fxserver-account".into(), name.into()]);
                // FXServer writes its crash dumps and TLS files into its build's folder.
                let mut modify = vec![paths.artifacts.clone()];
                modify.extend(servers.iter().cloned());
                grants(
                    &modify,
                    &[],
                    &[data_dir.clone(), program_dir, config_file.clone()],
                )
            }
        };
        Ok(Self {
            logs: paths.logs,
            program,
            config: config_file,
            data_dir,
            args,
            fxserver: fxserver.map(str::to_owned),
            grants,
            servers,
            missing: Vec::new(),
        })
    }

    /// The account the folders' rights are for.
    fn grantee(&self) -> String {
        match &self.fxserver {
            Some(name) => name.clone(),
            None => observer_platform::virtual_account(NAME),
        }
    }

    fn definition(&self) -> ServiceDefinition<'_> {
        ServiceDefinition {
            name: NAME,
            display_name: NAME,
            description: DESCRIPTION,
            program: &self.program,
            args: &self.args,
            account: if self.fxserver.is_some() {
                ServiceAccount::LocalSystem
            } else {
                ServiceAccount::Virtual
            },
            delayed: true,
            preshutdown: PRESHUTDOWN,
            restart_after: RESTART_AFTER,
            privileges: if self.fxserver.is_some() {
                &SYSTEM_PRIVILEGES
            } else {
                &[]
            },
        }
    }

    /// What the install sets up, as `--dry-run` prints it.
    fn describe(&self, replaces: bool) -> String {
        let mut text = String::new();
        let grantee = self.grantee();
        let _ = writeln!(
            text,
            "service:  {NAME}, started with Windows, shortly after the services it needs"
        );
        match &self.fxserver {
            None => {
                let _ = writeln!(
                    text,
                    "account:  {grantee}, which Windows manages: no password; FXServer runs as it too"
                );
            }
            Some(name) => {
                let _ = writeln!(
                    text,
                    "account:  LocalSystem, with only the privileges it needs to start FXServer as {name}"
                );
                let _ = writeln!(
                    text,
                    "FXServer: {name}, a local account with a password nobody types, kept as an LSA secret; it may log on as a service only, and the sign-in screen leaves it out"
                );
            }
        }
        let _ = writeln!(text, "command:  {}", self.command_line());
        for (index, grant) in self.grants.iter().enumerate() {
            let label = if index == 0 { "rights:" } else { "" };
            let right = match grant.right {
                FolderRight::Modify => "modify",
                FolderRight::ReadExecute => "read",
                FolderRight::Deny => "nothing",
            };
            let _ = writeln!(text, "{label:<9} {right:<7} {}", grant.folder.display());
        }
        if !self.grants.is_empty() {
            let _ = writeln!(text, "          for {grantee}");
        }
        let _ = writeln!(text, "logs:     {}", self.logs.display());
        let _ = writeln!(
            text,
            "          and, when Observer cannot start, the Application event log (source {NAME})"
        );
        if replaces {
            let _ = writeln!(
                text,
                "the {NAME} service installed now is stopped, FXServer first, and replaced"
            );
        }
        for folder in &self.missing {
            let _ = writeln!(
                text,
                "note: {} is not there; once it is, {}",
                folder.display(),
                if self.fxserver.is_some() {
                    "the running service gives it"
                } else {
                    "run `observer service install` again"
                }
            );
        }
        if self.servers.is_empty() {
            let _ = writeln!(
                text,
                "note: no server folder is set yet; once the panel's setup has set it, run `observer service install` again so that {grantee} may write it"
            );
        } else if self.fxserver.is_some() {
            let _ = writeln!(
                text,
                "          while the service runs, {grantee} is given the folder of each server the panel adds, and loses it once no server names it"
            );
        } else {
            let _ = writeln!(
                text,
                "note: a server added in the panel later needs `observer service install` again, so that {grantee} may write its folder"
            );
        }
        text
    }

    fn command_line(&self) -> String {
        std::iter::once(self.program.as_os_str())
            .chain(self.args.iter().map(OsString::as_os_str))
            .map(|word| {
                let word = word.to_string_lossy();
                if word.contains(' ') {
                    format!("\"{word}\"")
                } else {
                    word.into_owned()
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// What keeps FXServer's own account from working, or from being safe: refused as errors,
    /// warned of otherwise.
    fn separation(&self, writers: impl Fn(&Path) -> Vec<Sid>) -> Result<Vec<String>, String> {
        let Some(name) = &self.fxserver else {
            return Ok(Vec::new());
        };
        if !valid_account_name(name) {
            return Err(format!(
                "{name:?} cannot name a Windows account: up to 20 letters, digits, dots, dashes and underscores"
            ));
        }
        let denied: Vec<PathBuf> = self
            .grants
            .iter()
            .filter(|grant| grant.right == FolderRight::Deny)
            .map(|grant| grant.folder.clone())
            .collect();
        if let Some(server) = self.servers.iter().find(|server| overlaps(server, &denied)) {
            return Err(format!(
                "the server folder {} is one of Observer's folders, lies inside one or holds one, which {name} must not reach: keep Observer's folders and the servers' apart",
                server.display()
            ));
        }
        let mut warnings = Vec::new();
        let program_dir = self.program.parent().unwrap_or(&self.program);
        for path in [self.program.as_path(), program_dir] {
            for writer in writers(path) {
                let who = writer.account_name().unwrap_or_else(|| writer.to_string());
                if BROAD.contains(&writer.to_string().as_str()) {
                    return Err(format!(
                        "{} can be changed by {who}, and the service would run what it holds as LocalSystem: keep Observer in a folder only administrators can change, such as C:\\Program Files\\Observer",
                        path.display()
                    ));
                }
                if !TRUSTED.contains(&writer.to_string().as_str()) {
                    warnings.push(format!(
                        "{who} can change {}, and the service runs Observer from it as LocalSystem; a folder only administrators can change, such as C:\\Program Files\\Observer, keeps that from them",
                        path.display()
                    ));
                }
            }
        }
        warnings.dedup();
        Ok(warnings)
    }
}

/// Each folder once, with the strongest right asked for it: one inside a folder already granted
/// at least as much inherits it, unless a folder denied lies between them.
fn grants(modify: &[PathBuf], read: &[PathBuf], deny: &[PathBuf]) -> Vec<Grant> {
    let asked = deny
        .iter()
        .map(|folder| (folder, FolderRight::Deny))
        .chain(modify.iter().map(|folder| (folder, FolderRight::Modify)))
        .chain(read.iter().map(|folder| (folder, FolderRight::ReadExecute)));
    let mut grants: Vec<Grant> = Vec::new();
    for (folder, right) in asked {
        let between = |outer: &Path, inner: &Path| {
            deny.iter()
                .any(|denied| inside(inner, denied) && inside(denied, outer) && !inside(outer, denied))
        };
        let covered = |grant: &Grant| {
            inside(folder, &grant.folder) && at_least(grant.right, right) && !between(&grant.folder, folder)
        };
        if grants.iter().any(covered) {
            continue;
        }
        grants.retain(|grant| {
            !(inside(&grant.folder, folder)
                && at_least(right, grant.right)
                && !between(folder, &grant.folder))
        });
        grants.push(Grant {
            folder: folder.clone(),
            right,
        });
    }
    grants
}

fn at_least(held: FolderRight, asked: FolderRight) -> bool {
    held == asked || (held == FolderRight::Modify && asked == FolderRight::ReadExecute)
}

/// What Windows accepts as a local account's name, kept to what needs no quoting anywhere.
fn valid_account_name(name: &str) -> bool {
    (1..=20).contains(&name.chars().count())
        && !name.starts_with('.')
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "._-".contains(character))
}

/// The folder of each server whose launch settings the setup saved, each once.
async fn server_folders(config: &Config) -> anyhow::Result<Vec<PathBuf>> {
    let paths = config.paths();
    if !paths.database.exists() {
        return Ok(Vec::new());
    }
    let db = Database::open_existing(&paths.database, &paths.backups)
        .await
        .with_context(|| format!("cannot open {}", paths.database.display()))?;
    let given = fxserver_rights::server_folders(&Servers::new(db.clone(), Clock::system()), true).await;
    db.close().await?;
    let mut folders: Vec<PathBuf> = Vec::new();
    for given in given? {
        if !folders.iter().any(|listed| same(listed, &given.folder)) {
            folders.push(given.folder);
        }
    }
    Ok(folders)
}

/// The folders that are there, then those that are not.
fn present(folders: Vec<PathBuf>) -> (Vec<PathBuf>, Vec<PathBuf>) {
    folders.into_iter().partition(|folder| folder.is_dir())
}

/// `observer service install`.
pub async fn install(config: &Config, args: &InstallArgs) -> anyhow::Result<()> {
    let plan = Plan::for_config(config, args.fxserver_account.as_deref()).await?;
    let installed = observer_platform::query_service(NAME).context("cannot ask Windows for its services")?;
    let warnings = plan
        .separation(|path| acl::writers(path).unwrap_or_default())
        .map_err(anyhow::Error::msg)?;
    if let Some(name) = &plan.fxserver
        && let Some(comment) = account::account_comment(name).context("cannot read the local accounts")?
        && comment != ACCOUNT_COMMENT
    {
        bail!("{name} is an account Observer did not make: give FXServer's account another name");
    }
    if args.dry_run {
        println!("`observer service install` would set up:");
        print!("{}", plan.describe(installed.is_some()));
        for warning in &warnings {
            println!("warning: {warning}");
        }
        return Ok(());
    }
    elevated("installing")?;
    print!("{}", plan.describe(installed.is_some()));
    for warning in &warnings {
        eprintln!("warning: {warning}");
    }
    if let Some(installed) = installed {
        remove(&installed).await?;
    }
    // The service would not start while another Observer holds the data folder.
    drop(
        lock::acquire(&plan.data_dir)
            .with_context(|| format!("quit the Observer that runs in {} first", plan.data_dir.display()))?,
    );

    if let Some(name) = &plan.fxserver {
        make_account(name)?;
    }
    if let Err(error) = observer_platform::create_service(&plan.definition()) {
        forget(&plan);
        return Err(created(&error));
    }
    if let Err(error) = set_up(&plan) {
        let _ = observer_platform::delete_service(NAME);
        forget(&plan);
        return Err(error);
    }
    println!("the {NAME} service is installed");
    println!(
        "observer.exe, started in a session while the service runs, opens the panel and keeps an icon for it in the notification area"
    );
    if args.no_start {
        println!("it starts with Windows; `net start {NAME}` starts it now");
        return Ok(());
    }
    println!("starting it…");
    observer_platform::start_service(NAME).context("cannot start the service")?;
    let service = wait_for(|state| state != ServiceState::Starting, START_LIMIT).await?;
    if service.state != ServiceState::Running {
        bail!(
            "the service stopped as it started (code {}); its log is in {}, and the reason in the Application event log",
            service.exit_code,
            plan.logs.display()
        );
    }
    println!("the {NAME} service runs; its log is in {}", plan.logs.display());
    Ok(())
}

/// FXServer's own account, made or given a new password, which only the LSA keeps; it may log on
/// as a service, in no other way, and the sign-in screen leaves it out.
fn make_account(name: &str) -> anyhow::Result<()> {
    let password = account::Secret::generate().context("cannot draw a password")?;
    if account::account_comment(name)?.is_some() {
        println!("giving {name} a new password…");
        account::set_password(name, &password)
            .with_context(|| format!("cannot give {name} a new password"))?;
    } else {
        println!("creating the local account {name}…");
        account::create_account(name, ACCOUNT_COMMENT, &password)
            .with_context(|| format!("cannot create the account {name}"))?;
    }
    account::store_secret(&secret_key(name), Some(&password))
        .context("cannot keep the account's password")?;
    let sid = Sid::of_account(name).with_context(|| format!("cannot find {name}"))?;
    account::add_rights(&sid, &[account::SERVICE_LOGON])
        .and_then(|()| account::add_rights(&sid, &account::DENIED_LOGONS))
        .with_context(|| format!("cannot set how {name} may log on"))?;
    account::hide_from_sign_in(name, true)
        .with_context(|| format!("cannot leave {name} off the sign-in screen"))?;
    Ok(())
}

/// Takes FXServer's own account away again, with its secret, its rights and its profile, if
/// Observer made it.
fn forget(plan: &Plan) {
    let Some(name) = &plan.fxserver else {
        return;
    };
    let ours = account::account_comment(name)
        .ok()
        .flatten()
        .is_some_and(|comment| comment == ACCOUNT_COMMENT);
    if let Ok(sid) = Sid::of_account(name) {
        let _ = account::remove_rights(&sid);
        if ours && let Err(error) = account::delete_profile(&sid) {
            eprintln!("warning: cannot delete {name}'s profile: {error}");
        }
    }
    let _ = account::store_secret(&secret_key(name), None);
    let _ = account::hide_from_sign_in(name, false);
    if ours && let Err(error) = account::delete_account(name) {
        eprintln!("warning: cannot delete the account {name}: {error}");
    }
}

/// Where the LSA keeps the password of FXServer's account: a local secret, which only
/// administrators and the system read.
fn secret_key(account: &str) -> String {
    format!("L$Observer_FXServer_{account}")
}

/// The account's rights on the folders, and the event log's source.
fn set_up(plan: &Plan) -> anyhow::Result<()> {
    std::fs::create_dir_all(DataPaths::new(plan.data_dir.clone()).artifacts)
        .with_context(|| format!("cannot create {}", plan.data_dir.display()))?;
    let grantee = plan.grantee();
    let sid = Sid::of_account(&grantee).with_context(|| format!("cannot find {grantee}"))?;
    for grant in &plan.grants {
        println!("setting {grantee}'s rights on {}…", grant.folder.display());
        if let Err(error) = acl::grant(&grant.folder, &sid, grant.right) {
            revoke(plan, &sid);
            return Err(error)
                .with_context(|| format!("cannot set {grantee}'s rights on {}", grant.folder.display()));
        }
    }
    let record = DataPaths::new(plan.data_dir.clone()).fxserver_folders;
    let given: Vec<Given> = plan
        .servers
        .iter()
        .map(|folder| Given {
            server: String::new(),
            folder: folder.clone(),
        })
        .collect();
    fxserver_rights::write_record(&record, &given)
        .with_context(|| format!("cannot write {}", record.display()))?;
    observer_platform::register_event_source(NAME, &plan.program)
        .context("cannot register Observer in the Application event log")?;
    Ok(())
}

fn created(error: &std::io::Error) -> anyhow::Error {
    // ERROR_SERVICE_MARKED_FOR_DELETE: a window still holds the previous service.
    if error.raw_os_error() == Some(1072) {
        return anyhow!(
            "Windows still holds the previous {NAME} service: close the Services window, then run the command again"
        );
    }
    anyhow!("cannot create the service: {error}")
}

/// `observer service uninstall`.
pub async fn uninstall(args: &UninstallArgs) -> anyhow::Result<()> {
    let Some(installed) =
        observer_platform::query_service(NAME).context("cannot ask Windows for its services")?
    else {
        println!("no {NAME} service is installed");
        return Ok(());
    };
    if args.dry_run {
        println!("`observer service uninstall` would:");
        if installed.state != ServiceState::Stopped {
            println!("stop the {NAME} service, FXServer first");
        }
        if let Some(plan) = installed_plan(&installed).await {
            let grantee = plan.grantee();
            for grant in &plan.grants {
                println!("take {grantee}'s rights on {}", grant.folder.display());
            }
            let record = DataPaths::new(plan.data_dir.clone()).fxserver_folders;
            for given in fxserver_rights::read_record(&record).unwrap_or_default() {
                if !plan.grants.iter().any(|grant| same(&grant.folder, &given.folder)) {
                    println!("take {grantee}'s rights on {}", given.folder.display());
                }
            }
            if let Some(name) = &plan.fxserver {
                println!("delete the account {name}, with its password, its rights and its profile");
            }
        }
        println!("remove the {NAME} service and its event log source");
        return Ok(());
    }
    elevated("removing")?;
    remove(&installed).await?;
    println!("the {NAME} service is removed; Observer's data and the server stay where they are");
    Ok(())
}

/// Stops the service, FXServer first, takes its accounts' rights, and deletes it, and FXServer's
/// own account with it.
async fn remove(installed: &InstalledService) -> anyhow::Result<()> {
    if installed.state != ServiceState::Stopped {
        println!("stopping the {NAME} service; FXServer stops gracefully first…");
        observer_platform::stop_service(NAME).context("cannot stop the service")?;
        let stopped = wait_for(|state| state == ServiceState::Stopped, STOP_LIMIT).await?;
        if stopped.state != ServiceState::Stopped {
            bail!("the service has not stopped yet; run the command again once it has");
        }
    }
    let plan = installed_plan(installed).await;
    if let Some(plan) = &plan {
        let grantee = plan.grantee();
        if let Ok(sid) = Sid::of_account(&grantee) {
            println!("taking {grantee}'s rights on Observer's and the server's folders…");
            revoke(plan, &sid);
        }
    }
    observer_platform::delete_service(NAME).context("cannot delete the service")?;
    if let Err(error) = observer_platform::remove_event_source(NAME) {
        eprintln!("warning: cannot remove Observer from the Application event log: {error}");
    }
    if let Some(plan) = &plan
        && let Some(name) = &plan.fxserver
    {
        println!("deleting the account {name}…");
        forget(plan);
    }
    Ok(())
}

/// Takes the account's rights back, on the plan's folders and on every server folder a run gave;
/// a folder that went is passed over.
fn revoke(plan: &Plan, sid: &Sid) {
    let record = DataPaths::new(plan.data_dir.clone()).fxserver_folders;
    let given = fxserver_rights::read_record(&record).unwrap_or_default();
    let mut folders: Vec<&Path> = plan.grants.iter().map(|grant| grant.folder.as_path()).collect();
    for given in &given {
        if !folders.iter().any(|listed| same(listed, &given.folder)) {
            folders.push(&given.folder);
        }
    }
    for folder in folders {
        if folder.exists()
            && let Err(error) = acl::revoke(folder, sid)
        {
            eprintln!(
                "warning: cannot take the service's rights on {}: {error}",
                folder.display()
            );
        }
    }
    if let Err(error) = fxserver_rights::write_record(&record, &[]) {
        eprintln!("warning: cannot remove {}: {error}", record.display());
    }
}

/// The plan the installed service was set up with, from the configuration its command names.
async fn installed_plan(installed: &InstalledService) -> Option<Plan> {
    let config = Config::load(&configured(installed)?).ok()?;
    let servers = server_folders(&config).await.unwrap_or_default();
    let program = PathBuf::from(installed.args.first()?);
    let fxserver = argument(installed, "--fxserver-account").map(|name| name.to_string_lossy().into_owned());
    Plan::new(&program, &config, &servers, fxserver.as_deref()).ok()
}

/// The configuration the installed service runs with: its `--config`.
fn configured(installed: &InstalledService) -> Option<PathBuf> {
    argument(installed, "--config").map(PathBuf::from)
}

fn argument<'a>(installed: &'a InstalledService, option: &str) -> Option<&'a OsString> {
    let at = installed.args.iter().position(|arg| arg == option)?;
    installed.args.get(at + 1)
}

/// Logs on as FXServer's own account, with the password the install kept.
pub fn log_on(name: &str) -> anyhow::Result<account::Logon> {
    let password = account::read_secret(&secret_key(name))
        .context("cannot read the password of FXServer's account")?
        .with_context(|| format!("no password is kept for {name}: run `observer service install` again"))?;
    let logon =
        account::Logon::service(name, &password).with_context(|| format!("cannot log on as {name}"))?;
    info!(account = name, "FXServer runs as its own account");
    Ok(logon)
}

/// Whether the service runs Observer with this configuration, as `observer.exe` started in a
/// session asks before it opens the data folder: it then only shows the icon that opens the panel.
pub fn runs(config: &Config) -> bool {
    let Ok(Some(service)) = observer_platform::query_service(NAME) else {
        return false;
    };
    if !matches!(service.state, ServiceState::Running | ServiceState::Starting) {
        return false;
    }
    configured(&service).is_some_and(|installed| runs_with(config, &installed))
}

fn runs_with(config: &Config, installed: &Path) -> bool {
    let ours = std::path::absolute(&config.path).unwrap_or_else(|_| config.path.clone());
    inside(&ours, installed) && inside(installed, &ours)
}

/// `observer service status`.
pub fn status(config: &Config) -> anyhow::Result<()> {
    let Some(service) =
        observer_platform::query_service(NAME).context("cannot ask Windows for its services")?
    else {
        println!(
            "no {NAME} service is installed; `observer service install`, from a terminal run as administrator, installs it"
        );
        return Ok(());
    };
    let state = match service.state {
        ServiceState::Running => "running".to_owned(),
        ServiceState::Starting => "starting".to_owned(),
        ServiceState::Stopping => "stopping".to_owned(),
        ServiceState::Stopped if service.exit_code != 0 => {
            format!("stopped, with error {}", service.exit_code)
        }
        ServiceState::Stopped => "stopped".to_owned(),
        ServiceState::Other(state) => format!("in state {state}"),
    };
    let pid = service
        .pid
        .map(|pid| format!(" (process {pid})"))
        .unwrap_or_default();
    println!("service:  {NAME}, {state}{pid}");
    let start = match service.start {
        StartType::Automatic => "with Windows",
        StartType::Manual => "by hand",
        StartType::Disabled => "never: it is disabled",
        StartType::Other(_) => "as Windows decides",
    };
    println!("starts:   {start}");
    println!("account:  {}", service.account);
    println!("command:  {}", service.command_line);
    if let Some(installed) = configured(&service) {
        if let Ok(installed_config) = Config::load(&installed) {
            println!("logs:     {}", installed_config.paths().logs.display());
        }
        if !runs_with(config, &installed) {
            println!("note: it runs {}, not this configuration", installed.display());
        }
    }
    Ok(())
}

fn elevated(doing: &str) -> anyhow::Result<()> {
    if observer_platform::is_elevated().context("cannot tell whether this terminal runs as administrator")? {
        return Ok(());
    }
    bail!(
        "{doing} the Windows service needs an administrator: run the command again from a terminal opened with Run as administrator, or add --dry-run to see what it would do"
    )
}

/// Waits until the service's state is one `done` accepts, or `limit` has passed, then says how it
/// stands.
async fn wait_for(done: impl Fn(ServiceState) -> bool, limit: Duration) -> anyhow::Result<InstalledService> {
    let deadline = Instant::now() + limit;
    loop {
        let service = observer_platform::query_service(NAME)
            .context("cannot ask Windows for the service")?
            .with_context(|| format!("the {NAME} service went away"))?;
        if done(service.state) || Instant::now() >= deadline {
            return Ok(service);
        }
        tokio::time::sleep(POLL).await;
    }
}

/// `observer service run`: Observer as the manager starts it, on a thread the manager gives.
pub async fn run(config: Config, args: ServiceArgs) -> anyhow::Result<ExitCode> {
    ACTIVE.store(true, Ordering::Relaxed);
    let runtime = tokio::runtime::Handle::current();
    let dispatched = tokio::task::spawn_blocking(move || {
        observer_platform::run_as_service(NAME, move |service| {
            runtime.block_on(serve(config, service, args.fxserver_account))
        })
    })
    .await
    .context("the service's thread failed")?;
    match dispatched {
        Ok(()) => Ok(ExitCode::SUCCESS),
        Err(ServiceError::NotAService) => bail!(
            "`observer service run` is how the Windows service manager starts Observer; `observer run` runs it here"
        ),
        Err(error) => Err(error.into()),
    }
}

/// Runs Observer as the service, and says what the manager does next: nothing after a stop, start
/// it again after a failure or once a release is in place.
async fn serve(config: Config, service: Service, fxserver_account: Option<String>) -> u32 {
    let Service { controls, status } = service;
    let started = CancellationToken::new();
    let starting = tokio::spawn(tell_starting(status, started.clone()));
    let asked = Arc::new(AtomicBool::new(false));
    let args = run::RunArgs::service(Managed {
        stops: Some(ServiceStops {
            controls,
            asked: Arc::clone(&asked),
        }),
        report: ServiceReport {
            status,
            started: started.clone(),
        },
        fxserver_account,
    });
    let outcome = run::run(config, args).await;
    started.cancel();
    let _ = starting.await;
    match outcome {
        Ok(run::Exit::Stopped) => 0,
        // The executable is the new release now, or the previous one again.
        Ok(run::Exit::Relaunch(_)) => u32::from(update::RESTART_CODE),
        Err(error) => {
            let text = format!("Observer stopped: {error:#}");
            error!("{text}");
            observer_platform::report_event(NAME, EventKind::Error, &text);
            u32::from(!asked.load(Ordering::Relaxed))
        }
    }
}

async fn tell_starting(status: ServiceStatus, started: CancellationToken) {
    loop {
        tokio::select! {
            () = started.cancelled() => return,
            () = tokio::time::sleep(STARTING_EVERY) => status.starting(STARTING_WAIT),
        }
    }
}

/// What Observer reports to the manager once its panel listens: that it runs, then how long its
/// stop takes.
pub struct ServiceHost {
    report: ServiceReport,
    servers: watch::Receiver<Vec<ServerLine>>,
    closed: CancellationToken,
    asking: Option<JoinHandle<()>>,
}

impl ServiceHost {
    /// Running means the panel answers, not that FXServer is up, as systemd's `READY=1`.
    pub fn start(report: ServiceReport, servers: watch::Receiver<Vec<ServerLine>>) -> Self {
        report.started.cancel();
        report.status.running();
        info!("the Windows service runs");
        Self {
            report,
            servers,
            closed: CancellationToken::new(),
            asking: None,
        }
    }

    pub fn stopping(&mut self) {
        self.report.status.stopping(STOP_WAIT);
        self.asking = Some(tokio::spawn(ask_for_time(
            self.report.status,
            self.servers.clone(),
            self.closed.clone(),
        )));
    }

    pub async fn close(self) {
        self.closed.cancel();
        if let Some(asking) = self.asking {
            let _ = asking.await;
        }
    }
}

/// While resources of any server hold the stop, asks the manager for more time, as Observer asks
/// systemd: see [`StopTime`].
async fn ask_for_time(
    service: ServiceStatus,
    servers: watch::Receiver<Vec<ServerLine>>,
    closed: CancellationToken,
) {
    let mut time = StopTime::default();
    loop {
        let held = !holding(&ServerLine::now(&servers)).is_empty();
        if time.asks(held, Instant::now()) {
            service.stopping(EXTEND_BY);
        }
        tokio::select! {
            () = closed.cancelled() => return,
            () = tokio::time::sleep(EXTEND_EVERY) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(path: &str, data_dir: &str) -> Config {
        Config {
            path: PathBuf::from(path),
            data_dir: PathBuf::from(data_dir),
            ..Config::default()
        }
    }

    fn grant(folder: &str, right: FolderRight) -> Grant {
        Grant {
            folder: PathBuf::from(folder),
            right,
        }
    }

    #[test]
    fn observer_beside_its_configuration_takes_one_folder_and_the_server_another() {
        let plan = Plan::new(
            Path::new(r"C:\Observer\observer.exe"),
            &config(r"C:\Observer\observer.toml", r"C:\Observer\data"),
            &[PathBuf::from(r"D:\FXServer\server")],
            None,
        )
        .unwrap();

        assert_eq!(
            plan.grants,
            [
                grant(r"C:\Observer", FolderRight::Modify),
                grant(r"D:\FXServer\server", FolderRight::Modify),
            ]
        );
        assert_eq!(
            plan.command_line(),
            r"C:\Observer\observer.exe --config C:\Observer\observer.toml service run"
        );
    }

    #[test]
    fn a_configuration_apart_is_only_read_and_a_folder_inside_another_is_not_granted_twice() {
        let plan = Plan::new(
            Path::new(r"C:\Program Files\Observer\observer.exe"),
            &config(r"C:\Game Servers\observer.toml", r"C:\Game Servers\observer-data"),
            &[PathBuf::from(r"c:\game servers\observer-data\server")],
            None,
        )
        .unwrap();

        assert_eq!(
            plan.grants,
            [
                grant(r"C:\Program Files\Observer", FolderRight::Modify),
                grant(r"C:\Game Servers\observer-data", FolderRight::Modify),
                grant(r"C:\Game Servers", FolderRight::ReadExecute),
            ]
        );
        assert_eq!(
            plan.command_line(),
            r#""C:\Program Files\Observer\observer.exe" --config "C:\Game Servers\observer.toml" service run"#
        );
    }

    #[test]
    fn a_wider_folder_asked_later_replaces_the_ones_inside_it() {
        let grants = grants(
            &[PathBuf::from(r"C:\Observer\data"), PathBuf::from(r"C:\Observer")],
            &[PathBuf::from(r"C:\Observer\conf")],
            &[],
        );

        assert_eq!(grants, [grant(r"C:\Observer", FolderRight::Modify)]);
    }

    fn separate(server: &str) -> Plan {
        Plan::new(
            Path::new(r"C:\Program Files\Observer\observer.exe"),
            &config(r"C:\Observer\observer.toml", r"C:\Observer\data"),
            &[PathBuf::from(server)],
            Some("observer-fxserver"),
        )
        .unwrap()
    }

    #[test]
    fn fxserver_on_its_own_account_reaches_the_server_and_the_builds_and_nothing_of_observer() {
        let plan = separate(r"D:\FXServer\server");

        assert_eq!(
            plan.grants,
            [
                grant(r"C:\Observer\data", FolderRight::Deny),
                grant(r"C:\Program Files\Observer", FolderRight::Deny),
                grant(r"C:\Observer\observer.toml", FolderRight::Deny),
                grant(r"C:\Observer\data\artifacts", FolderRight::Modify),
                grant(r"D:\FXServer\server", FolderRight::Modify),
            ]
        );
        assert_eq!(plan.grantee(), "observer-fxserver");
        assert!(
            plan.command_line()
                .ends_with("service run --fxserver-account observer-fxserver"),
            "{}",
            plan.command_line()
        );
        let definition = plan.definition();
        assert_eq!(definition.account, ServiceAccount::LocalSystem);
        assert!(definition.privileges.contains(&"SeAssignPrimaryTokenPrivilege"));
    }

    #[test]
    fn every_server_s_folder_is_given_and_said_to_follow_the_panel() {
        let plan = Plan::new(
            Path::new(r"C:\Program Files\Observer\observer.exe"),
            &config(r"C:\Observer\observer.toml", r"C:\Observer\data"),
            &[PathBuf::from(r"D:\FXServer\main"), PathBuf::from(r"E:\Test")],
            Some("observer-fxserver"),
        )
        .unwrap();

        for server in [r"D:\FXServer\main", r"E:\Test"] {
            assert!(
                plan.grants.contains(&grant(server, FolderRight::Modify)),
                "{server}"
            );
        }
        let described = plan.describe(false);
        assert!(
            described.contains("is given the folder of each server the panel adds"),
            "{described}"
        );
    }

    #[test]
    fn a_server_folder_that_is_not_there_is_left_out_and_said() {
        let there = tempfile::tempdir().unwrap();
        let gone = there.path().join("gone");

        let (servers, missing) = present(vec![there.path().to_path_buf(), gone.clone()]);
        assert_eq!(servers, [there.path().to_path_buf()]);
        assert_eq!(missing, std::slice::from_ref(&gone));

        let mut plan = separate(&there.path().to_string_lossy());
        plan.missing = missing;
        let described = plan.describe(false);
        assert!(
            described.contains(&format!("{} is not there", gone.display())),
            "{described}"
        );
        assert!(described.contains("the running service gives it"), "{described}");
    }

    #[test]
    fn a_folder_inside_a_denied_one_keeps_its_own_right() {
        let grants = grants(
            &[PathBuf::from(r"C:\X"), PathBuf::from(r"C:\X\obs\data\artifacts")],
            &[],
            &[PathBuf::from(r"C:\X\obs")],
        );

        assert_eq!(
            grants,
            [
                grant(r"C:\X\obs", FolderRight::Deny),
                grant(r"C:\X", FolderRight::Modify),
                grant(r"C:\X\obs\data\artifacts", FolderRight::Modify),
            ]
        );
    }

    #[test]
    fn the_separation_refuses_what_would_hand_fxserver_observer_or_the_system() {
        let system = Sid::parse("S-1-5-18").unwrap();
        let users = Sid::parse("S-1-5-32-545").unwrap();
        let someone = Sid::parse("S-1-5-21-1-2-3-1001").unwrap();

        let plan = separate(r"D:\FXServer\server");
        assert_eq!(plan.separation(|_| vec![system.clone()]), Ok(Vec::new()));
        let warned = plan.separation(|_| vec![someone.clone()]).unwrap();
        assert_eq!(warned.len(), 2, "the executable and its folder: {warned:?}");
        let refused = plan.separation(|_| vec![users.clone()]).unwrap_err();
        assert!(refused.contains("only administrators can change"), "{refused}");

        for overlapping in [
            r"c:\observer\data",
            r"C:\Observer\data\server",
            r"C:\Program Files",
        ] {
            let refused = separate(overlapping).separation(|_| Vec::new()).unwrap_err();
            assert!(refused.contains("apart"), "{overlapping}: {refused}");
        }

        let mut badly_named = separate(r"D:\FXServer\server");
        badly_named.fxserver = Some("fx/server".to_owned());
        assert!(badly_named.separation(|_| Vec::new()).is_err());
    }

    #[test]
    fn an_account_name_is_one_windows_takes() {
        assert!(valid_account_name("observer-fxserver"));
        assert!(valid_account_name("fx_server.2"));
        for refused in [
            "",
            ".hidden",
            "fx server",
            r"fx\server",
            "a-name-longer-than-twenty",
        ] {
            assert!(!valid_account_name(refused), "{refused:?}");
        }
    }

    #[test]
    fn the_plan_says_when_the_server_folder_is_still_to_come() {
        let plan = Plan::new(
            Path::new(r"C:\Observer\observer.exe"),
            &config(r"C:\Observer\observer.toml", r"C:\Observer\data"),
            &[],
            None,
        )
        .unwrap();

        let described = plan.describe(false);
        assert!(
            described.contains(r"account:  NT SERVICE\Observer"),
            "{described}"
        );
        assert!(described.contains("no server folder is set yet"), "{described}");
        assert!(!described.contains("replaced"), "{described}");
        assert!(
            plan.describe(true)
                .contains("is stopped, FXServer first, and replaced")
        );
    }

    #[test]
    fn the_installed_configuration_is_the_one_its_command_names() {
        let installed = InstalledService {
            state: ServiceState::Running,
            pid: Some(4120),
            start: StartType::Automatic,
            account: r"NT SERVICE\Observer".to_owned(),
            command_line: String::new(),
            args: [
                r"C:\Observer\observer.exe",
                "--config",
                r"C:\Observer\observer.toml",
                "service",
                "run",
            ]
            .map(OsString::from)
            .to_vec(),
            exit_code: 0,
        };

        assert_eq!(
            configured(&installed),
            Some(PathBuf::from(r"C:\Observer\observer.toml"))
        );
    }

    #[test]
    fn the_event_log_reads_an_entry_as_the_text_reported() {
        assert_eq!(
            observer_platform::own_message("Observer stopped: cannot listen on 0.0.0.0:40125").as_deref(),
            Some("Observer stopped: cannot listen on 0.0.0.0:40125\r\n")
        );
    }
}
