//! Observer run by the Windows service control manager: the dispatcher that hands it the service's
//! thread, the stops the manager asks for, and the state reported back. Installing, querying and
//! removing the service is `scm.rs`'s.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use std::{io, ptr};

use tokio::sync::mpsc;
use windows_sys::Win32::Foundation::{
    ERROR_CALL_NOT_IMPLEMENTED, ERROR_FAILED_SERVICE_CONTROLLER_CONNECT, ERROR_SERVICE_SPECIFIC_ERROR,
    NO_ERROR,
};
use windows_sys::Win32::System::Services::{
    RegisterServiceCtrlHandlerExW, SERVICE_ACCEPT_PRESHUTDOWN, SERVICE_ACCEPT_STOP,
    SERVICE_CONTROL_INTERROGATE, SERVICE_CONTROL_PRESHUTDOWN, SERVICE_CONTROL_STOP, SERVICE_RUNNING,
    SERVICE_START_PENDING, SERVICE_STATUS, SERVICE_STATUS_CURRENT_STATE, SERVICE_STOP_PENDING,
    SERVICE_STOPPED, SERVICE_TABLE_ENTRYW, SERVICE_WIN32_OWN_PROCESS, SetServiceStatus,
    StartServiceCtrlDispatcherW,
};
use windows_sys::core::PWSTR;

/// What the manager waits for a first sign of progress as the service starts.
const START_WAIT: Duration = Duration::from_secs(30);
/// What the manager waits for after a stop request, until Observer reports its own wait.
const STOP_WAIT: Duration = Duration::from_secs(30);

/// What the service control manager asks of the running service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceControl {
    /// Someone stopped the service.
    Stop,
    /// Windows is shutting down: it waits for the service up to its preshutdown time.
    Shutdown,
}

#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error("this process was not started by the Windows service control manager")]
    NotAService,
    #[error("the Windows service control manager refused the service: {0}")]
    Dispatcher(#[source] io::Error),
}

/// What the service runs with: the manager's requests, and where its state is reported.
pub struct Service {
    pub controls: ServiceControls,
    pub status: ServiceStatus,
}

#[derive(Debug)]
pub struct ServiceControls {
    requests: mpsc::UnboundedReceiver<ServiceControl>,
}

impl ServiceControls {
    pub async fn next(&mut self) -> Option<ServiceControl> {
        self.requests.recv().await
    }
}

/// Reports the service's state to the manager. Every report is a call the manager takes at once.
#[derive(Debug, Clone, Copy)]
pub struct ServiceStatus(());

impl ServiceStatus {
    /// Still starting: the manager waits `wait` more for the next report.
    pub fn starting(self, wait: Duration) {
        report(SERVICE_START_PENDING, wait, 0);
    }

    /// Started: from now on the manager may ask for a stop.
    pub fn running(self) {
        report(SERVICE_RUNNING, Duration::ZERO, 0);
    }

    /// Stopping: the manager waits `wait` more for the next report.
    pub fn stopping(self, wait: Duration) {
        report(SERVICE_STOP_PENDING, wait, 0);
    }
}

type Main = Box<dyn FnOnce(Service) -> u32 + Send>;

static MAIN: Mutex<Option<(Vec<u16>, Main)>> = Mutex::new(None);
static CONTROLS: Mutex<Option<mpsc::UnboundedSender<ServiceControl>>> = Mutex::new(None);
static REPORTER: Mutex<Option<Reporter>> = Mutex::new(None);

/// Runs `main` as the service `name` on the thread the manager gives it, and returns once it has
/// stopped. `main` returns the service's exit code: 0 for a stop, anything else for a failure,
/// which the manager acts on as the service's recovery says.
pub fn run_as_service(
    name: &str,
    main: impl FnOnce(Service) -> u32 + Send + 'static,
) -> Result<(), ServiceError> {
    let mut table_name = wide(name);
    *lock(&MAIN) = Some((wide(name), Box::new(main)));
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: table_name.as_mut_ptr(),
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW {
            lpServiceName: ptr::null_mut(),
            lpServiceProc: None,
        },
    ];
    // SAFETY: the table ends with a null entry, and it and the name it points to outlive the call,
    // which returns once the service has stopped.
    let dispatched = unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) };
    lock(&MAIN).take();
    if dispatched != 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(ERROR_FAILED_SERVICE_CONTROLLER_CONNECT.cast_signed()) {
        return Err(ServiceError::NotAService);
    }
    Err(ServiceError::Dispatcher(error))
}

