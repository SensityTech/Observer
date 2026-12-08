//! Each account's second factor and its recovery codes. The key is read and written only by the
//! functions named for it; recovery codes are kept as their SHA-256 only.

use jiff::Timestamp;
use observer_domain::backups::Secret;
use rusqlite::{Connection, OptionalExtension, params};

use crate::database::StoreError;
use crate::settings;
use crate::time::Utc;

const REQUIRED: &str = "two_factor_required";

/// An account's second factor, confirmed or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwoFactorRow {
    pub user_id: i64,
    pub secret: Secret,
    /// `None` until a first code confirms the key.
    pub enabled_at: Option<Timestamp>,
    /// The last 30-second step a code was taken for.
    pub last_step: i64,
}

pub fn get(conn: &Connection, user_id: i64) -> Result<Option<TwoFactorRow>, StoreError> {
    Ok(conn
        .query_row(
            "SELECT user_id, secret, enabled_at, last_step FROM user_two_factor WHERE user_id = ?1",
            [user_id],
            |row| {
                Ok(TwoFactorRow {
                    user_id: row.get(0)?,
                    secret: Secret::new(row.get::<_, String>(1)?),
                    enabled_at: row.get::<_, Option<Utc>>(2)?.map(|at| at.0),
                    last_step: row.get(3)?,
                })
            },
        )
        .optional()?)
}

/// Keeps a new key for the account, in place of one no code has confirmed. Returns `false`, and
/// changes nothing, when two-factor authentication is on already.
pub fn start(conn: &Connection, user_id: i64, secret: &Secret, now: Timestamp) -> Result<bool, StoreError> {
    let changed = conn.execute(
        "INSERT INTO user_two_factor (user_id, secret, enabled_at, last_step, created_at)
         VALUES (?1, ?2, NULL, 0, ?3)
         ON CONFLICT (user_id) DO UPDATE SET secret = excluded.secret, last_step = 0,
             created_at = excluded.created_at
         WHERE enabled_at IS NULL",
        params![user_id, secret.expose(), Utc(now)],
    )?;
    Ok(changed == 1)
}

/// Turns the pending key on, taking `step` as used. Returns `false` when there was none pending.
pub fn enable(conn: &Connection, user_id: i64, step: i64, now: Timestamp) -> Result<bool, StoreError> {
    let changed = conn.execute(
        "UPDATE user_two_factor SET enabled_at = ?2, last_step = ?3
         WHERE user_id = ?1 AND enabled_at IS NULL",
        params![user_id, Utc(now), step],
    )?;
    Ok(changed == 1)
}

/// Takes `step` as used, unless it or a later one was already: a code works once.
pub fn take_step(conn: &Connection, user_id: i64, step: i64) -> Result<bool, StoreError> {
    let changed = conn.execute(
        "UPDATE user_two_factor SET last_step = ?2
         WHERE user_id = ?1 AND enabled_at IS NOT NULL AND last_step < ?2",
        params![user_id, step],
    )?;
    Ok(changed == 1)
}

/// Forgets the account's key and its recovery codes. Returns whether two-factor authentication was
/// on.
pub fn delete(conn: &Connection, user_id: i64) -> Result<bool, StoreError> {
    conn.execute("DELETE FROM user_recovery_codes WHERE user_id = ?1", [user_id])?;
    let enabled = conn.execute(
        "DELETE FROM user_two_factor WHERE user_id = ?1 AND enabled_at IS NOT NULL",
        [user_id],
    )?;
    conn.execute("DELETE FROM user_two_factor WHERE user_id = ?1", [user_id])?;
    Ok(enabled == 1)
}

/// Replaces the account's recovery codes.
pub fn set_recovery_codes(conn: &Connection, user_id: i64, hashes: &[[u8; 32]]) -> Result<(), StoreError> {
    conn.execute("DELETE FROM user_recovery_codes WHERE user_id = ?1", [user_id])?;
    let mut insert =
        conn.prepare("INSERT OR IGNORE INTO user_recovery_codes (user_id, code_hash) VALUES (?1, ?2)")?;
    for hash in hashes {
        insert.execute(params![user_id, hash.as_slice()])?;
    }
    Ok(())
}

/// Uses up the recovery code of this hash. Returns `false` when the account has no such code.
pub fn use_recovery_code(conn: &Connection, user_id: i64, hash: &[u8; 32]) -> Result<bool, StoreError> {
    let deleted = conn.execute(
        "DELETE FROM user_recovery_codes WHERE user_id = ?1 AND code_hash = ?2",
        params![user_id, hash.as_slice()],
    )?;
    Ok(deleted == 1)
}

pub fn recovery_codes_left(conn: &Connection, user_id: i64) -> Result<u32, StoreError> {
    Ok(conn.query_row(
        "SELECT count(*) FROM user_recovery_codes WHERE user_id = ?1",
        [user_id],
        |row| row.get(0),
    )?)
}

