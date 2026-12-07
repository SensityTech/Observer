//! Windows: Observer as a service of the service control manager, as systemd runs it on Linux.
//! `observer service install` creates it to run as `NT SERVICE\Observer`, an account Windows
//! manages, with no password and only the folders it is given; the manager starts it with Windows
//! as `observer service run`, which reports Observer's state and takes the manager's stop.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow, bail};
use observer_app::{Clock, Servers};
use observer_domain::server::ServerStatus;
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

use crate::config::Config;
use crate::shutdown::{EXTEND_BY, EXTEND_EVERY, StopTime};
use crate::{lock, run, update};

pub const NAME: &str = "Observer";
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
}

#[derive(Debug, clap::Args)]
pub struct UninstallArgs {
    /// Print what the removal would do, and change nothing. Needs no administrator.
    #[arg(long)]
    dry_run: bool,
}

#[derive(Debug, Default, clap::Args)]
pub struct ServiceArgs {}

/// What `observer run` gets from the manager: its stops, and where Observer reports its state.
#[derive(Debug)]
pub struct Managed {
    pub stops: Option<ServiceStops>,
    pub report: ServiceReport,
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
    grants: Vec<Grant>,
    /// Unset until the panel's setup names it.
    server: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Grant {
    folder: PathBuf,
    right: FolderRight,
}

impl Plan {
    async fn for_config(config: &Config) -> anyhow::Result<Self> {
        let program = std::env::current_exe().context("cannot tell where this executable is")?;
        let server = server_folder(config).await?;
        Self::new(&program, config, server)
    }

    fn new(program: &Path, config: &Config, server: Option<PathBuf>) -> anyhow::Result<Self> {
        let absolute = |path: &Path| {
            std::path::absolute(path).with_context(|| format!("cannot resolve {}", path.display()))
        };
        let program = absolute(program)?;
        let config_file = absolute(&config.path)?;
        let data_dir = absolute(&config.data_dir)?;
        let server = server.map(|server| absolute(&server)).transpose()?;
        let program_dir = program.parent().unwrap_or(&program).to_path_buf();
        let config_dir = config_file.parent().unwrap_or(&config_file).to_path_buf();

        let mut modify = vec![program_dir, data_dir.clone()];
        modify.extend(server.clone());
        let grants = grants(&modify, &[config_dir]);
        let args = [
            "--config".into(),
            config_file.clone().into(),
            "service".into(),
            "run".into(),
        ]
        .to_vec();
        Ok(Self {
            logs: crate::config::DataPaths::new(data_dir.clone()).logs,
            program,
            config: config_file,
            data_dir,
            args,
            grants,
            server,
        })
    }

    fn definition(&self) -> ServiceDefinition<'_> {
        ServiceDefinition {
            name: NAME,
            display_name: NAME,
            description: DESCRIPTION,
            program: &self.program,
            args: &self.args,
            account: ServiceAccount::Virtual,
            delayed: true,
            preshutdown: PRESHUTDOWN,
            restart_after: RESTART_AFTER,
            privileges: &[],
        }
    }