/// The service's thread, which the manager starts and which ends with the service.
unsafe extern "system" fn service_main(_count: u32, _arguments: *mut PWSTR) {
    let Some((name, main)) = lock(&MAIN).take() else {
        return;
    };
    let (sender, requests) = mpsc::unbounded_channel();
    *lock(&CONTROLS) = Some(sender);
    // SAFETY: the name is NUL-terminated and outlives the call; the handler is a plain function
    // that lives as long as the process.
    let handle = unsafe { RegisterServiceCtrlHandlerExW(name.as_ptr(), Some(on_control), ptr::null()) };
    if handle.is_null() {
        // Without a handle nothing can be reported: the manager sees the service end.
        lock(&CONTROLS).take();
        return;
    }
    *lock(&REPORTER) = Some(Reporter {
        handle: handle as usize,
        reported: Reported::default(),
    });
    report(SERVICE_START_PENDING, START_WAIT, 0);
    let service = Service {
        controls: ServiceControls { requests },
        status: ServiceStatus(()),
    };
    // A panic must not unwind into the manager's thread: it ends the service as a failure.
    let exit = catch_unwind(AssertUnwindSafe(|| main(service))).unwrap_or(1);
    lock(&CONTROLS).take();
    report(SERVICE_STOPPED, Duration::ZERO, exit);
}

/// The manager calls it on a thread of its own and wants an answer within seconds: it only hands
/// the request on.
unsafe extern "system" fn on_control(
    control: u32,
    _event: u32,
    _data: *mut core::ffi::c_void,
    _context: *mut core::ffi::c_void,
) -> u32 {
    let request = match control {
        SERVICE_CONTROL_STOP => ServiceControl::Stop,
        SERVICE_CONTROL_PRESHUTDOWN => ServiceControl::Shutdown,
        SERVICE_CONTROL_INTERROGATE => return NO_ERROR,
        _ => return ERROR_CALL_NOT_IMPLEMENTED,
    };
    report(SERVICE_STOP_PENDING, STOP_WAIT, 0);
    if let Some(controls) = lock(&CONTROLS).as_ref() {
        let _ = controls.send(request);
    }
    NO_ERROR
}

struct Reporter {
    /// A `SERVICE_STATUS_HANDLE`, which needs no closing and is valid on any thread.
    handle: usize,
    reported: Reported,
}

fn report(state: SERVICE_STATUS_CURRENT_STATE, wait: Duration, exit: u32) {
    let mut reporter = lock(&REPORTER);
    let Some(reporter) = reporter.as_mut() else {
        return;
    };
    reporter.reported = reporter.reported.next(state);
    let status = status(reporter.reported, wait, exit);
    // SAFETY: the handle came from RegisterServiceCtrlHandlerExW and stays valid for the life of
    // the service; the status outlives the call. A refused report leaves the manager's view as it
    // was, which a later report corrects.
    unsafe { SetServiceStatus(reporter.handle as *mut core::ffi::c_void, &raw const status) };
}

/// The state last reported, with the checkpoint that tells the manager a pending state moves on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Reported {
    state: SERVICE_STATUS_CURRENT_STATE,
    checkpoint: u32,
}

impl Default for Reported {
    fn default() -> Self {
        Self {
            state: SERVICE_STOPPED,
            checkpoint: 0,
        }
    }
}

