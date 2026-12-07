//! The service as the service control manager keeps it: created, configured, started, stopped,
//! queried and deleted. Everything but a query needs an elevated process.

use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::OsStringExt;
use std::path::Path;
use std::time::Duration;
use std::{io, ptr};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_INSUFFICIENT_BUFFER, ERROR_SERVICE_ALREADY_RUNNING, ERROR_SERVICE_DOES_NOT_EXIST,
    ERROR_SERVICE_NOT_ACTIVE, HANDLE, LocalFree, TRUE,
};
use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows_sys::Win32::Storage::FileSystem::DELETE;
use windows_sys::Win32::System::Services::{
    ChangeServiceConfig2W, CloseServiceHandle, ControlService, CreateServiceW, DeleteService, OpenSCManagerW,
    OpenServiceW, QUERY_SERVICE_CONFIGW, QueryServiceConfigW, QueryServiceStatusEx, SC_ACTION,
    SC_ACTION_RESTART, SC_HANDLE, SC_MANAGER_CONNECT, SC_MANAGER_CREATE_SERVICE, SC_STATUS_PROCESS_INFO,
    SERVICE_ALL_ACCESS, SERVICE_AUTO_START, SERVICE_CONFIG, SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
    SERVICE_CONFIG_DESCRIPTION, SERVICE_CONFIG_FAILURE_ACTIONS, SERVICE_CONFIG_FAILURE_ACTIONS_FLAG,
    SERVICE_CONFIG_PRESHUTDOWN_INFO, SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO,
    SERVICE_CONFIG_SERVICE_SID_INFO, SERVICE_CONTROL_STOP, SERVICE_DELAYED_AUTO_START_INFO,
    SERVICE_DEMAND_START, SERVICE_DESCRIPTIONW, SERVICE_DISABLED, SERVICE_ERROR_NORMAL,
    SERVICE_FAILURE_ACTIONS_FLAG, SERVICE_FAILURE_ACTIONSW, SERVICE_PRESHUTDOWN_INFO, SERVICE_QUERY_CONFIG,
    SERVICE_QUERY_STATUS, SERVICE_REQUIRED_PRIVILEGES_INFOW, SERVICE_RUNNING, SERVICE_SID_INFO,
    SERVICE_SID_TYPE_UNRESTRICTED, SERVICE_START, SERVICE_START_PENDING, SERVICE_STATUS,
    SERVICE_STATUS_PROCESS, SERVICE_STOP, SERVICE_STOP_PENDING, SERVICE_STOPPED, SERVICE_WIN32_OWN_PROCESS,
    StartServiceW,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::Shell::CommandLineToArgvW;

use super::{check, command_line, size_u32};

/// How long the manager waits before it counts the failures again from the first.
const FAILURES_RESET: Duration = Duration::from_hours(24);
/// The recovery repeats its last action for every failure past the list.
const RESTARTS: usize = 3;

/// A service of its own process that starts with Windows.
#[derive(Debug, Clone)]
pub struct ServiceDefinition<'a> {
    pub name: &'a str,
    pub display_name: &'a str,
    pub description: &'a str,
    pub program: &'a Path,
    pub args: &'a [OsString],
    pub account: ServiceAccount,
    /// Starts a little after the services Windows needs first, rather than with them.
    pub delayed: bool,
    /// How long Windows waits for the service to stop as it shuts down.
    pub preshutdown: Duration,
    /// After a failure, which includes a stop with an exit code, the manager starts the service
    /// again this much later.
    pub restart_after: Duration,
    /// The privileges the service keeps of its account's; none listed keeps them all.
    pub privileges: &'a [&'a str],
}

/// The account the service runs as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceAccount {
    LocalSystem,
    /// `NT SERVICE\<name>`: an account of the service's own that Windows manages, with no
    /// password and few rights.
    Virtual,
}

impl ServiceAccount {
    /// What the manager is given: a virtual account takes no password at all, `LocalSystem`
    /// an empty one.
    fn credentials(self, service: &str) -> (String, Option<&'static str>) {
        match self {
            Self::LocalSystem => ("LocalSystem".to_owned(), Some("")),
            Self::Virtual => (virtual_account(service), None),
        }
    }
}