/// Whether the owner asks every account with a password for two-factor authentication.
pub fn required(conn: &Connection) -> Result<bool, StoreError> {
    Ok(settings::get(conn, REQUIRED)?.as_deref() == Some("true"))
}

pub fn set_required(conn: &Connection, required: bool) -> Result<(), StoreError> {
    settings::set(conn, REQUIRED, if required { "true" } else { "false" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::memory;
    use crate::users::{self, NewUser};
    use observer_domain::permissions::Permissions;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn account(conn: &Connection) -> i64 {
        users::insert(
            conn,
            &NewUser {
                username: "ada",
                password_hash: "hash",
                is_owner: false,
                permissions: Permissions::NONE,
                must_change_password: false,
                password_expires_at: None,
                created_at: at("2026-01-10T08:00:00Z"),
                discord_id: None,
            },
        )
        .unwrap()
        .unwrap()
    }

    #[test]
    fn a_key_is_on_only_once_confirmed_and_a_new_setup_never_replaces_it_then() {
        let conn = memory();
        let ada = account(&conn);
        let now = at("2026-01-10T09:00:00Z");

        assert!(start(&conn, ada, &Secret::new("FIRST"), now).unwrap());
        assert!(start(&conn, ada, &Secret::new("SECOND"), now).unwrap());
        assert!(!users::get(&conn, ada).unwrap().unwrap().two_factor);

        assert!(enable(&conn, ada, 100, now).unwrap());
        assert!(users::get(&conn, ada).unwrap().unwrap().two_factor);
        assert!(!start(&conn, ada, &Secret::new("THIRD"), now).unwrap());
        assert!(!enable(&conn, ada, 101, now).unwrap());

        let row = get(&conn, ada).unwrap().unwrap();
        assert_eq!(row.secret.expose(), "SECOND");
        assert_eq!(row.enabled_at, Some(now));
        assert_eq!(row.last_step, 100);
    }

    #[test]
    fn a_step_is_taken_once_and_never_one_before_it() {
        let conn = memory();
        let ada = account(&conn);
        let now = at("2026-01-10T09:00:00Z");
        start(&conn, ada, &Secret::new("KEY"), now).unwrap();
        assert!(!take_step(&conn, ada, 5).unwrap());
        enable(&conn, ada, 10, now).unwrap();

        assert!(!take_step(&conn, ada, 10).unwrap());
        assert!(!take_step(&conn, ada, 9).unwrap());
        assert!(take_step(&conn, ada, 11).unwrap());
        assert!(!take_step(&conn, ada, 11).unwrap());
    }

    #[test]
    fn a_recovery_code_works_once_and_new_codes_replace_the_old_ones() {
        let conn = memory();
        let ada = account(&conn);
        set_recovery_codes(&conn, ada, &[[1; 32], [2; 32]]).unwrap();
        assert_eq!(recovery_codes_left(&conn, ada).unwrap(), 2);

        assert!(use_recovery_code(&conn, ada, &[1; 32]).unwrap());
        assert!(!use_recovery_code(&conn, ada, &[1; 32]).unwrap());
        assert_eq!(recovery_codes_left(&conn, ada).unwrap(), 1);

        set_recovery_codes(&conn, ada, &[[3; 32]]).unwrap();
        assert!(!use_recovery_code(&conn, ada, &[2; 32]).unwrap());
        assert!(use_recovery_code(&conn, ada, &[3; 32]).unwrap());
    }

    #[test]
    fn deleting_forgets_the_key_and_the_codes_and_says_whether_it_was_on() {
        let conn = memory();
        let ada = account(&conn);
        let now = at("2026-01-10T09:00:00Z");
        start(&conn, ada, &Secret::new("KEY"), now).unwrap();
        assert!(!delete(&conn, ada).unwrap());
        assert_eq!(get(&conn, ada).unwrap(), None);

        start(&conn, ada, &Secret::new("KEY"), now).unwrap();
        enable(&conn, ada, 1, now).unwrap();
        set_recovery_codes(&conn, ada, &[[1; 32]]).unwrap();
        assert!(delete(&conn, ada).unwrap());
        assert_eq!(get(&conn, ada).unwrap(), None);
        assert_eq!(recovery_codes_left(&conn, ada).unwrap(), 0);
        assert!(!users::get(&conn, ada).unwrap().unwrap().two_factor);
    }

    #[test]
    fn the_requirement_is_off_until_the_owner_turns_it_on_and_every_account_reads_it() {
        let conn = memory();
        let ada = account(&conn);
        assert!(!required(&conn).unwrap());
        assert!(!users::get(&conn, ada).unwrap().unwrap().two_factor_required);

        set_required(&conn, true).unwrap();
        assert!(required(&conn).unwrap());
        assert!(users::get(&conn, ada).unwrap().unwrap().two_factor_required);

        set_required(&conn, false).unwrap();
        assert!(!users::get(&conn, ada).unwrap().unwrap().two_factor_required);
    }
}
