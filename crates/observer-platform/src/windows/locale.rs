//! The language the Windows session shows its own text in.

use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};

/// `LOCALE_NAME_MAX_LENGTH` of `winnls.h`, which windows-sys does not export.
const LOCALE_NAME_MAX_LENGTH: usize = 85;

/// The session's display language as a BCP 47 tag such as `fr-FR`, or `None` when Windows names none.
pub fn ui_language() -> Option<String> {
    // SAFETY: it takes nothing and returns a LANGID.
    let language = unsafe { GetUserDefaultUILanguage() };
    let mut name = [0u16; LOCALE_NAME_MAX_LENGTH];
    let capacity = i32::try_from(name.len()).ok()?;
    // SAFETY: `name` holds `capacity` UTF-16 units, which the call writes at most, its NUL included.
    let written = unsafe { LCIDToLocaleName(u32::from(language), name.as_mut_ptr(), capacity, 0) };
    let length = usize::try_from(written).ok()?.checked_sub(1)?;
    (length > 0).then(|| String::from_utf16_lossy(name.get(..length).unwrap_or_default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_session_names_its_language_as_a_tag() {
        let tag = ui_language().unwrap();

        assert!(tag.len() >= 2 && tag.is_ascii(), "{tag}");
    }
}