/// The name of the virtual account a service of this name runs as.
pub fn virtual_account(service: &str) -> String {
    format!(r"NT SERVICE\{service}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceState {
    Stopped,
    Starting,
    Running,
    Stopping,
    /// Paused, or a state Windows added since.
    Other(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartType {
    Automatic,
    Manual,
    Disabled,
    Other(u32),
}

/// A service as the manager has it.
#[derive(Debug, Clone)]
pub struct InstalledService {
    pub state: ServiceState,
    pub pid: Option<u32>,
    pub start: StartType,
    pub account: String,
    pub command_line: String,
    /// The command line split as the program reads it, the program first.
    pub args: Vec<OsString>,
    /// The code the service last stopped with: `0`, or its own error code.
    pub exit_code: u32,
}

struct Handle(SC_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle came from the manager and is closed once, here.
        unsafe { CloseServiceHandle(self.0) };
    }
}

fn manager(access: u32) -> io::Result<Handle> {
    // SAFETY: null names ask for the local machine's active database.
    let handle = unsafe { OpenSCManagerW(ptr::null(), ptr::null(), access) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(Handle(handle))
}

/// The service, or `None` when the manager has none of that name.
fn open(manager: &Handle, name: &str, access: u32) -> io::Result<Option<Handle>> {
    let name = wide(name);
    // SAFETY: the manager handle is open and the name NUL-terminated for the call.
    let handle = unsafe { OpenServiceW(manager.0, name.as_ptr(), access) };
    if !handle.is_null() {
        return Ok(Some(Handle(handle)));
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(ERROR_SERVICE_DOES_NOT_EXIST.cast_signed()) {
        return Ok(None);
    }
    Err(error)
}

/// Creates the service, stopped. A service of that name already there is an error: delete it
/// first, so that nothing of its old configuration stays.
pub fn create_service(definition: &ServiceDefinition<'_>) -> io::Result<()> {
    let manager = manager(SC_MANAGER_CONNECT | SC_MANAGER_CREATE_SERVICE)?;
    let name = wide(definition.name);
    let display_name = wide(definition.display_name);
    let binary = binary_path(definition.program, definition.args)?;
    let (account, password) = definition.account.credentials(definition.name);
    let account = wide(&account);
    let password = password.map(wide);
    // SAFETY: every string is NUL-terminated and outlives the call; a null password is what a
    // virtual account takes.
    let handle = unsafe {
        CreateServiceW(
            manager.0,
            name.as_ptr(),
            display_name.as_ptr(),
            SERVICE_ALL_ACCESS,
            SERVICE_WIN32_OWN_PROCESS,
            SERVICE_AUTO_START,
            SERVICE_ERROR_NORMAL,
            binary.as_ptr(),
            ptr::null(),
            ptr::null_mut(),
            ptr::null(),
            account.as_ptr(),
            password.as_ref().map_or(ptr::null(), Vec::as_ptr),
        )
    };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    let service = Handle(handle);
    if let Err(error) = configure(&service, definition) {
        // SAFETY: the handle is open with every right; a half-configured service is not left.
        unsafe { DeleteService(service.0) };
        return Err(error);
    }
    Ok(())
}

fn configure(service: &Handle, definition: &ServiceDefinition<'_>) -> io::Result<()> {
    let mut description = wide(definition.description);
    set(
        service,
        SERVICE_CONFIG_DESCRIPTION,
        &SERVICE_DESCRIPTIONW {
            lpDescription: description.as_mut_ptr(),
        },
    )?;
    set(
        service,
        SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
        &SERVICE_DELAYED_AUTO_START_INFO {
            fDelayedAutostart: definition.delayed.into(),
        },
    )?;
    let mut actions = restarts(definition.restart_after);
    set(
        service,
        SERVICE_CONFIG_FAILURE_ACTIONS,
        &SERVICE_FAILURE_ACTIONSW {
            dwResetPeriod: seconds(FAILURES_RESET),
            lpRebootMsg: ptr::null_mut(),
            lpCommand: ptr::null_mut(),
            cActions: u32::try_from(actions.len()).map_err(io::Error::other)?,
            lpsaActions: actions.as_mut_ptr(),
        },
    )?;
    // An exit with an error code counts as a failure too: it is how Observer asks to be started
    // again once it installed a release.
    set(
        service,
        SERVICE_CONFIG_FAILURE_ACTIONS_FLAG,
        &SERVICE_FAILURE_ACTIONS_FLAG {
            fFailureActionsOnNonCrashFailures: TRUE,
        },
    )?;
    set(
        service,
        SERVICE_CONFIG_PRESHUTDOWN_INFO,
        &SERVICE_PRESHUTDOWN_INFO {
            dwPreshutdownTimeout: millis(definition.preshutdown),
        },
    )?;
    // The service's own SID, `NT SERVICE\<name>`, is in its token, whatever its account.
    set(
        service,
        SERVICE_CONFIG_SERVICE_SID_INFO,
        &SERVICE_SID_INFO {
            dwServiceSidType: SERVICE_SID_TYPE_UNRESTRICTED,
        },
    )?;
    if !definition.privileges.is_empty() {
        let mut privileges = multi_string(definition.privileges);
        set(
            service,
            SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO,
            &SERVICE_REQUIRED_PRIVILEGES_INFOW {
                pmszRequiredPrivileges: privileges.as_mut_ptr(),
            },
        )?;
    }
    Ok(())
}

fn set<T>(service: &Handle, level: SERVICE_CONFIG, info: &T) -> io::Result<()> {
    // SAFETY: `info` is the structure this level takes, and it and what it points to outlive the
    // call; the handle was opened with every right.
    check(unsafe { ChangeServiceConfig2W(service.0, level, ptr::from_ref(info).cast()) })
}

fn restarts(after: Duration) -> Vec<SC_ACTION> {
    vec![
        SC_ACTION {
            Type: SC_ACTION_RESTART,
            Delay: millis(after),
        };
        RESTARTS
    ]
}

/// Starts the service; one already running is left as it is.
pub fn start_service(name: &str) -> io::Result<()> {
    let manager = manager(SC_MANAGER_CONNECT)?;
    let service = open(&manager, name, SERVICE_START)?.ok_or_else(not_found)?;
    // SAFETY: the handle is open with the right to start; no arguments are passed.
    let started = unsafe { StartServiceW(service.0, 0, ptr::null()) };
    if started != 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(ERROR_SERVICE_ALREADY_RUNNING.cast_signed()) {
        return Ok(());
    }
    Err(error)
}

/// Asks the service to stop. Says whether it ran: one already stopped is left as it is.
pub fn stop_service(name: &str) -> io::Result<bool> {
    let manager = manager(SC_MANAGER_CONNECT)?;
    let service = open(&manager, name, SERVICE_STOP)?.ok_or_else(not_found)?;
    let mut status = SERVICE_STATUS::default();
    // SAFETY: the handle is open with the right to stop, and `status` is a valid out structure.
    let sent = unsafe { ControlService(service.0, SERVICE_CONTROL_STOP, &raw mut status) };
    if sent != 0 {
        return Ok(true);
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(ERROR_SERVICE_NOT_ACTIVE.cast_signed()) {
        return Ok(false);
    }
    Err(error)
}

/// Deletes the service, which goes once it has stopped and nothing holds it open (the Services
/// window may). Says whether there was one.
pub fn delete_service(name: &str) -> io::Result<bool> {
    let manager = manager(SC_MANAGER_CONNECT)?;
    let Some(service) = open(&manager, name, DELETE)? else {
        return Ok(false);
    };
    // SAFETY: the handle is open with the right to delete.
    check(unsafe { DeleteService(service.0) })?;
    Ok(true)
}

/// The service as the manager has it, or `None` when there is none of that name. Any account may
/// ask.
pub fn query_service(name: &str) -> io::Result<Option<InstalledService>> {
    let manager = manager(SC_MANAGER_CONNECT)?;
    let Some(service) = open(&manager, name, SERVICE_QUERY_STATUS | SERVICE_QUERY_CONFIG)? else {
        return Ok(None);
    };

    let mut status = SERVICE_STATUS_PROCESS::default();
    let mut needed = 0;
    // SAFETY: the buffer is the structure this level fills, and `needed` a valid out pointer.
    check(unsafe {
        QueryServiceStatusEx(
            service.0,
            SC_STATUS_PROCESS_INFO,
            (&raw mut status).cast(),
            size_u32::<SERVICE_STATUS_PROCESS>(),
            &raw mut needed,
        )
    })?;

    // SAFETY: a null buffer of size 0 only asks for the size, and fails by design.
    unsafe { QueryServiceConfigW(service.0, ptr::null_mut(), 0, &raw mut needed) };
    let error = io::Error::last_os_error();
    if error.raw_os_error() != Some(ERROR_INSUFFICIENT_BUFFER.cast_signed()) {
        return Err(error);
    }
    // The structure points into the rest of the buffer: aligned for it, and long enough.
    let mut buffer = vec![0u64; (needed as usize).div_ceil(size_of::<u64>())];
    let config = buffer.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
    // SAFETY: the buffer is `needed` bytes at least and aligned for the structure.
    check(unsafe { QueryServiceConfigW(service.0, config, needed, &raw mut needed) })?;
    // SAFETY: filled by the call above; its strings are NUL-terminated and live in `buffer`.
    let (start, account, command_line) = unsafe {
        (
            (*config).dwStartType,
            from_wide_ptr((*config).lpServiceStartName),
            from_wide_ptr((*config).lpBinaryPathName),
        )
    };

    Ok(Some(InstalledService {
        state: match status.dwCurrentState {
            SERVICE_STOPPED => ServiceState::Stopped,
            SERVICE_START_PENDING => ServiceState::Starting,
            SERVICE_RUNNING => ServiceState::Running,
            SERVICE_STOP_PENDING => ServiceState::Stopping,
            other => ServiceState::Other(other),
        },
        pid: (status.dwProcessId != 0).then_some(status.dwProcessId),
        start: match start {
            SERVICE_AUTO_START => StartType::Automatic,
            SERVICE_DEMAND_START => StartType::Manual,
            SERVICE_DISABLED => StartType::Disabled,
            other => StartType::Other(other),
        },
        account: account.to_string_lossy().into_owned(),
        args: split_command_line(&command_line),
        command_line: command_line.to_string_lossy().into_owned(),
        exit_code: if status.dwServiceSpecificExitCode != 0 {
            status.dwServiceSpecificExitCode
        } else {
            status.dwWin32ExitCode
        },
    }))
}

/// Whether this process runs with an administrator's full rights, as an elevated terminal does.
pub fn is_elevated() -> io::Result<bool> {
    let mut token: HANDLE = ptr::null_mut();
    // SAFETY: the pseudo handle of this process needs no closing; `token` is a valid out pointer.
    check(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) })?;
    let mut elevation = TOKEN_ELEVATION::default();
    let mut needed = 0;
    // SAFETY: the buffer is the structure this class fills; the token is open until closed below.
    let read = check(unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            (&raw mut elevation).cast(),
            size_u32::<TOKEN_ELEVATION>(),
            &raw mut needed,
        )
    });
    // SAFETY: the token handle was opened above and is closed once.
    unsafe { CloseHandle(token) };
    read?;
    Ok(elevation.TokenIsElevated != 0)
}

/// The command line the manager starts: the program always quoted, an argument when it holds a
/// blank, as the program's C runtime splits it back.
fn binary_path(program: &Path, args: &[OsString]) -> io::Result<Vec<u16>> {
    command_line(program, args)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error.to_string()))
}