impl Reported {
    /// A pending state counts its reports from 1; a settled one has none.
    fn next(self, state: SERVICE_STATUS_CURRENT_STATE) -> Self {
        let checkpoint = match state {
            SERVICE_START_PENDING | SERVICE_STOP_PENDING if state == self.state => {
                self.checkpoint.saturating_add(1)
            }
            SERVICE_START_PENDING | SERVICE_STOP_PENDING => 1,
            _ => 0,
        };
        Self { state, checkpoint }
    }
}

/// Stops are taken only once the service runs; a stop with an error code is a failure.
fn status(reported: Reported, wait: Duration, exit: u32) -> SERVICE_STATUS {
    let (win32, specific) = if reported.state == SERVICE_STOPPED && exit != 0 {
        (ERROR_SERVICE_SPECIFIC_ERROR, exit)
    } else {
        (NO_ERROR, 0)
    };
    SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: reported.state,
        dwControlsAccepted: if reported.state == SERVICE_RUNNING {
            SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_PRESHUTDOWN
        } else {
            0
        },
        dwWin32ExitCode: win32,
        dwServiceSpecificExitCode: specific,
        dwCheckPoint: reported.checkpoint,
        dwWaitHint: u32::try_from(wait.as_millis()).unwrap_or(u32::MAX),
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pending_state_counts_its_reports_and_a_settled_one_does_not() {
        let starting = Reported::default().next(SERVICE_START_PENDING);
        assert_eq!(starting.checkpoint, 1);
        assert_eq!(starting.next(SERVICE_START_PENDING).checkpoint, 2);

        let running = starting.next(SERVICE_START_PENDING).next(SERVICE_RUNNING);
        assert_eq!(running.checkpoint, 0);

        let stopping = running.next(SERVICE_STOP_PENDING);
        assert_eq!(stopping.checkpoint, 1, "a new pending state counts from 1 again");
        assert_eq!(
            stopping
                .next(SERVICE_STOP_PENDING)
                .next(SERVICE_STOP_PENDING)
                .checkpoint,
            3
        );
        assert_eq!(stopping.next(SERVICE_STOPPED).checkpoint, 0);
    }

    #[test]
    fn only_a_running_service_takes_a_stop_or_the_shutdown() {
        let accepted =
            |state| status(Reported { state, checkpoint: 0 }, Duration::ZERO, 0).dwControlsAccepted;

        assert_eq!(accepted(SERVICE_START_PENDING), 0);
        assert_eq!(
            accepted(SERVICE_RUNNING),
            SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_PRESHUTDOWN
        );
        assert_eq!(accepted(SERVICE_STOP_PENDING), 0);
        assert_eq!(accepted(SERVICE_STOPPED), 0);
    }

    #[test]
    fn a_stop_with_an_exit_code_reports_a_service_specific_error() {
        let stopped = Reported {
            state: SERVICE_STOPPED,
            checkpoint: 0,
        };

        let clean = status(stopped, Duration::ZERO, 0);
        assert_eq!(
            (clean.dwWin32ExitCode, clean.dwServiceSpecificExitCode),
            (NO_ERROR, 0)
        );

        let failed = status(stopped, Duration::ZERO, 75);
        assert_eq!(
            (failed.dwWin32ExitCode, failed.dwServiceSpecificExitCode),
            (ERROR_SERVICE_SPECIFIC_ERROR, 75)
        );

        let running = status(
            Reported {
                state: SERVICE_RUNNING,
                checkpoint: 0,
            },
            Duration::ZERO,
            75,
        );
        assert_eq!(
            running.dwWin32ExitCode, NO_ERROR,
            "only a stopped service has an exit code"
        );
    }

    #[test]
    fn the_wait_is_reported_in_milliseconds() {
        let reported = Reported::default().next(SERVICE_STOP_PENDING);
        assert_eq!(status(reported, Duration::from_secs(45), 0).dwWaitHint, 45_000);
    }

    #[test]
    fn a_process_the_manager_did_not_start_is_told_so() {
        let result = run_as_service("ObserverTest", |_| 0);

        assert!(matches!(result, Err(ServiceError::NotAService)), "{result:?}");
        assert!(lock(&MAIN).is_none(), "the service's main is dropped");
    }
}
