//! The registry values Observer reads, each from a key Microsoft documents. The one key it writes,
//! its event log source, is `event_log.rs`'s.

use std::ffi::OsStr;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_SUBKEY_WOW6464KEY, RegGetValueW,
};

/// Where the installer of the Visual C++ 2015-2022 runtime for x64 records itself.
const VC_RUNTIME_X64: &str = r"SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64";

fn wide(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().chain([0]).collect()
}

fn dword(key: &str, name: &str) -> Option<u32> {
    let (key, name) = (wide(key), wide(name));
    let mut value = 0u32;
    let mut size = u32::try_from(size_of::<u32>()).ok()?;
    // SAFETY: both names end in a NUL, and `value` holds the `size` bytes a REG_DWORD takes.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD | RRF_SUBKEY_WOW6464KEY,
            null_mut(),
            (&raw mut value).cast(),
            &raw mut size,
        )
    };
    (status == ERROR_SUCCESS).then_some(value)
}

/// The major and minor version of the Visual C++ 2015-2022 runtime for x64, when it is installed.
pub fn vc_runtime_x64() -> Option<(u32, u32)> {
    if dword(VC_RUNTIME_X64, "Installed")? != 1 {
        return None;
    }
    Some((dword(VC_RUNTIME_X64, "Major")?, dword(VC_RUNTIME_X64, "Minor")?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_missing_from_the_registry_reads_as_none() {
        assert_eq!(dword(VC_RUNTIME_X64, "NoSuchValue"), None);
        assert_eq!(dword(r"SOFTWARE\Observer\NoSuchKey", "Installed"), None);
    }

    #[test]
    fn the_runtime_of_this_host_reads_as_its_installer_recorded_it() {
        // Measured on the development host on 2026-12-06: Installed 1, Major 14, Minor 52.
        if let Some((major, minor)) = vc_runtime_x64() {
            assert_eq!(major, 14);
            assert!(minor > 0);
        }
    }
}