/// A command line split as a program's C runtime does.
fn split_command_line(line: &OsStr) -> Vec<OsString> {
    use std::os::windows::ffi::OsStrExt;

    let line: Vec<u16> = line.encode_wide().chain([0]).collect();
    if line.len() == 1 {
        // An empty line would name this executable.
        return Vec::new();
    }
    let mut count = 0;
    // SAFETY: the line is NUL-terminated and outlives the call.
    let words = unsafe { CommandLineToArgvW(line.as_ptr(), &raw mut count) };
    if words.is_null() {
        return Vec::new();
    }
    let count = usize::try_from(count).unwrap_or_default();
    // SAFETY: the call returned `count` NUL-terminated strings, freed below at once.
    let split = (0..count)
        .map(|index| unsafe { from_wide_ptr(*words.add(index)) })
        .collect();
    // SAFETY: the array came from CommandLineToArgvW, which LocalFree releases in one call.
    unsafe { LocalFree(words.cast()) };
    split
}

/// # Safety
///
/// `text` is null or a NUL-terminated string valid for the call.
pub(crate) unsafe fn from_wide_ptr(text: *const u16) -> OsString {
    if text.is_null() {
        return OsString::new();
    }
    let mut length = 0;
    // SAFETY: the caller vouches for a NUL-terminated string; the walk stops at the NUL.
    while unsafe { *text.add(length) } != 0 {
        length += 1;
    }
    // SAFETY: `length` units were just read from it.
    OsString::from_wide(unsafe { std::slice::from_raw_parts(text, length) })
}

