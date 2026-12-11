//! Observer's own updates: whether newer releases install by themselves, and the release left to
//! the owner since an install of it did not go through.

use observer_domain::updates::HeldBack;
use rusqlite::Connection;

use crate::database::StoreError;
use crate::settings;

const AUTO_INSTALL: &str = "updates.auto_install";
const HELD_BACK: &str = "updates.held_back";

pub fn auto_install(conn: &Connection) -> Result<bool, StoreError> {
    Ok(settings::get(conn, AUTO_INSTALL)?.as_deref() == Some("true"))
}

pub fn set_auto_install(conn: &Connection, on: bool) -> Result<(), StoreError> {
    settings::set(conn, AUTO_INSTALL, if on { "true" } else { "false" })
}

/// The release left to the owner; one written by hand that does not read is none.
pub fn held_back(conn: &Connection) -> Result<Option<HeldBack>, StoreError> {
    Ok(settings::get(conn, HELD_BACK)?.and_then(|text| serde_json::from_str(&text).ok()))
}

pub fn hold_back(conn: &Connection, held: &HeldBack) -> Result<(), StoreError> {
    let text = serde_json::to_string(held)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
    settings::set(conn, HELD_BACK, &text)
}

#[cfg(test)]
mod tests {
    use observer_domain::updates::HoldReason;

    use super::*;
    use crate::database::memory;

    #[test]
    fn releases_install_by_themselves_only_once_turned_on_and_a_held_back_release_is_kept() {
        let conn = memory();
        assert!(!auto_install(&conn).unwrap());
        assert_eq!(held_back(&conn).unwrap(), None);

        set_auto_install(&conn, true).unwrap();
        let held = HeldBack {
            version: "1.1.0".to_owned(),
            reason: HoldReason::RolledBack,
        };
        hold_back(&conn, &held).unwrap();

        assert!(auto_install(&conn).unwrap());
        assert_eq!(held_back(&conn).unwrap(), Some(held));
        settings::set(&conn, HELD_BACK, "not json").unwrap();
        assert_eq!(held_back(&conn).unwrap(), None);
    }
}
