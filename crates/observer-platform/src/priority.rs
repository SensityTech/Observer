//! The calling thread put below FXServer, for work that must only ever take what FXServer leaves:
//! the lowest priority of its class on Windows, nice 10 on Linux, where a thread has its own.

use std::io;

/// How far Linux lowers a thread: each step of nice gives it about a fifth less of a busy core.
#[cfg(unix)]
const NICE: i32 = 10;

/// Lowers the calling thread for the rest of its life: Linux lets an account raise it again only
/// with a privilege, so it is for a thread that does nothing else afterwards.
pub fn lower_this_thread() -> io::Result<()> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST,
        };
        // SAFETY: the pseudo handle of the calling thread is always valid and needs no closing.
        if unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
    #[cfg(unix)]
    {
        // `None` is the calling thread on Linux, whose threads each have their nice value.
        let now = rustix::process::getpriority_process(None)?;
        if now >= NICE {
            return Ok(());
        }
        Ok(rustix::process::setpriority_process(None, NICE)?)
    }
}

/// Whether the calling thread runs below the normal priority.
pub fn this_thread_is_lowered() -> io::Result<bool> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, GetThreadPriority, THREAD_PRIORITY_NORMAL,
        };
        // SAFETY: the pseudo handle of the calling thread is always valid and needs no closing.
        let priority = unsafe { GetThreadPriority(GetCurrentThread()) };
        if priority == i32::MAX {
            return Err(io::Error::last_os_error());
        }
        Ok(priority < THREAD_PRIORITY_NORMAL)
    }
    #[cfg(unix)]
    {
        Ok(rustix::process::getpriority_process(None)? > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lowered_thread_stays_lowered_and_leaves_the_others_as_they_were() {
        // A test run under `nice` starts every thread lowered already.
        let main = this_thread_is_lowered().unwrap();
        let lowered = std::thread::spawn(|| {
            lower_this_thread().unwrap();
            lower_this_thread().unwrap();
            this_thread_is_lowered().unwrap()
        })
        .join()
        .unwrap();
        assert!(lowered);
        assert_eq!(this_thread_is_lowered().unwrap(), main);
        let fresh = std::thread::spawn(|| this_thread_is_lowered().unwrap())
            .join()
            .unwrap();
        assert_eq!(fresh, main);
    }
}