/// Strings back to back, each NUL-terminated, the whole ended by one more NUL.
fn multi_string(items: &[&str]) -> Vec<u16> {
    let mut multi: Vec<u16> = items
        .iter()
        .flat_map(|item| item.encode_utf16().chain([0]))
        .collect();
    multi.push(0);
    multi
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn millis(duration: Duration) -> u32 {
    u32::try_from(duration.as_millis()).unwrap_or(u32::MAX)
}

fn seconds(duration: Duration) -> u32 {
    u32::try_from(duration.as_secs()).unwrap_or(u32::MAX)
}

fn not_found() -> io::Error {
    io::Error::from_raw_os_error(ERROR_SERVICE_DOES_NOT_EXIST.cast_signed())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_that_always_runs_is_read_with_its_account_and_command_line() {
        let service = query_service("RpcSs")
            .unwrap()
            .expect("RpcSs runs on every Windows");

        assert_eq!(service.state, ServiceState::Running);
        assert!(service.pid.is_some());
        assert_eq!(service.start, StartType::Automatic);
        assert!(
            service
                .account
                .eq_ignore_ascii_case(r"NT AUTHORITY\NetworkService"),
            "{}",
            service.account
        );
        assert!(service.command_line.to_ascii_lowercase().contains("svchost.exe"));
        assert_eq!(
            service.args.last().map(OsString::as_os_str),
            Some(OsStr::new("-p"))
        );
    }

    #[test]
    fn a_service_nobody_installed_is_none() {
        assert!(
            query_service("ObserverServiceThatDoesNotExist")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn the_elevation_of_this_process_can_be_read() {
        is_elevated().unwrap();
    }

    #[test]
    fn the_binary_path_splits_back_into_the_same_arguments() {
        let args: Vec<OsString> = [
            "--config",
            r"C:\Game Servers\Observer\observer.toml",
            "service",
            "run",
        ]
        .map(OsString::from)
        .to_vec();
        let program = Path::new(r"C:\Program Files\Observer\observer.exe");
        let mut line = binary_path(program, &args).unwrap();
        assert_eq!(line.pop(), Some(0));

        let split = split_command_line(&OsString::from_wide(&line));

        assert_eq!(split[0], program.as_os_str());
        assert_eq!(split[1..], args[..]);
    }

    #[test]
    fn an_empty_command_line_splits_into_nothing() {
        assert_eq!(split_command_line(OsStr::new("")), Vec::<OsString>::new());
    }

    #[test]
    fn the_privileges_are_one_multi_string() {
        let multi = multi_string(&["SeA", "SeB"]);
        assert_eq!(String::from_utf16(&multi).unwrap(), "SeA\0SeB\0\0");
    }

    #[test]
    fn every_failure_restarts_after_the_same_wait() {
        let actions = restarts(Duration::from_secs(5));

        assert_eq!(actions.len(), RESTARTS);
        assert!(
            actions
                .iter()
                .all(|action| action.Type == SC_ACTION_RESTART && action.Delay == 5_000)
        );
    }

    #[test]
    fn a_virtual_account_takes_no_password_and_local_system_an_empty_one() {
        assert_eq!(
            ServiceAccount::Virtual.credentials("Observer"),
            (r"NT SERVICE\Observer".to_owned(), None)
        );
        assert_eq!(
            ServiceAccount::LocalSystem.credentials("Observer"),
            ("LocalSystem".to_owned(), Some(""))
        );
    }
}