    /// What the install sets up, as `--dry-run` prints it.
    fn describe(&self, replaces: bool) -> String {
        let mut text = String::new();
        let account = observer_platform::virtual_account(NAME);
        let _ = writeln!(
            text,
            "service:  {NAME}, started with Windows, shortly after the services it needs"
        );
        let _ = writeln!(text, "account:  {account}, which Windows manages: no password");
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
        if self.server.is_none() {
            let _ = writeln!(
                text,
                "note: the server folder is not set yet; once the panel's setup has set it, run `observer service install` again so that {account} may write it"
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
}

/// Each folder once, with the strongest right asked for it: one inside a folder already granted
/// at least as much inherits it.
fn grants(modify: &[PathBuf], read: &[PathBuf]) -> Vec<Grant> {
    let asked = modify
        .iter()
        .map(|folder| (folder, FolderRight::Modify))
        .chain(read.iter().map(|folder| (folder, FolderRight::ReadExecute)));
    let mut grants: Vec<Grant> = Vec::new();
    for (folder, right) in asked {
        let covered = |grant: &Grant| inside(folder, &grant.folder) && at_least(grant.right, right);
        if grants.iter().any(covered) {
            continue;
        }
        grants.retain(|grant| !(inside(&grant.folder, folder) && at_least(right, grant.right)));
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

/// Whether `path` is `folder` or lies inside it, letter case aside as Windows has it.
fn inside(path: &Path, folder: &Path) -> bool {
    let words = |path: &Path| -> Vec<String> {
        path.components()
            .filter(|component| !matches!(component, Component::CurDir))
            .map(|component| component.as_os_str().to_string_lossy().to_lowercase())
            .collect()
    };
    let (path, folder) = (words(path), words(folder));
    path.len() >= folder.len() && path[..folder.len()] == folder[..]
}

/// The server folder the launch settings name, once the setup saved them.
async fn server_folder(config: &Config) -> anyhow::Result<Option<PathBuf>> {
    let paths = config.paths();
    if !paths.database.exists() {
        return Ok(None);
    }
    let db = Database::open_existing(&paths.database, &paths.backups)
        .await
        .with_context(|| format!("cannot open {}", paths.database.display()))?;
    let stored = Servers::new(db.clone(), Clock::system())
        .launch_settings(Servers::DEFAULT)
        .await
        .context("cannot read the launch settings");
    db.close().await?;
    Ok(stored?.map(|stored| PathBuf::from(stored.settings.data_path)))
}

/// `observer service install`.
pub async fn install(config: &Config, args: &InstallArgs) -> anyhow::Result<()> {
    let plan = Plan::for_config(config).await?;
    let installed = observer_platform::query_service(NAME).context("cannot ask Windows for its services")?;
    if args.dry_run {
        println!("`observer service install` would set up:");
        print!("{}", plan.describe(installed.is_some()));
        return Ok(());
    }
    elevated("installing")?;
    print!("{}", plan.describe(installed.is_some()));
    if let Some(installed) = installed {
        remove(&installed).await?;
    }
    // The service would not start while another Observer holds the data folder.
    drop(
        lock::acquire(&plan.data_dir)
            .with_context(|| format!("quit the Observer that runs in {} first", plan.data_dir.display()))?,
    );

    observer_platform::create_service(&plan.definition()).map_err(|error| created(&error))?;
    if let Err(error) = set_up(&plan) {
        let _ = observer_platform::delete_service(NAME);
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

/// The account's rights on the folders, and the event log's source.
fn set_up(plan: &Plan) -> anyhow::Result<()> {
    std::fs::create_dir_all(&plan.data_dir)
        .with_context(|| format!("cannot create {}", plan.data_dir.display()))?;
    let account = observer_platform::virtual_account(NAME);
    let sid = Sid::of_account(&account).with_context(|| format!("cannot find {account}"))?;
    for grant in &plan.grants {
        println!("giving {account} its rights on {}…", grant.folder.display());
        if let Err(error) = acl::grant(&grant.folder, &sid, grant.right) {
            revoke(plan, &sid);
            return Err(error)
                .with_context(|| format!("cannot give {account} its rights on {}", grant.folder.display()));
        }
    }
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
            let account = observer_platform::virtual_account(NAME);
            for grant in &plan.grants {
                println!("take {account}'s rights on {}", grant.folder.display());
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

/// Stops the service, FXServer first, takes its account's rights, and deletes it.
async fn remove(installed: &InstalledService) -> anyhow::Result<()> {
    if installed.state != ServiceState::Stopped {
        println!("stopping the {NAME} service; FXServer stops gracefully first…");
        observer_platform::stop_service(NAME).context("cannot stop the service")?;
        let stopped = wait_for(|state| state == ServiceState::Stopped, STOP_LIMIT).await?;
        if stopped.state != ServiceState::Stopped {
            bail!("the service has not stopped yet; run the command again once it has");
        }
    }
    let account = observer_platform::virtual_account(NAME);
    if let (Some(plan), Ok(sid)) = (installed_plan(installed).await, Sid::of_account(&account)) {
        println!("taking {account}'s rights on Observer's and the server's folders…");
        revoke(&plan, &sid);
    }
    observer_platform::delete_service(NAME).context("cannot delete the service")?;
    if let Err(error) = observer_platform::remove_event_source(NAME) {
        eprintln!("warning: cannot remove Observer from the Application event log: {error}");
    }
    Ok(())
}

/// Takes the account's rights back; a folder that went is passed over.
fn revoke(plan: &Plan, sid: &Sid) {
    for grant in &plan.grants {
        if grant.folder.exists()
            && let Err(error) = acl::revoke(&grant.folder, sid)
        {
            eprintln!(
                "warning: cannot take the service's rights on {}: {error}",
                grant.folder.display()
            );
        }
    }
}

/// The plan the installed service was set up with, from the configuration its command names.
async fn installed_plan(installed: &InstalledService) -> Option<Plan> {
    let config = Config::load(&configured(installed)?).ok()?;
    let server = server_folder(&config).await.ok().flatten();
    let program = PathBuf::from(installed.args.first()?);
    Plan::new(&program, &config, server).ok()
}

/// The configuration the installed service runs with: its `--config`.
fn configured(installed: &InstalledService) -> Option<PathBuf> {
    let at = installed.args.iter().position(|arg| arg == "--config")?;
    installed.args.get(at + 1).map(PathBuf::from)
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
pub async fn run(config: Config, _args: ServiceArgs) -> anyhow::Result<ExitCode> {
    ACTIVE.store(true, Ordering::Relaxed);
    let runtime = tokio::runtime::Handle::current();
    let dispatched = tokio::task::spawn_blocking(move || {
        observer_platform::run_as_service(NAME, move |service| runtime.block_on(serve(config, service)))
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
async fn serve(config: Config, service: Service) -> u32 {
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
    status: watch::Receiver<ServerStatus>,
    closed: CancellationToken,
    asking: Option<JoinHandle<()>>,
}

impl ServiceHost {
    /// Running means the panel answers, not that FXServer is up, as systemd's `READY=1`.
    pub fn start(report: ServiceReport, status: watch::Receiver<ServerStatus>) -> Self {
        report.started.cancel();
        report.status.running();
        info!("the Windows service runs");
        Self {
            report,
            status,
            closed: CancellationToken::new(),
            asking: None,
        }
    }

    pub fn stopping(&mut self) {
        self.report.status.stopping(STOP_WAIT);
        self.asking = Some(tokio::spawn(ask_for_time(
            self.report.status,
            self.status.clone(),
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

/// While resources hold the stop, asks the manager for more time, as Observer asks systemd: see
/// [`StopTime`].
async fn ask_for_time(
    service: ServiceStatus,
    status: watch::Receiver<ServerStatus>,
    closed: CancellationToken,
) {
    let mut time = StopTime::default();
    loop {
        let held = status
            .borrow()
            .stop
            .as_ref()
            .is_some_and(|stop| !stop.holding.is_empty());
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
            Some(PathBuf::from(r"D:\FXServer\server")),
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
            Some(PathBuf::from(r"c:\game servers\observer-data\server")),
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
        );

        assert_eq!(grants, [grant(r"C:\Observer", FolderRight::Modify)]);
    }

    #[test]
    fn the_plan_says_when_the_server_folder_is_still_to_come() {
        let plan = Plan::new(
            Path::new(r"C:\Observer\observer.exe"),
            &config(r"C:\Observer\observer.toml", r"C:\Observer\data"),
            None,
        )
        .unwrap();

        let described = plan.describe(false);
        assert!(
            described.contains(r"account:  NT SERVICE\Observer"),
            "{described}"
        );
        assert!(
            described.contains("the server folder is not set yet"),
            "{described}"
        );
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
