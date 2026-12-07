//! The Application event log, where the operator of a Windows service looks first. The source is
//! registered with the executable as its message file: its message 1 is its first insert, so an
//! entry reads as the text reported.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::{io, ptr};

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows_sys::Win32::System::Diagnostics::Debug::{
    FORMAT_MESSAGE_ARGUMENT_ARRAY, FORMAT_MESSAGE_FROM_HMODULE, FormatMessageW,
};
use windows_sys::Win32::System::EventLog::{
    DeregisterEventSource, EVENTLOG_ERROR_TYPE, EVENTLOG_INFORMATION_TYPE, EVENTLOG_WARNING_TYPE,
    RegisterEventSourceW, ReportEventW,
};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_SET_VALUE, KEY_WOW64_64KEY, REG_DWORD, REG_EXPAND_SZ,
    REG_OPTION_NON_VOLATILE, RegCloseKey, RegCreateKeyExW, RegDeleteKeyExW, RegSetValueExW,
};

/// The message every entry uses.
const MESSAGE: u32 = 1;
/// Errors, warnings and information.
const TYPES_SUPPORTED: u32 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Error,
    Warning,
    Information,
}

fn key(source: &str) -> String {
    format!(r"SYSTEM\CurrentControlSet\Services\EventLog\Application\{source}")
}

/// Registers `source` in the Application log, with `messages` (this executable) as its message
/// file. Needs an elevated process.
pub fn register_event_source(source: &str, messages: &Path) -> io::Result<()> {
    let key_name = wide(&key(source));
    let mut key: HKEY = ptr::null_mut();
    // SAFETY: the name is NUL-terminated; the key the call opens is closed below.
    status(unsafe {
        RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
            key_name.as_ptr(),
            0,
            ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_WOW64_64KEY,
            ptr::null(),
            &raw mut key,
            ptr::null_mut(),
        )
    })?;
    let file: Vec<u16> = messages.as_os_str().encode_wide().chain([0]).collect();
    let file_bytes: Vec<u8> = file.iter().flat_map(|unit| unit.to_le_bytes()).collect();
    let types = TYPES_SUPPORTED.to_le_bytes();
    let written = set_value(key, "EventMessageFile", REG_EXPAND_SZ, &file_bytes)
        .and_then(|()| set_value(key, "TypesSupported", REG_DWORD, &types));
    // SAFETY: opened above, closed once.
    unsafe { RegCloseKey(key) };
    written
}

fn set_value(key: HKEY, name: &str, kind: u32, data: &[u8]) -> io::Result<()> {
    let name = wide(name);
    let size = u32::try_from(data.len()).map_err(io::Error::other)?;
    // SAFETY: the key is open for setting values; the name is NUL-terminated and the data is
    // `size` bytes, a NUL-terminated string's included.
    status(unsafe { RegSetValueExW(key, name.as_ptr(), 0, kind, data.as_ptr(), size) })
}

/// Removes the source. Says whether there was one. Needs an elevated process.
pub fn remove_event_source(source: &str) -> io::Result<bool> {
    let key_name = wide(&key(source));
    // SAFETY: the name is NUL-terminated.
    match unsafe { RegDeleteKeyExW(HKEY_LOCAL_MACHINE, key_name.as_ptr(), KEY_WOW64_64KEY, 0) } {
        ERROR_SUCCESS => Ok(true),
        ERROR_FILE_NOT_FOUND => Ok(false),
        error => Err(io::Error::from_raw_os_error(error.cast_signed())),
    }
}

/// Writes an entry. Nothing is said when it cannot be written: the file logs keep the same text.
pub fn report_event(source: &str, kind: EventKind, text: &str) {
    let source = wide(source);
    // SAFETY: the name is NUL-terminated; a null server is this machine.
    let log = unsafe { RegisterEventSourceW(ptr::null(), source.as_ptr()) };
    if log.is_null() {
        return;
    }
    let text = wide(text);
    let strings = [text.as_ptr()];
    let kind = match kind {
        EventKind::Error => EVENTLOG_ERROR_TYPE,
        EventKind::Warning => EVENTLOG_WARNING_TYPE,
        EventKind::Information => EVENTLOG_INFORMATION_TYPE,
    };
    // SAFETY: one NUL-terminated insert that outlives the call, no user and no raw data.
    unsafe {
        ReportEventW(
            log,
            kind,
            0,
            MESSAGE,
            ptr::null_mut(),
            1,
            0,
            strings.as_ptr(),
            ptr::null(),
        );
        DeregisterEventSource(log);
    }
}

/// The text the event log would show for an entry of this executable reporting `insert`: what its
/// message table makes of it. `None` when the executable has no such message.
pub fn own_message(insert: &str) -> Option<String> {
    let insert = wide(insert);
    let arguments = [insert.as_ptr() as usize];
    let mut buffer = vec![0u16; 1024];
    // SAFETY: a null module is this executable; the inserts are an array of one string pointer
    // that outlives the call, and the buffer holds the size given.
    let written = unsafe {
        FormatMessageW(
            FORMAT_MESSAGE_FROM_HMODULE | FORMAT_MESSAGE_ARGUMENT_ARRAY,
            ptr::null(),
            MESSAGE,
            0,
            buffer.as_mut_ptr(),
            u32::try_from(buffer.len()).ok()?,
            arguments.as_ptr().cast(),
        )
    };
    (written != 0).then(|| String::from_utf16_lossy(&buffer[..written as usize]))
}

fn status(code: WIN32_ERROR) -> io::Result<()> {
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code.cast_signed()))
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
