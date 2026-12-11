use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

use tokio::sync::mpsc;
use windows_sys::Win32::Foundation::{FALSE, INVALID_HANDLE_VALUE, TRUE};
use windows_sys::Win32::System::Console::{
    CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
    ENABLE_VIRTUAL_TERMINAL_PROCESSING, GetConsoleMode, GetStdHandle, STD_ERROR_HANDLE,
    SetConsoleCtrlHandler, SetConsoleMode,
};
use windows_sys::core::BOOL;

/// Turns colour codes on in the console that stderr writes to, and says whether it draws them.
/// Windows Terminal draws them by itself; the console window of Windows Server prints them as text
/// unless the program turns them on. False when stderr is no console.
pub fn colours_on_stderr() -> bool {
    // SAFETY: GetStdHandle takes no pointer; a missing or invalid handle fails the calls below.
    let console = unsafe { GetStdHandle(STD_ERROR_HANDLE) };
    if console.is_null() || console == INVALID_HANDLE_VALUE {
        return false;
    }
    let mut mode = 0;
    // SAFETY: `mode` outlives the call.
    if unsafe { GetConsoleMode(console, &raw mut mode) } == 0 {
        return false;
    }
    if mode & ENABLE_VIRTUAL_TERMINAL_PROCESSING != 0 {
        return true;
    }
    // SAFETY: GetConsoleMode just proved the handle is a console's.
    unsafe { SetConsoleMode(console, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING) != 0 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleEvent {
    /// Ctrl+C or Ctrl+Break: stop as usual.
    Interrupt,
    /// The console window is closing, or the session is ending. Windows ends the process about
    /// five seconds later whatever happens, so only the shortened stop fits.
    Close,
}

/// The console events Observer must turn into a stop. On a close event Windows ends the process
/// as soon as the handler returns, so the handler holds it until [`ConsoleEvents::release`].
pub struct ConsoleEvents {
    events: mpsc::UnboundedReceiver<ConsoleEvent>,
}

static REGISTERED: AtomicBool = AtomicBool::new(false);
static LISTENER: Mutex<Option<mpsc::UnboundedSender<ConsoleEvent>>> = Mutex::new(None);
static RELEASED: Mutex<bool> = Mutex::new(false);
static RELEASE: Condvar = Condvar::new();

impl ConsoleEvents {
    /// Takes over Ctrl+C, Ctrl+Break and the close, logoff and shutdown events, and starts the
    /// window that hears the end of the session. A later call replaces the earlier listener.
    pub fn listen() -> io::Result<Self> {
        super::session::listen()?;
        if !REGISTERED.swap(true, Ordering::SeqCst) {
            // SAFETY: the handler is a plain function that lives as long as the process.
            if unsafe { SetConsoleCtrlHandler(Some(on_console_event), TRUE) } == 0 {
                REGISTERED.store(false, Ordering::SeqCst);
                return Err(io::Error::last_os_error());
            }
        }
        let (sender, events) = mpsc::unbounded_channel();
        *lock(&RELEASED) = false;
        *lock(&LISTENER) = Some(sender);
        Ok(Self { events })
    }

    pub async fn next(&mut self) -> Option<ConsoleEvent> {
        self.events.recv().await
    }

    /// Lets Windows end the process after a close event. Call it once the stop is done.
    pub fn release(&self) {
        *lock(&RELEASED) = true;
        RELEASE.notify_all();
    }
}

impl Drop for ConsoleEvents {
    fn drop(&mut self) {
        lock(&LISTENER).take();
        self.release();
    }
}

unsafe extern "system" fn on_console_event(kind: u32) -> BOOL {
    if handle(kind) { TRUE } else { FALSE }
}

/// Windows runs the handler on a thread of its own, so it may block. Returns whether the event
/// was taken; if not, the next handler in the chain (in the end, the default one) gets it.
fn handle(kind: u32) -> bool {
    let event = match kind {
        CTRL_C_EVENT | CTRL_BREAK_EVENT => ConsoleEvent::Interrupt,
        CTRL_CLOSE_EVENT | CTRL_LOGOFF_EVENT | CTRL_SHUTDOWN_EVENT => ConsoleEvent::Close,
        _ => return false,
    };
    deliver(event)
}

/// Hands `event` to the listener, if any. A close does not return before
/// [`ConsoleEvents::release`]: Windows ends the process as soon as it does.
pub(crate) fn deliver(event: ConsoleEvent) -> bool {
    let delivered = lock(&LISTENER)
        .as_ref()
        .is_some_and(|listener| listener.send(event).is_ok());
    if delivered && event == ConsoleEvent::Close {
        let mut released = lock(&RELEASED);
        while !*released {
            released = RELEASE.wait(released).unwrap_or_else(PoisonError::into_inner);
        }
    }
    delivered
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::thread;
    use std::time::Duration;

    use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_ENDSESSION, WM_QUERYENDSESSION};

    use super::*;
    use crate::windows::session;

    // One test only: the handler state is process-wide, like the console it serves and the
    // session window that stands in for it.
    #[tokio::test]
    async fn a_close_event_holds_the_process_until_the_stop_is_released() {
        let mut events = ConsoleEvents::listen().unwrap();

        assert!(thread::spawn(|| handle(CTRL_C_EVENT)).join().unwrap());
        assert_eq!(events.next().await, Some(ConsoleEvent::Interrupt));

        let closing = thread::spawn(|| handle(CTRL_CLOSE_EVENT));
        assert_eq!(events.next().await, Some(ConsoleEvent::Close));
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(
            !closing.is_finished(),
            "the handler returned before the stop was released"
        );
        events.release();
        assert!(closing.join().unwrap());

        // The end of the session, as Windows tells a process that loads user32.dll.
        drop(events);
        let mut events = ConsoleEvents::listen().unwrap();
        let window = session::window() as usize;
        // SAFETY: the session window lives as long as the process.
        let answer = thread::spawn(move || unsafe { SendMessageW(window as _, WM_QUERYENDSESSION, 0, 0) });
        assert_eq!(
            answer.join().unwrap(),
            1,
            "Observer never vetoes the end of a session"
        );
        // SAFETY: as above.
        let ending = thread::spawn(move || unsafe { SendMessageW(window as _, WM_ENDSESSION, 1, 0) });
        assert_eq!(events.next().await, Some(ConsoleEvent::Close));
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(
            !ending.is_finished(),
            "the session window let Windows go before the stop was released"
        );
        events.release();
        assert_eq!(ending.join().unwrap(), 0);

        drop(events);
        assert!(
            !handle(CTRL_C_EVENT),
            "an event nobody listens to must fall through"
        );
    }
}
